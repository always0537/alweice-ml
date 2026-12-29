use super::*;

/// Never ends, and cancels during the second read.
struct Endless<'a> {
    reads: usize,
    cancel: &'a AtomicBool,
}

impl Read for Endless<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.reads += 1;
        assert!(self.reads <= 2, "read again after it was cancelled");
        if self.reads == 2 {
            self.cancel.store(true, Ordering::Relaxed);
        }
        Ok(buffer.len())
    }
}

struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::Other.into())
    }
}

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::StorageFull.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn copying_stops_in_the_middle_of_a_file() {
    let cancel = AtomicBool::new(false);
    let mut from = Endless {
        reads: 0,
        cancel: &cancel,
    };
    let end = copy(
        &mut from,
        &mut io::sink(),
        &mut vec![0; BUFFER_BYTES],
        &cancel,
    );
    assert!(matches!(end, Err(CopyStop::Cancelled)), "{end:?}");
    assert_eq!(from.reads, 2);
}

#[test]
fn copying_tells_reading_from_writing_errors() {
    let cancel = AtomicBool::new(false);
    let mut buffer = [0; 4];
    let end = copy(&mut Broken, &mut io::sink(), &mut buffer, &cancel);
    assert!(matches!(end, Err(CopyStop::Read(_))), "{end:?}");
    let end = copy(&mut &b"text"[..], &mut Broken, &mut buffer, &cancel);
    assert!(matches!(end, Err(CopyStop::Write(_))), "{end:?}");
}
