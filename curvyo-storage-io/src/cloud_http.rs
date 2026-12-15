//! The desktop's requests to its cloud's `/api` (ADR k68q note b3): GET and POST of JSON to one
//! `https` address, the bearer in `Authorization` per request and nowhere else, no redirect
//! followed, no cookie, no `Origin`, 64 KiB at most of an answer.

use std::time::Duration;

use crate::catalogue_token::AccessToken;
use crate::http::{HttpError, UreqTransport, read_body};

/// The most bytes read of one answer (the longest is the sessions list, 100 rows of about 100).
pub const REPLY_MAX: usize = 64 * 1024;

/// What the cloud answered: any status, the body as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// The body, at most [`REPLY_MAX`] bytes.
    pub body: Vec<u8>,
}

/// The one door of the desktop's cloud requests; a scripted double stands in for it in tests.
pub trait CloudTransport: Send + Sync {
    /// GET `url`, with `Authorization: Bearer` when `bearer` is given.
    ///
    /// # Errors
    /// [`HttpError`] for no connection, a redirect or an answer over the limit.
    fn get(
        &self,
        url: &str,
        bearer: Option<&AccessToken>,
        timeout: Duration,
    ) -> Result<Reply, HttpError>;

    /// POST `body` as `application/json` to `url`, with `Authorization: Bearer` when `bearer` is
    /// given.
    ///
    /// # Errors
    /// As [`CloudTransport::get`].
    fn post_json(
        &self,
        url: &str,
        body: &str,
        bearer: Option<&AccessToken>,
        timeout: Duration,
    ) -> Result<Reply, HttpError>;
}

/// [`CloudTransport`] over `ureq` with the operating system's trust roots, `https` only.
#[derive(Default)]
pub struct UreqCloud {
    inner: UreqTransport,
}

impl UreqCloud {
    fn finish(
        response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<Reply, HttpError> {
        let mut response = response.map_err(|_| HttpError::Connection)?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            return Err(HttpError::Redirect);
        }
        Ok(Reply {
            status,
            body: read_body(&mut response, REPLY_MAX)?,
        })
    }
}

impl CloudTransport for UreqCloud {
    fn get(
        &self,
        url: &str,
        bearer: Option<&AccessToken>,
        timeout: Duration,
    ) -> Result<Reply, HttpError> {
        let mut request = self
            .inner
            .agent()
            .get(url)
            .config()
            .timeout_global(Some(timeout))
            .build();
        if let Some(token) = bearer {
            request = request.header("Authorization", token.bearer().as_str());
        }
        Self::finish(request.call())
    }

    fn post_json(
        &self,
        url: &str,
        body: &str,
        bearer: Option<&AccessToken>,
        timeout: Duration,
    ) -> Result<Reply, HttpError> {
        let mut request = self
            .inner
            .agent()
            .post(url)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .header("Content-Type", "application/json");
        if let Some(token) = bearer {
            request = request.header("Authorization", token.bearer().as_str());
        }
        Self::finish(request.send(body))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    const T: Duration = Duration::from_secs(5);

    /// A local server answering each connection with the next canned response; the requests it read.
    fn serve(responses: Vec<String>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                // The head, then as much body as it announces (it may arrive in a second segment).
                let mut request = Vec::new();
                let mut buffer = [0_u8; 4096];
                loop {
                    let n = stream.read(&mut buffer).unwrap_or(0);
                    request.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
                    let Some(end) = text.find("\r\n\r\n") else {
                        if n == 0 {
                            break;
                        }
                        continue;
                    };
                    let announced = text
                        .split("content-length: ")
                        .nth(1)
                        .and_then(|rest| rest.split("\r\n").next())
                        .and_then(|n| n.parse::<usize>().ok())
                        .unwrap_or(0);
                    if request.len() >= end + 4 + announced || n == 0 {
                        break;
                    }
                }
                log.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&request).into_owned());
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (format!("http://127.0.0.1:{port}"), seen)
    }

    fn answer(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn plain() -> UreqCloud {
        UreqCloud {
            inner: UreqTransport::new(false),
        }
    }

    #[test]
    fn a_get_carries_the_bearer_in_the_header_only_and_returns_any_status() {
        let (base, seen) = serve(vec![
            answer("200 OK", "{\"a\":1}"),
            answer("401 Unauthorized", "{\"error\":\"signed-out\"}"),
        ]);
        let token = AccessToken::parse("SENTINEL-bearer-0123456789").unwrap();
        let cloud = plain();
        let ok = cloud
            .get(&format!("{base}/api/me"), Some(&token), T)
            .unwrap();
        assert_eq!((ok.status, ok.body.as_slice()), (200, &b"{\"a\":1}"[..]));
        let no = cloud.get(&format!("{base}/api/me"), None, T).unwrap();
        assert_eq!(no.status, 401);
        let requests = seen.lock().unwrap().clone();
        assert!(requests[0].starts_with("GET /api/me HTTP/1.1"));
        assert!(
            requests[0]
                .to_ascii_lowercase()
                .contains("authorization: bearer sentinel-bearer-0123456789")
        );
        let second = requests[1].to_ascii_lowercase();
        assert!(!second.contains("authorization") && !second.contains("cookie"));
        assert!(!second.contains("origin:"));
        assert!(!requests[0].lines().next().unwrap().contains("SENTINEL"));
    }

    #[test]
    fn a_post_is_json_without_origin_or_cookie() {
        let (base, seen) = serve(vec![answer("200 OK", "{}")]);
        let token = AccessToken::parse("tok-0123456789").unwrap();
        let reply = plain()
            .post_json(&format!("{base}/api/ticket"), "{}", Some(&token), T)
            .unwrap();
        assert_eq!(reply.status, 200);
        let request = seen.lock().unwrap()[0].to_ascii_lowercase();
        assert!(request.starts_with("post /api/ticket http/1.1"));
        assert!(request.contains("content-type: application/json"));
        assert!(!request.contains("origin:") && !request.contains("cookie"));
        assert!(request.ends_with("{}"));
    }

    #[test]
    fn a_redirect_is_never_followed_and_never_carries_the_bearer_on() {
        let (target, seen_target) = serve(vec![answer("200 OK", "elsewhere")]);
        let (base, _) = serve(vec![format!(
            "HTTP/1.1 303 See Other\r\nLocation: {target}/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )]);
        let token = AccessToken::parse("tok-0123456789").unwrap();
        assert_eq!(
            plain().get(&format!("{base}/a"), Some(&token), T),
            Err(HttpError::Redirect)
        );
        assert!(seen_target.lock().unwrap().is_empty());
    }

    #[test]
    fn an_answer_over_the_limit_and_a_closed_port_are_errors_and_plain_http_is_refused() {
        let (base, _) = serve(vec![answer("200 OK", &"x".repeat(REPLY_MAX + 1))]);
        assert_eq!(
            plain().get(&format!("{base}/a"), None, T),
            Err(HttpError::TooLarge)
        );
        assert_eq!(
            plain().get("http://127.0.0.1:1/", None, T),
            Err(HttpError::Connection)
        );
        let (base, seen) = serve(vec![answer("200 OK", "{}")]);
        assert_eq!(
            UreqCloud::default().get(&format!("{base}/a"), None, T),
            Err(HttpError::Connection)
        );
        assert!(
            seen.lock().unwrap().is_empty(),
            "nothing was sent in the clear"
        );
    }
}
