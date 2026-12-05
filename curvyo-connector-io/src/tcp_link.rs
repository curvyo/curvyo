//! The TCP socket of a GRBL machine on the network (`specs/0173` slice 1, adrs NT2): resolves and
//! connects with a time limit and makes the stream the shared link loop reads. The only module
//! that touches a socket of a controller; another transport replaces this module and one arm of
//! `controller_link::Endpoint`.
//!
//! Name resolution has no time limit in `std`, so a shutdown waits at most the resolver's own
//! limit plus the connect limit for this thread's join.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _};
use std::time::Instant;

use crate::controller_link::{LinkStream, OpenProblem, READ_TIMEOUT};
use crate::hub::TcpSettings;

/// A connected socket whose end of stream is a lost link, not "no bytes yet".
struct TcpLink(TcpStream);

impl Read for TcpLink {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(buf)? {
            0 if !buf.is_empty() => Err(std::io::Error::new(
                ErrorKind::ConnectionAborted,
                "the machine closed the connection",
            )),
            n => Ok(n),
        }
    }
}

impl Write for TcpLink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// The words for a failed attempt to reach `address`: the app's status names it, the terminal
/// does not.
#[must_use]
pub fn problem(address: &str, why: &str) -> OpenProblem {
    OpenProblem {
        detail: format!("Cannot reach {address}: {why}"),
        notice: format!("Cannot reach the network machine: {why}"),
    }
}

fn words(error: &std::io::Error, settings: &TcpSettings) -> String {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => {
            format!(
                "timed out after {} s",
                settings.timing.connect.as_secs_f64()
            )
        }
        ErrorKind::ConnectionRefused => "connection refused".to_owned(),
        _ => error.to_string(),
    }
}

/// Resolves `host:port` and connects to the first address that answers, all within
/// `timing.connect`.
pub(crate) fn open(settings: &TcpSettings) -> Result<Box<dyn LinkStream>, OpenProblem> {
    let address = settings.link_name();
    let fail = |e: &std::io::Error| problem(&address, &words(e, settings));
    let started = Instant::now();
    let addresses: Vec<SocketAddr> = (settings.host.as_str(), settings.port)
        .to_socket_addrs()
        .map_err(|e| fail(&e))?
        .collect();
    let mut last = std::io::Error::new(ErrorKind::NotFound, "the name has no address");
    for addr in addresses {
        let left = settings.timing.connect.saturating_sub(started.elapsed());
        if left.is_zero() {
            last = std::io::Error::from(ErrorKind::TimedOut);
            break;
        }
        match TcpStream::connect_timeout(&addr, left) {
            Ok(stream) => {
                // `?`, `!`, `~` and 0x18 are single bytes: Nagle would hold a stop back.
                stream.set_nodelay(true).map_err(|e| fail(&e))?;
                stream
                    .set_read_timeout(Some(READ_TIMEOUT))
                    .map_err(|e| fail(&e))?;
                stream
                    .set_write_timeout(Some(settings.timing.write))
                    .map_err(|e| fail(&e))?;
                return Ok(Box::new(TcpLink(stream)));
            }
            Err(e) => last = e,
        }
    }
    Err(fail(&last))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grbl::Timing;

    fn settings(host: &str, port: u16) -> TcpSettings {
        TcpSettings {
            host: host.to_owned(),
            port,
            spindle: false,
            timing: Timing::default(),
        }
    }

    #[test]
    fn the_status_names_the_address_and_the_terminal_does_not() {
        let p = problem("ortur.local:23", "connection refused");
        assert_eq!(p.detail, "Cannot reach ortur.local:23: connection refused");
        assert_eq!(
            p.notice,
            "Cannot reach the network machine: connection refused"
        );
        assert!(!p.notice.contains("ortur"));
    }

    #[test]
    fn a_refused_connect_is_named_and_a_closed_peer_is_a_lost_link() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut stream = open(&settings("127.0.0.1", port)).unwrap();
        let (peer, _) = listener.accept().unwrap();
        let mut buf = [0_u8; 8];
        // Quiet: a timeout, which the loop reads as no bytes.
        let quiet = stream.read(&mut buf).unwrap_err();
        assert!(matches!(
            quiet.kind(),
            ErrorKind::WouldBlock | ErrorKind::TimedOut
        ));
        drop(peer);
        let closed = loop {
            match stream.read(&mut buf) {
                Err(e) if e.kind() == ErrorKind::ConnectionAborted => break e,
                Err(_) => {}
                Ok(n) => panic!("read {n} bytes"),
            }
        };
        assert!(closed.to_string().contains("closed"));
        drop(listener);
        let refused = open(&settings("127.0.0.1", port)).err().unwrap();
        assert!(
            refused.detail.ends_with("connection refused"),
            "{}",
            refused.detail
        );
    }
}
