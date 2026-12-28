//! A TCP stream whose read timeout reads as `WouldBlock` on every system.
//!
//! A socket with a read timeout reports an idle read as `WouldBlock` on Linux and macOS and as
//! `TimedOut` on Windows. `tungstenite` continues a handshake only after `WouldBlock`; without
//! this type a handshake on Windows fails as soon as one read waits longer than the poll time.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;

/// An idle read's `TimedOut` as `WouldBlock`; every other result as it is.
pub(crate) fn idle_as_would_block(result: std::io::Result<usize>) -> std::io::Result<usize> {
    match result {
        Err(e) if e.kind() == ErrorKind::TimedOut => Err(ErrorKind::WouldBlock.into()),
        other => other,
    }
}

/// The stream under a TLS connection that is polled with a read timeout.
#[derive(Debug)]
pub(crate) struct PollStream(pub(crate) TcpStream);

impl Read for PollStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        idle_as_would_block(self.0.read(buf))
    }
}

impl Write for PollStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::net::TcpListener;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_timed_out_read_is_would_block_and_other_results_stay() {
        let timed_out = Err(std::io::Error::from(ErrorKind::TimedOut));
        assert_eq!(
            idle_as_would_block(timed_out).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        let reset = Err(std::io::Error::from(ErrorKind::ConnectionReset));
        assert_eq!(
            idle_as_would_block(reset).unwrap_err().kind(),
            ErrorKind::ConnectionReset
        );
        assert_eq!(idle_as_would_block(Ok(3)).unwrap(), 3);
    }

    #[test]
    fn an_idle_read_of_a_silent_peer_is_would_block_on_this_system() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (_silent, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let mut polled = PollStream(stream);
        let error = polled.read(&mut [0; 8]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::WouldBlock);
    }
}
