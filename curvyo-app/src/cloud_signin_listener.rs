//! The one-request listener of a desktop sign-in on `127.0.0.1` (exception X1 of ADR 7xv5, ADR
//! k68q note b3): IPv4 loopback only, one connection at a time, only the right path with the
//! app's own `state` is answered, nothing else is, and it ends at the first right request, on
//! Cancel or when the time is up.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curvyo_account_core::app_signin::{Loopback, parse_loopback};

/// The most of a request the listener reads before it gives up on it.
const HEAD_MAX: usize = 8 * 1024;
/// How long one connection may take to send its head.
const READ_LIMIT: Duration = Duration::from_secs(5);
/// How often a quiet listener looks at Cancel and the clock.
const TICK: Duration = Duration::from_millis(25);
/// How often a connection that is silent looks at Cancel.
const READ_TICK: Duration = Duration::from_millis(100);

/// How the listener ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// A request of this sign-in came and was answered.
    Answered,
    /// Cancel.
    Cancelled,
    /// The time was up.
    TimedOut,
}

/// A listener bound on a free port of `127.0.0.1`.
pub(crate) struct Bound {
    listener: TcpListener,
    port: u16,
}

/// Binds `127.0.0.1` on a free port (never another interface, never `[::1]`).
pub(crate) fn bind() -> std::io::Result<Bound> {
    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    Ok(Bound { listener, port })
}

impl Bound {
    /// The port the browser is sent back to.
    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// Waits for this sign-in's request: `answer` gets it and returns the page to send; the
    /// listener closes when this returns. A request that is not this sign-in's gets `404`.
    pub(crate) fn run(
        self,
        state: &[u8; 32],
        cancel: &AtomicBool,
        limit: Duration,
        answer: impl FnOnce(Loopback) -> String,
    ) -> End {
        let started = Instant::now();
        loop {
            if cancel.load(Ordering::SeqCst) {
                return End::Cancelled;
            }
            if started.elapsed() >= limit {
                return End::TimedOut;
            }
            match self.listener.accept() {
                Ok((mut stream, peer)) => {
                    if !peer.ip().is_loopback() {
                        continue;
                    }
                    let Some(head) = read_head(&mut stream, cancel) else {
                        continue;
                    };
                    if let Some(landing) = parse_loopback(&head, state) {
                        let page = answer(landing);
                        let _ = respond(&mut stream, "200 OK", &page);
                        return End::Answered;
                    }
                    let _ = respond(&mut stream, "404 Not Found", "");
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(TICK),
                Err(_) => std::thread::sleep(TICK),
            }
        }
    }
}

/// The request head (up to the blank line), `None` when it is too long, never ends or Cancel came.
fn read_head(stream: &mut TcpStream, cancel: &AtomicBool) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TICK)).ok()?;
    stream.set_write_timeout(Some(READ_LIMIT)).ok()?;
    let started = Instant::now();
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        if cancel.load(Ordering::SeqCst)
            || started.elapsed() >= READ_LIMIT
            || head.len() >= HEAD_MAX
        {
            return None;
        }
        let room = chunk.len().min(HEAD_MAX - head.len());
        match stream.read(&mut chunk[..room]) {
            Ok(0) => break,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return None,
        }
    }
    String::from_utf8(head).ok()
}

/// One fixed response; the page has no script and no link, and nothing may be kept or referred.
fn respond(stream: &mut TcpStream, status: &str, page: &str) -> std::io::Result<()> {
    let headers = if page.is_empty() {
        String::new()
    } else {
        "Content-Type: text/html; charset=utf-8\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n"
            .to_owned()
    };
    let response = format!(
        "HTTP/1.1 {status}\r\n{headers}Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{page}",
        page.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;
    use std::thread::JoinHandle;

    use curvyo_account_core::Secret;
    use curvyo_account_core::app_signin::{Landing, Outcome, loopback_location};

    use super::*;

    const STATE: [u8; 32] = [7; 32];

    fn target(state: &[u8; 32], outcome: &Outcome<'_>) -> String {
        loopback_location(1, state, "keycloak", outcome)
            .strip_prefix("http://127.0.0.1:1")
            .unwrap()
            .to_owned()
    }

    /// One request, its whole answer.
    fn get(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut text = String::new();
        let _ = stream.read_to_string(&mut text);
        text
    }

    type Run = JoinHandle<(End, Option<Landing>)>;

    fn spawn(limit: Duration) -> (u16, Arc<AtomicBool>, Run) {
        let bound = bind().unwrap();
        let port = bound.port();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let handle = std::thread::spawn(move || {
            let mut seen = None;
            let end = bound.run(&STATE, &flag, limit, |landing| {
                seen = Some(landing.landing);
                "<p>done</p>".to_owned()
            });
            (end, seen)
        });
        (port, cancel, handle)
    }

    #[test]
    fn it_listens_on_ipv4_loopback_only() {
        let bound = bind().unwrap();
        let address = bound.listener.local_addr().unwrap();
        assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert!(address.port() >= 1024);
    }

    #[test]
    fn strangers_get_404_and_the_right_request_ends_it_with_the_fixed_page() {
        let (port, _cancel, handle) = spawn(Duration::from_secs(30));
        let code = Secret([3; 32]);
        for stranger in [
            "/favicon.ico".to_owned(),
            "/".to_owned(),
            target(&[8; 32], &Outcome::Ok(&code)),
            "/curvyo-signin".to_owned(),
        ] {
            let answer = get(port, &stranger);
            assert!(answer.starts_with("HTTP/1.1 404"), "{stranger}: {answer}");
            assert!(!answer.contains("<p>"));
        }
        let answer = get(port, &target(&STATE, &Outcome::Ok(&code)));
        assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
        let lower = answer.to_ascii_lowercase();
        for header in [
            "content-type: text/html; charset=utf-8",
            "content-security-policy: default-src 'none'; style-src 'unsafe-inline'",
            "cache-control: no-store",
            "referrer-policy: no-referrer",
            "connection: close",
        ] {
            assert!(lower.contains(header), "{header}");
        }
        assert!(answer.ends_with("<p>done</p>"));
        let (end, seen) = handle.join().unwrap();
        assert_eq!(end, End::Answered);
        assert_eq!(seen, Some(Landing::Ok(code)));
        assert!(
            TcpStream::connect(("127.0.0.1", port)).is_err(),
            "nothing listens after the answer"
        );
    }

    #[test]
    fn a_preconnect_that_sends_nothing_and_a_too_long_head_do_not_stop_the_wait() {
        let (port, _cancel, handle) = spawn(Duration::from_secs(30));
        // A browser's speculative connection: opened, nothing sent, closed.
        drop(TcpStream::connect(("127.0.0.1", port)).unwrap());
        let mut long = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let _ = long.write_all(&vec![b'A'; 20_000]);
        drop(long);
        let answer = get(port, &target(&STATE, &Outcome::Incomplete));
        assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
        assert_eq!(handle.join().unwrap().0, End::Answered);
    }

    #[test]
    fn cancel_and_the_time_limit_stop_it_and_close_the_port() {
        let (port, cancel, handle) = spawn(Duration::from_secs(30));
        cancel.store(true, Ordering::SeqCst);
        assert_eq!(handle.join().unwrap(), (End::Cancelled, None));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());

        let (port, _cancel, handle) = spawn(Duration::from_millis(100));
        assert_eq!(handle.join().unwrap(), (End::TimedOut, None));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    }
}
