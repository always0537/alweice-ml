use std::error::Error;
use std::io::{ErrorKind, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::blocking::{Client, Response};

use crate::{Problem, Source};

const SMALL_FILE_LIMIT: u64 = 64 * 1024;
const CHUNK: usize = 64 * 1024;

pub struct Timeouts {
    pub connect: Duration,
    /// How long the server may send nothing. There is no limit for a whole
    /// download, which may be slow.
    pub silence: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(15),
            silence: Duration::from_secs(60),
        }
    }
}

pub struct Http {
    client: Client,
    base: String,
}

impl Http {
    pub fn new(source: &Source, timeouts: Timeouts) -> Result<Self, Problem> {
        // The blocking client applies `timeout` to each read, not to the whole
        // answer.
        let mut client = Client::builder()
            .connect_timeout(timeouts.connect)
            .timeout(timeouts.silence);
        if source.base.host_str() == Some("127.0.0.1") {
            client = client.no_proxy();
        }
        Ok(Self {
            client: client.build().map_err(|error| offline(&error))?,
            base: source.base.as_str().trim_end_matches('/').to_string(),
        })
    }

    pub fn small_file(&self, path: &str, cancel: &AtomicBool) -> Result<Vec<u8>, Problem> {
        let mut body = self.open(path, SMALL_FILE_LIMIT, cancel)?;
        let mut content = Vec::new();
        while let Some(chunk) = body.next(cancel)? {
            content.extend_from_slice(chunk);
        }
        Ok(content)
    }

    /// `path` is relative to the address of the source.
    pub fn open(&self, path: &str, limit: u64, cancel: &AtomicBool) -> Result<Body, Problem> {
        stop_if(cancel)?;
        let response = self
            .client
            .get(format!("{}/{path}", self.base))
            .send()
            .map_err(|error| offline(&error))?;
        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Err(Problem::NotFound);
        }
        if !status.is_success() {
            return Err(Problem::Offline(format!("HTTP {}", status.as_u16())));
        }
        Body::new(response, limit)
    }
}

/// An answer that is read piece by piece and never past its limit.
pub struct Body {
    response: Response,
    length: Option<u64>,
    received: u64,
    limit: u64,
    buffer: Vec<u8>,
}

impl Body {
    fn new(response: Response, limit: u64) -> Result<Self, Problem> {
        let length = response.content_length();
        if length.is_some_and(|length| length > limit) {
            return Err(Problem::Invalid);
        }
        Ok(Self {
            response,
            length,
            received: 0,
            limit,
            buffer: vec![0; CHUNK],
        })
    }

    /// How long the server says the answer is.
    pub fn length(&self) -> Option<u64> {
        self.length
    }

    /// `None` at the end.
    pub fn next(&mut self, cancel: &AtomicBool) -> Result<Option<&[u8]>, Problem> {
        let count = loop {
            stop_if(cancel)?;
            match self.response.read(&mut self.buffer) {
                Ok(count) => break count,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(offline(&error)),
            }
        };
        self.received += count as u64;
        if self.received > self.limit {
            return Err(Problem::Invalid);
        }
        Ok((count > 0).then(|| &self.buffer[..count]))
    }
}

fn stop_if(cancel: &AtomicBool) -> Result<(), Problem> {
    if cancel.load(Ordering::Relaxed) {
        Err(Problem::Cancelled)
    } else {
        Ok(())
    }
}

/// Only the innermost error says what went wrong; the outer ones say that the
/// request failed.
fn offline(error: &(dyn Error + 'static)) -> Problem {
    let mut error = error;
    while let Some(source) = error.source() {
        error = source;
    }
    Problem::Offline(error.to_string())
}
