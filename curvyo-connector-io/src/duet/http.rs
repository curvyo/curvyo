//! The requests Curvyo sends a Duet and the reader of its answers (`specs/bkdk` S3j-C10 to C13,
//! ADR fmbs): HTTP/1.1 on one stream, `Content-Length` bodies only, the session key in
//! `X-Session-Key`.
//!
//! **UNVERIFIED against a board** (the virtual Duet speaks what the `Duet3D` wiki's "HTTP
//! requests" page says): that `rr_gcode`, `rr_model`, `rr_reply`, `rr_upload`, `rr_download` and
//! `rr_connect` take these query forms, that `rr_connect?password=reprap` is the answer to a
//! board with no password, and that every answer carries a `Content-Length`. A chunked answer is
//! not read: it is named, never guessed.

use std::fmt::Write as _;

/// The password a board with none set takes (`RepRapFirmware`'s default).
const DEFAULT_PASSWORD: &str = "reprap";
/// The most a response head may be.
const MAX_HEAD: usize = 16 * 1024;
/// The most a response body may be: a job file read back.
const MAX_BODY: usize = 64 * 1024 * 1024;

/// What one request asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Req {
    /// `rr_connect`: the session.
    Connect,
    /// `rr_model?key=<key>`.
    Model(&'static str),
    /// `rr_reply`: what the board printed since.
    Reply,
    /// `rr_gcode?gcode=<line>`.
    Gcode(String),
    /// `rr_upload?name=<name>` with the bytes as body.
    Upload {
        /// The file's path on the board.
        name: String,
        /// The file.
        body: Vec<u8>,
    },
    /// `rr_download?name=<name>`.
    Download(String),
}

impl Req {
    /// Whether the board takes the same request twice with the effect of one.
    pub(super) fn repeatable(&self) -> bool {
        !matches!(self, Self::Gcode(line) if line.trim_start().to_ascii_uppercase().starts_with("M32"))
    }

    /// The request's bytes for `host`, with the session `key` when there is one.
    pub(super) fn bytes(&self, host: &str, key: Option<&str>) -> Vec<u8> {
        let (method, target, body): (&str, String, &[u8]) = match self {
            Self::Connect => (
                "GET",
                format!("/rr_connect?password={DEFAULT_PASSWORD}"),
                &[],
            ),
            Self::Model(k) => (
                "GET",
                format!("/rr_model?key={}&flags=d99v", encode(k)),
                &[],
            ),
            Self::Reply => ("GET", "/rr_reply".to_owned(), &[]),
            Self::Gcode(line) => ("GET", format!("/rr_gcode?gcode={}", encode(line)), &[]),
            Self::Upload { name, body } => (
                "POST",
                format!("/rr_upload?name={}", encode(name)),
                body.as_slice(),
            ),
            Self::Download(name) => ("GET", format!("/rr_download?name={}", encode(name)), &[]),
        };
        let mut head = format!("{method} {target} HTTP/1.1\r\nHost: {host}\r\n");
        if let Some(key) = key.filter(|_| *self != Self::Connect) {
            let _ = write!(head, "X-Session-Key: {key}\r\n");
        }
        if method == "POST" {
            let _ = write!(head, "Content-Length: {}\r\n", body.len());
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }
}

/// Percent-encodes `text` but for the unreserved characters.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Response {
    /// The status code.
    pub(super) code: u16,
    /// The board said it closes the connection after this answer.
    pub(super) close: bool,
    /// The body.
    pub(super) body: Vec<u8>,
}

/// An answer that is not a `Content-Length` HTTP/1.1 response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unreadable;

/// Reads responses from the bytes of the stream, across reads of any size.
#[derive(Debug, Default)]
pub(super) struct Parser {
    buf: Vec<u8>,
}

impl Parser {
    /// Forgets half a response.
    pub(super) fn clear(&mut self) {
        self.buf.clear();
    }

    /// Takes `bytes`; the first response when it is complete.
    ///
    /// # Errors
    /// The bytes are not a response with a `Content-Length` body.
    pub(super) fn feed(&mut self, bytes: &[u8]) -> Result<Option<Response>, Unreadable> {
        self.buf.extend_from_slice(bytes);
        let Some(head_end) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") else {
            if self.buf.len() > MAX_HEAD {
                return Err(Unreadable);
            }
            return Ok(None);
        };
        let head = String::from_utf8_lossy(&self.buf[..head_end]).into_owned();
        let mut lines = head.split("\r\n");
        let status = lines.next().unwrap_or("");
        let mut parts = status.split(' ');
        if !parts.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
            return Err(Unreadable);
        }
        let code: u16 = parts
            .next()
            .and_then(|c| c.parse().ok())
            .ok_or(Unreadable)?;
        let mut length = None;
        let mut close = false;
        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match name.trim().to_ascii_lowercase().as_str() {
                "content-length" => length = Some(value.parse::<usize>().map_err(|_| Unreadable)?),
                "connection" => close = value.eq_ignore_ascii_case("close"),
                "transfer-encoding" => return Err(Unreadable),
                _ => {}
            }
        }
        let length = length.ok_or(Unreadable)?;
        if length > MAX_BODY {
            return Err(Unreadable);
        }
        let body_at = head_end + 4;
        if self.buf.len() < body_at + length {
            return Ok(None);
        }
        let body = self.buf[body_at..body_at + length].to_vec();
        self.buf.drain(..body_at + length);
        Ok(Some(Response { code, close, body }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[test]
    fn s3j_c11_requests_are_the_documented_forms_with_the_session_key() {
        assert_eq!(
            text(&Req::Gcode("M112".into()).bytes("duet.local", Some("77"))),
            "GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: duet.local\r\nX-Session-Key: 77\r\n\r\n"
        );
        assert_eq!(
            text(&Req::Connect.bytes("h", Some("77"))),
            "GET /rr_connect?password=reprap HTTP/1.1\r\nHost: h\r\n\r\n"
        );
        assert_eq!(
            text(&Req::Gcode("M32 \"0:/gcodes/a b.g\"".into()).bytes("h", None)),
            "GET /rr_gcode?gcode=M32%20%220%3A%2Fgcodes%2Fa%20b.g%22 HTTP/1.1\r\nHost: h\r\n\r\n"
        );
        let upload = Req::Upload {
            name: "0:/gcodes/x.g".into(),
            body: b"G0 X1\n".to_vec(),
        };
        assert_eq!(
            text(&upload.bytes("h", Some("5"))),
            "POST /rr_upload?name=0%3A%2Fgcodes%2Fx.g HTTP/1.1\r\nHost: h\r\nX-Session-Key: 5\r\nContent-Length: 6\r\n\r\nG0 X1\n"
        );
        assert!(!Req::Gcode("M32 \"x\"".into()).repeatable());
        assert!(Req::Gcode("M25".into()).repeatable());
    }

    #[test]
    fn s3j_c10_a_response_split_over_reads_is_read_and_two_in_one_read_come_one_by_one() {
        let one = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: keep-alive\r\n\r\nabcd";
        let mut parser = Parser::default();
        for (i, byte) in one.iter().enumerate() {
            let got = parser.feed(&[*byte]).unwrap();
            assert_eq!(got.is_some(), i == one.len() - 1, "{i}");
        }
        let two = [
            &one[..],
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ]
        .concat();
        let first = parser.feed(&two).unwrap().unwrap();
        assert_eq!(first.body, b"abcd");
        assert!(!first.close);
        let second = parser.feed(&[]).unwrap().unwrap();
        assert_eq!((second.code, second.close), (404, true));
    }

    #[test]
    fn s3j_c10_a_chunked_or_lengthless_answer_is_unreadable() {
        for bytes in [
            &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"[..],
            b"HTTP/1.1 200 OK\r\n\r\n",
            b"nonsense\r\n\r\n",
        ] {
            assert_eq!(Parser::default().feed(bytes), Err(Unreadable));
        }
    }
}
