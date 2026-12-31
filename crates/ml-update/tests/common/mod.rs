#![allow(dead_code, reason = "each test program uses another part of this")]

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

/// A public test key, not a secret. No release accepts it.
fn test_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

pub fn public_key() -> [u8; 32] {
    test_key().verifying_key().to_bytes()
}

pub fn sums_path(version: &str) -> String {
    format!("/releases/download/v{version}/SHA256SUMS")
}

pub fn signature_path(version: &str) -> String {
    format!("/releases/download/v{version}/SHA256SUMS.sig")
}

pub fn installer_path(version: &str) -> String {
    format!("/releases/download/v{version}/alweice-ml-{version}-setup.exe")
}

pub fn sums(version: &str, installer: &[u8]) -> String {
    let hash: String = Sha256::digest(installer)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{hash}  alweice-ml-{version}-setup.exe\n")
}

pub fn sign(message: &[u8]) -> String {
    STANDARD.encode(test_key().sign(message).to_bytes()) + "\n"
}

pub fn release_files(version: &str, installer: &[u8]) -> Vec<(String, Reply)> {
    let sums = sums(version, installer);
    let signature = sign(format!("alweice-ml release v{version}\n{sums}").as_bytes());
    vec![
        (sums_path(version), Reply::file(sums)),
        (signature_path(version), Reply::file(signature)),
        (installer_path(version), Reply::file(installer)),
    ]
}

#[derive(Clone)]
pub struct Reply {
    status: u16,
    location: Option<String>,
    length: Option<u64>,
    body: Vec<u8>,
    goes_silent: bool,
}

impl Reply {
    pub fn file(body: impl Into<Vec<u8>>) -> Self {
        let body = body.into();
        Self {
            status: 200,
            location: None,
            length: Some(body.len() as u64),
            body,
            goes_silent: false,
        }
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            ..Self::file("")
        }
    }

    pub fn redirect(path: &str) -> Self {
        Self {
            location: Some(path.to_string()),
            ..Self::status(302)
        }
    }

    pub fn with_length(self, length: Option<u64>) -> Self {
        Self { length, ..self }
    }

    pub fn then_silent(self) -> Self {
        Self {
            goes_silent: true,
            ..self
        }
    }
}

pub struct Server {
    pub url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    pub fn start(replies: Vec<(String, Reply)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let replies = replies.clone();
                let seen = Arc::clone(&seen);
                thread::spawn(move || answer(stream, &replies, &seen));
            }
        });
        Self { url, requests }
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn answer(mut stream: TcpStream, replies: &[(String, Reply)], seen: &Mutex<Vec<String>>) {
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") {
        if !matches!(stream.read(&mut byte), Ok(1)) {
            return;
        }
        request.push(byte[0]);
    }
    let request = String::from_utf8(request).unwrap();
    let path = request.split(' ').nth(1).unwrap();
    seen.lock().unwrap().push(path.to_string());

    let reply = replies
        .iter()
        .find(|(known, _)| known == path)
        .map_or_else(|| Reply::status(404), |(_, reply)| reply.clone());
    // A connection that is used again makes the next request fail at random.
    let mut head = format!("HTTP/1.1 {} Test\r\nConnection: close\r\n", reply.status);
    if let Some(length) = reply.length {
        head += &format!("Content-Length: {length}\r\n");
    }
    if let Some(location) = reply.location {
        head += &format!("Location: {location}\r\n");
    }
    head += "\r\n";
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&reply.body);
    if !reply.goes_silent {
        let _ = stream.shutdown(Shutdown::Write);
    }
    // Closing before the client is done would reset the connection.
    let _ = stream.read_to_end(&mut Vec::new());
}
