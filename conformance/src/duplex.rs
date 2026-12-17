//! The IN-PROCESS transport: a pair of byte pipes that live in one address
//! space.
//!
//! The fixture host must be runnable two ways (foundation law L8: a new
//! client can be pointed at the provider without touching anything):
//!
//!   * over a unix socket (or a TCP port) — a client in another process, in
//!     another language, on another machine;
//!   * IN-PROCESS — a client in the same process, with no socket at all.
//!
//! The in-process half is what the conformance suite's own tests use: the
//! host and the client are the same process, so a test proves the CONTRACT
//! rather than the operating system's socket layer.
//!
//! The pipe is a byte stream and nothing more: the contract's own call model
//! (capnp RPC) runs over it exactly as it runs over a socket, so the two
//! transports are carriers, not dialects.
//!
//! # Two directions, two buffers
//!
//! A pipe pair is TWO one-way channels: what the client writes, the server
//! reads, and the other way round — never the same bytes twice. A single
//! shared buffer would let each end read its OWN writes, which is exactly
//! what a byte stream must never do.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// The shared buffer behind one direction of a pipe pair.
struct Shared {
    /// The bytes written so far, not yet read.
    buffer: Mutex<VecDeque<u8>>,
    /// Signalled when the buffer changes or a writer closes.
    signal: Condvar,
}

impl Shared {
    /// A fresh, empty buffer.
    fn new() -> Self {
        Self {
            buffer: Mutex::new(VecDeque::new()),
            signal: Condvar::new(),
        }
    }
}

/// One end of a pipe pair: reads what the other end writes, and vice versa.
pub struct Pipe {
    /// The buffer this end reads from (the other end writes into it).
    read_shared: Arc<Shared>,
    /// The buffer this end writes into (the other end reads from it).
    write_shared: Arc<Shared>,
    /// This end's writer liveness: false once this end can write no more.
    writer_open: Arc<AtomicBool>,
    /// The other end's writer liveness: false once the peer can write no more
    /// (the reader sees EOF then).
    peer_writer_open: Arc<AtomicBool>,
}

impl Pipe {
    /// This end's reader half.
    pub fn reader(&self) -> PipeReader {
        PipeReader {
            shared: Arc::clone(&self.read_shared),
            peer_writer_open: Arc::clone(&self.peer_writer_open),
        }
    }

    /// This end's writer half.
    pub fn writer(&self) -> PipeWriter {
        PipeWriter {
            shared: Arc::clone(&self.write_shared),
            writer_open: Arc::clone(&self.writer_open),
            peer_writer_open: Arc::clone(&self.peer_writer_open),
        }
    }

    /// Split this end into the two halves the RPC runtime wants.
    pub fn split(self) -> (PipeReader, PipeWriter) {
        let reader = self.reader();
        let writer = self.writer();
        std::mem::forget(self);
        (reader, writer)
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.writer_open.store(false, Ordering::SeqCst);
        self.write_shared.signal.notify_all();
    }
}

/// The reading half of a pipe.
pub struct PipeReader {
    /// The shared buffer.
    shared: Arc<Shared>,
    /// The peer's writer liveness.
    peer_writer_open: Arc<AtomicBool>,
}

impl Read for PipeReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut buffer = self.shared.buffer.lock().unwrap();
        loop {
            if !buffer.is_empty() {
                let count = std::cmp::min(buf.len(), buffer.len());
                for slot in buf.iter_mut().take(count) {
                    *slot = buffer.pop_front().unwrap();
                }
                return Ok(count);
            }
            if !self.peer_writer_open.load(Ordering::SeqCst) {
                // EOF: the peer will write no more.
                return Ok(0);
            }
            buffer = self.shared.signal.wait(buffer).unwrap();
        }
    }
}

/// The writing half of a pipe.
pub struct PipeWriter {
    /// The shared buffer.
    shared: Arc<Shared>,
    /// This end's writer liveness.
    writer_open: Arc<AtomicBool>,
    /// The peer's writer liveness.
    peer_writer_open: Arc<AtomicBool>,
}

impl Write for PipeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !self.peer_writer_open.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "the peer end of the pipe is gone",
            ));
        }
        let mut buffer = self.shared.buffer.lock().unwrap();
        buffer.extend(buf.iter().copied());
        drop(buffer);
        self.shared.signal.notify_all();
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for PipeWriter {
    fn drop(&mut self) {
        self.writer_open.store(false, Ordering::SeqCst);
        self.shared.signal.notify_all();
    }
}

/// Make a pair of connected pipes.
///
/// The first is the "server" end, the second the "client" end: what the
/// client writes, the server reads, and the other way round.
pub fn pipe() -> (Pipe, Pipe) {
    let server_to_client = Arc::new(Shared::new());
    let client_to_server = Arc::new(Shared::new());
    let open_a = Arc::new(AtomicBool::new(true));
    let open_b = Arc::new(AtomicBool::new(true));
    (
        Pipe {
            read_shared: Arc::clone(&server_to_client),
            write_shared: Arc::clone(&client_to_server),
            writer_open: Arc::clone(&open_a),
            peer_writer_open: Arc::clone(&open_b),
        },
        Pipe {
            read_shared: Arc::clone(&client_to_server),
            write_shared: Arc::clone(&server_to_client),
            writer_open: Arc::clone(&open_b),
            peer_writer_open: Arc::clone(&open_a),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_end_writes_the_other_reads() {
        let (server, client) = pipe();
        let (mut server_reader, mut server_writer) = server.split();
        let (mut client_reader, mut client_writer) = client.split();
        client_writer.write_all(b"hello").unwrap();
        let mut buf = [0u8; 5];
        server_reader.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"hello");
        server_writer.write_all(b"world").unwrap();
        let mut buf = [0u8; 5];
        client_reader.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"world");
    }

    #[test]
    fn an_end_never_reads_its_own_writes() {
        let (server, client) = pipe();
        let mut client_reader = client.reader();
        let mut client_writer = client.writer();
        client_writer.write_all(b"mine").unwrap();
        // The client's own bytes live in the client's own direction, so the
        // reader half of the SAME end must not see them.
        assert!(client_reader.shared.buffer.lock().unwrap().is_empty());
        // The other end's reader does see them.
        let mut server_reader = server.reader();
        let mut buf = [0u8; 4];
        server_reader.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"mine");
    }

    #[test]
    fn a_dropped_writer_ends_the_read() {
        let (server, client) = pipe();
        let mut server_reader = server.reader();
        let client_writer = client.writer();
        drop(client_writer);
        let mut buf = [0u8; 4];
        assert_eq!(server_reader.read(&mut buf).unwrap(), 0);
    }
}
