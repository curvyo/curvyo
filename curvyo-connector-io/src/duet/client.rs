//! The Duet's session and its one request in flight (`specs/bkdk` S3j-C10 to C12, ADR fmbs): one
//! keep-alive stream, `rr_connect` before the first request, the key on every later one, one
//! reconnect on a `401`, and a request held back while the board closes and the link reopens.
//!
//! Pure: the bytes read and the time since the server's start come in, the bytes to write go out.
//! **Unverified against a board:** that a session key outlives a reopened connection (a `401`
//! answers it with one new `rr_connect`).

use std::time::Duration;

use super::http::{Parser, Req, Response};
use super::response::{self, Fail};

/// How long an ordinary request may stay unanswered.
const TIMEOUT: Duration = Duration::from_secs(8);
/// How long an upload may.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// What a turn of the client gave back.
#[derive(Debug, PartialEq)]
pub(super) enum Got {
    /// The answer to the request asked for.
    Answer(Req, Response),
    /// The request asked for failed.
    Failed(Req, Fail),
}

/// The client.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // independent switches of one connection
pub(super) struct Client {
    host: String,
    key: Option<String>,
    session: bool,
    parser: Parser,
    /// The request asked for and not answered.
    user: Option<Req>,
    /// Bytes of the request in flight (the connect or the user's) are out and not answered.
    on_wire: bool,
    /// The request in flight is the `rr_connect` of the session.
    connecting: bool,
    /// A `401` was already answered by a new session for this request.
    reconnected: bool,
    out: Vec<u8>,
    /// Bytes that wait for the link to be open again.
    held: Vec<u8>,
    /// The board said it closes (or the stream ended): nothing is written until the reopen.
    closing: bool,
    up: bool,
    since: Duration,
    close_link: Option<String>,
}

impl Client {
    pub(super) fn new(host: &str) -> Self {
        Self {
            host: host.to_owned(),
            key: None,
            session: false,
            parser: Parser::default(),
            user: None,
            on_wire: false,
            connecting: false,
            reconnected: false,
            out: Vec::new(),
            held: Vec::new(),
            closing: false,
            up: false,
            since: Duration::ZERO,
            close_link: None,
        }
    }

    /// Whether a request is asked for and not answered.
    pub(super) fn busy(&self) -> bool {
        self.user.is_some()
    }

    /// The bytes to write now.
    pub(super) fn bytes_out(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Why the stream is to be closed and opened again, once.
    pub(super) fn take_close(&mut self) -> Option<String> {
        self.close_link.take()
    }

    /// Puts `req` in place of the request that waits for the session, when there is one: the
    /// Stop that finds the poll still connecting rides the same connect. True when it did.
    pub(super) fn replace_while_connecting(&mut self, req: Req) -> bool {
        if self.connecting && self.user.is_some() {
            self.user = Some(req);
            return true;
        }
        false
    }

    /// Asks `req`; the caller checked that [`Self::busy`] is false.
    pub(super) fn send(&mut self, req: Req, at: Duration) {
        self.user = Some(req);
        self.reconnected = false;
        self.start(at);
    }

    fn start(&mut self, at: Duration) {
        let bytes = if self.session {
            self.connecting = false;
            self.user
                .as_ref()
                .map(|r| r.bytes(&self.host, self.key.as_deref()))
        } else {
            self.connecting = true;
            Some(Req::Connect.bytes(&self.host, None))
        };
        if let Some(bytes) = bytes {
            self.emit(bytes, at);
        }
    }

    fn emit(&mut self, bytes: Vec<u8>, at: Duration) {
        self.on_wire = true;
        if self.closing || !self.up {
            self.held = bytes;
        } else {
            self.out = bytes;
            self.since = at;
        }
    }

    /// The bytes read; the answer when one is complete.
    pub(super) fn feed(&mut self, bytes: &[u8], at: Duration) -> Option<Got> {
        let response = match self.parser.feed(bytes) {
            Ok(Some(response)) => response,
            Ok(None) => return None,
            Err(_) => {
                self.parser.clear();
                self.on_wire = false;
                self.close_link = Some(Fail::Unreadable.words().to_owned());
                return self.user.take().map(|r| Got::Failed(r, Fail::Unreadable));
            }
        };
        self.on_wire = false;
        if response.close {
            self.closing = true;
        }
        if self.connecting {
            return self.connected(&response, at);
        }
        if response.code == 401 && self.user.is_some() {
            if self.reconnected {
                return self.user.take().map(|r| Got::Failed(r, Fail::Session));
            }
            self.reconnected = true;
            self.session = false;
            self.key = None;
            self.start(at);
            return None;
        }
        self.user.take().map(|r| Got::Answer(r, response))
    }

    fn connected(&mut self, response: &Response, at: Duration) -> Option<Got> {
        match response::connect(response) {
            Ok(key) => {
                self.key = key;
                self.session = true;
                self.connecting = false;
                self.start(at);
                None
            }
            Err(fail) => {
                self.connecting = false;
                self.user.take().map(|r| Got::Failed(r, fail))
            }
        }
    }

    /// The clock: a request unanswered for too long fails, and the stream is closed so a late
    /// answer cannot be taken for the next one.
    pub(super) fn tick(&mut self, at: Duration) -> Option<Got> {
        let limit = match &self.user {
            Some(Req::Upload { .. }) => UPLOAD_TIMEOUT,
            _ => TIMEOUT,
        };
        if self.on_wire && self.up && !self.closing && at.saturating_sub(self.since) > limit {
            self.on_wire = false;
            self.connecting = false;
            self.parser.clear();
            self.close_link = Some(Fail::Timeout.words().to_owned());
            return self.user.take().map(|r| Got::Failed(r, Fail::Timeout));
        }
        None
    }

    /// The stream opened (`true`) or was lost (`false`). A request that was in flight when the
    /// old stream went is asked again, but for `M32`, which may have run: that one fails.
    pub(super) fn link(&mut self, up: bool, at: Duration) -> Option<Got> {
        self.up = up;
        self.parser.clear();
        self.out.clear();
        if !up {
            return None;
        }
        self.closing = false;
        if !self.held.is_empty() {
            self.out = std::mem::take(&mut self.held);
            self.since = at;
            return None;
        }
        if self.on_wire {
            return match &self.user {
                Some(req) if !self.connecting && !req.repeatable() => {
                    self.on_wire = false;
                    self.user.take().map(|r| Got::Failed(r, Fail::Closed))
                }
                Some(_) => {
                    self.start(at);
                    None
                }
                None => None,
            };
        }
        None
    }

    /// The board ended the stream. True when nothing is lost by it (nothing in flight, or the
    /// answer said it would close): the link reopens at once and silently.
    pub(super) fn board_closed(&mut self) -> bool {
        let silent = self.closing || !self.on_wire;
        if silent {
            self.closing = true;
            self.parser.clear();
        }
        silent
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const T0: Duration = Duration::ZERO;

    fn answer(body: &str, close: bool) -> Vec<u8> {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n{body}",
            body.len(),
            if close { "close" } else { "keep-alive" }
        )
        .into_bytes()
    }

    fn up() -> Client {
        let mut c = Client::new("duet.local");
        assert!(c.link(true, T0).is_none());
        c
    }

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn s3j_c10_the_first_request_connects_and_later_ones_carry_the_key() {
        let mut c = up();
        c.send(Req::Reply, T0);
        assert!(text(c.bytes_out()).starts_with("GET /rr_connect?password=reprap "));
        assert!(
            c.feed(&answer(r#"{"err":0,"sessionKey":9}"#, false), T0)
                .is_none()
        );
        assert!(
            text(c.bytes_out())
                .contains("GET /rr_reply HTTP/1.1\r\nHost: duet.local\r\nX-Session-Key: 9\r\n")
        );
        let got = c.feed(&answer("ok", false), T0).unwrap();
        assert!(matches!(got, Got::Answer(Req::Reply, _)));
        c.send(Req::Reply, T0);
        assert!(text(c.bytes_out()).contains("X-Session-Key: 9"));
    }

    #[test]
    fn s3j_c10_a_401_reconnects_once_and_asks_again() {
        let mut c = up();
        c.send(Req::Reply, T0);
        c.bytes_out();
        c.feed(&answer(r#"{"err":0,"sessionKey":9}"#, false), T0);
        c.bytes_out();
        let unauthorised = b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n";
        assert!(c.feed(unauthorised, T0).is_none());
        assert!(text(c.bytes_out()).starts_with("GET /rr_connect"));
        c.feed(&answer(r#"{"err":0,"sessionKey":10}"#, false), T0);
        assert!(text(c.bytes_out()).contains("X-Session-Key: 10"));
        let got = c.feed(unauthorised, T0).unwrap();
        assert_eq!(got, Got::Failed(Req::Reply, Fail::Session));
    }

    #[test]
    fn s3j_c10_password_and_full_sessions_name_their_cause() {
        for (body, fail) in [
            (r#"{"err":1}"#, Fail::Password),
            (r#"{"err":2}"#, Fail::Sessions),
        ] {
            let mut c = up();
            c.send(Req::Reply, T0);
            c.bytes_out();
            let got = c.feed(&answer(body, false), T0).unwrap();
            assert_eq!(got, Got::Failed(Req::Reply, fail));
            assert!(!c.busy());
        }
    }

    #[test]
    fn s3j_c10_a_closing_answer_holds_the_next_request_until_the_link_reopens() {
        let mut c = up();
        c.send(Req::Reply, T0);
        c.bytes_out();
        c.feed(&answer(r#"{"err":0,"sessionKey":9}"#, true), T0);
        assert!(c.bytes_out().is_empty(), "written to a closing connection");
        assert!(c.board_closed(), "the close was announced");
        c.link(false, T0);
        c.link(true, T0);
        assert!(text(c.bytes_out()).contains("GET /rr_reply"));
    }

    #[test]
    fn s3j_c10_a_close_with_a_request_in_flight_is_a_loss_and_the_request_is_asked_again() {
        let mut c = up();
        c.send(Req::Reply, T0);
        c.bytes_out();
        c.feed(&answer(r#"{"err":0,"sessionKey":9}"#, false), T0);
        c.bytes_out();
        assert!(!c.board_closed());
        c.link(false, T0);
        assert!(c.link(true, T0).is_none());
        assert!(text(c.bytes_out()).contains("GET /rr_reply"));
    }

    #[test]
    fn s3j_c11_a_lost_m32_is_not_asked_again() {
        let mut c = up();
        c.send(Req::Gcode("M32 \"x\"".into()), T0);
        c.bytes_out();
        c.feed(&answer(r#"{"err":0,"sessionKey":9}"#, false), T0);
        c.bytes_out();
        c.link(false, T0);
        let got = c.link(true, T0).unwrap();
        assert!(matches!(got, Got::Failed(Req::Gcode(_), Fail::Closed)));
        assert!(c.bytes_out().is_empty());
    }

    #[test]
    fn s3j_c12_an_unanswered_request_times_out_and_asks_for_a_new_stream() {
        let mut c = up();
        c.send(Req::Reply, T0);
        c.bytes_out();
        assert!(c.tick(Duration::from_secs(7)).is_none());
        let got = c.tick(Duration::from_secs(9)).unwrap();
        assert_eq!(got, Got::Failed(Req::Reply, Fail::Timeout));
        assert!(c.take_close().is_some());
    }

    #[test]
    fn s3j_c10_an_unreadable_answer_fails_the_request_and_names_it() {
        let mut c = up();
        c.send(Req::Reply, T0);
        c.bytes_out();
        let got = c
            .feed(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n", T0)
            .unwrap();
        assert_eq!(got, Got::Failed(Req::Reply, Fail::Unreadable));
    }
}
