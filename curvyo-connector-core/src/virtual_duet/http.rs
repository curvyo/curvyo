//! The virtual Duet's web port: HTTP/1.1 requests on bytes, answered in the order they come.
//!
//! Assumptions (the wiki pages do not say; unverified against a board): a request needs its
//! `Content-Length` for a body and chunked bodies are answered `400`; the session key is a
//! number sent as `X-Session-Key`; `rr_model` ignores `flags`; an unknown `rr_model` key
//! answers `null` as its result; a path the board does not know answers `404`; keep-alive is
//! offered only when the double is built for it.

use serde_json::{Value, json};

use super::VirtualDuet;

/// A request as the double reads it.
struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    key: Option<String>,
    body: Vec<u8>,
    close: bool,
}

/// The answer before its framing.
struct Reply {
    code: u16,
    text: &'static str,
    kind: &'static str,
    body: Vec<u8>,
}

impl Reply {
    fn json(value: &Value) -> Self {
        Self {
            code: 200,
            text: "OK",
            kind: "application/json",
            body: value.to_string().into_bytes(),
        }
    }

    fn plain(code: u16, text: &'static str, body: Vec<u8>) -> Self {
        Self {
            code,
            text,
            kind: "text/plain",
            body,
        }
    }
}

fn decode(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        if let Some(v) = hex {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl VirtualDuet {
    /// Bytes from the client. Requests are served as soon as they are complete.
    pub fn receive(&mut self, bytes: &[u8]) {
        if self.closed {
            return;
        }
        self.rx.extend_from_slice(bytes);
        while !self.closed {
            let Some(head_end) = self.rx.windows(4).position(|w| w == b"\r\n\r\n") else {
                return;
            };
            let head = String::from_utf8_lossy(&self.rx[..head_end]).into_owned();
            let mut lines = head.split("\r\n");
            let request_line = lines.next().unwrap_or("").to_owned();
            let mut length = 0usize;
            let mut key = None;
            let mut close = false;
            let mut chunked = false;
            for line in lines {
                let Some((name, value)) = line.split_once(':') else {
                    continue;
                };
                let value = value.trim();
                match name.trim().to_ascii_lowercase().as_str() {
                    "content-length" => length = value.parse().unwrap_or(0),
                    "x-session-key" => key = Some(value.to_owned()),
                    "connection" => close = value.eq_ignore_ascii_case("close"),
                    "transfer-encoding" => chunked = value.eq_ignore_ascii_case("chunked"),
                    _ => {}
                }
            }
            let body_at = head_end + 4;
            if self.rx.len() < body_at + length {
                return;
            }
            let body = self.rx[body_at..body_at + length].to_vec();
            self.rx.drain(..body_at + length);
            self.requests.push(request_line.clone());
            let mut parts = request_line.split(' ');
            let method = parts.next().unwrap_or("").to_owned();
            let target = parts.next().unwrap_or("");
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            let query = query
                .split('&')
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let (k, v) = p.split_once('=').unwrap_or((p, ""));
                    (decode(k), decode(v))
                })
                .collect();
            let request = Request {
                method,
                path: path.trim_start_matches('/').to_owned(),
                query,
                key,
                body,
                close,
            };
            let reply = if chunked {
                Reply::plain(400, "Bad Request", Vec::new())
            } else {
                self.route(&request)
            };
            self.respond(&reply, request.close);
        }
    }

    fn respond(&mut self, reply: &Reply, client_close: bool) {
        let close = client_close || !self.keep_alive;
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n",
            reply.code,
            reply.text,
            reply.kind,
            reply.body.len(),
            if close { "close" } else { "keep-alive" }
        );
        self.out.extend_from_slice(head.as_bytes());
        self.out.extend_from_slice(&reply.body);
        self.closed = close;
    }

    fn route(&mut self, r: &Request) -> Reply {
        let arg = |name: &str| {
            r.query
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        if r.path == "rr_connect" {
            return self.connect(arg("password").unwrap_or(""));
        }
        let key_ok = self
            .session_key
            .is_none_or(|k| r.key.as_deref() == Some(&k.to_string()));
        if !self.connected || !key_ok {
            return Reply::plain(401, "Unauthorized", Vec::new());
        }
        match (r.method.as_str(), r.path.as_str()) {
            ("POST", "rr_upload") => {
                let name = arg("name").unwrap_or("").to_owned();
                if self.refuse_uploads || name.is_empty() {
                    return Reply::json(&json!({"err": 1}));
                }
                self.files.insert(name, r.body.clone());
                Reply::json(&json!({"err": 0}))
            }
            ("GET", "rr_download") => match self.files.get(arg("name").unwrap_or("")) {
                Some(bytes) => {
                    let mut bytes = bytes.clone();
                    if self.corrupt_readback
                        && let Some(last) = bytes.last_mut()
                    {
                        *last = last.wrapping_add(1);
                    }
                    Reply {
                        code: 200,
                        text: "OK",
                        kind: "application/octet-stream",
                        body: bytes,
                    }
                }
                None => Reply::plain(404, "Not Found", Vec::new()),
            },
            ("GET", "rr_gcode") => {
                self.gcode_request(arg("gcode").unwrap_or(""));
                Reply::json(&json!({"buff": 240}))
            }
            ("GET", "rr_reply") => {
                let text = std::mem::take(&mut self.reply);
                Reply::plain(200, "OK", text.into_bytes())
            }
            ("GET", "rr_model") => {
                let key = arg("key").unwrap_or("");
                Reply::json(&json!({
                    "key": key,
                    "flags": arg("flags").unwrap_or(""),
                    "result": self.model(key),
                }))
            }
            _ => Reply::plain(404, "Not Found", Vec::new()),
        }
    }

    fn connect(&mut self, password: &str) -> Reply {
        if password != self.password {
            return Reply::json(&json!({"err": 1}));
        }
        if self.sessions_full {
            return Reply::json(&json!({"err": 2}));
        }
        self.connected = true;
        let mut answer = json!({"err": 0, "sessionTimeout": 8000, "boardType": "duetwifi102"});
        if let Some(key) = self.session_key.as_mut() {
            *key += 1;
            answer["sessionKey"] = json!(*key);
        }
        Reply::json(&answer)
    }

    /// The object model's value at `key` (`null` for a key the double does not know).
    fn model(&self, key: &str) -> Value {
        match key {
            "state.status" => json!(self.status.word()),
            "job" => {
                let mut job = json!({
                    "file": self.run.as_ref().map_or(json!({}), |r| json!({
                        "fileName": r.name,
                        "size": r.text.len(),
                    })),
                    "filePosition": self.run.as_ref().map_or(0, |r| r.offset),
                    "lastFileAborted": self.last.aborted,
                    "lastFileCancelled": self.last.cancelled,
                });
                if let Some(name) = &self.last.name {
                    job["lastFileName"] = json!(name);
                }
                job
            }
            "move.axes" => {
                // The double has no work offsets: the user position is the machine position.
                let at = self.board.position();
                Value::Array(
                    ["X", "Y", "Z"]
                        .iter()
                        .zip(self.axes)
                        .zip(at)
                        .map(|((letter, (min, max)), here)| {
                            json!({
                                "letter": letter, "homed": self.homed, "min": min, "max": max,
                                "machinePosition": here, "userPosition": here,
                            })
                        })
                        .collect(),
                )
            }
            _ => Value::Null,
        }
    }
}
