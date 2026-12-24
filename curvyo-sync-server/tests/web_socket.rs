//! The web app on the server's port (ADR 1zr0 decisions 2 and 3, ADR 49wc decision 4, criteria
//! 2 to 4): files, the notice, the well-known document, the security headers, and the relay on
//! `/` unchanged by them; the port answers HTTP and never TLS.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::path::Path;

use curvyo_sync_server::{Config, Log, Server, healthcheck};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self'; connect-src 'self' blob: https://models.curvyo.org; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A web directory of `version` with an index and a hashed script, next to a secret outside it.
fn web_dir(top: &Path, version: &str) -> std::path::PathBuf {
    let web = top.join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("version.txt"), format!("{version}\n")).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html><title>app</title>").unwrap();
    std::fs::write(web.join("assets/index-BVbJ_G1j.js"), vec![b'x'; 200_000]).unwrap();
    std::fs::write(top.join("secret.txt"), "secret").unwrap();
    web
}

async fn start(data: &Path, settings: &[(&str, &str)]) -> Server {
    let settings: Vec<(String, String)> = settings
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let config = Config::from_args_and_env(
        [
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            data.to_str().unwrap().to_owned(),
        ],
        move |key| {
            settings
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        },
    )
    .unwrap();
    Server::start(&config, Log::new(std::io::sink()))
        .await
        .unwrap()
}

/// A response: status, headers with lower-case names, body.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// `GET target` sent as written (no client normalises the path).
async fn get(addr: SocketAddr, target: &str) -> Answer {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {target} HTTP/1.1\r\nHost: cloud\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8(raw[..split].to_vec()).unwrap();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    Answer {
        status,
        headers,
        body: raw[split + 4..].to_vec(),
    }
}

/// Every answer carries the security headers and never a cookie; HSTS only when `hsts`.
fn assert_security_headers(answer: &Answer, hsts: bool) {
    assert_eq!(answer.header("content-security-policy"), Some(CSP));
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(answer.header("referrer-policy"), Some("no-referrer"));
    assert_eq!(
        answer.header("strict-transport-security"),
        hsts.then_some("max-age=31536000")
    );
    assert!(answer.header("set-cookie").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_web_app_is_served_with_its_headers() {
    let top = tempfile::tempdir().unwrap();
    let web = web_dir(top.path(), VERSION);
    let data = tempfile::tempdir().unwrap();
    let server = start(data.path(), &[("CURVYO_SYNC_WEB", web.to_str().unwrap())]).await;
    let addr = server.local_addr();

    let index = get(addr, "/").await;
    assert_eq!(index.status, 200);
    assert_eq!(index.text(), "<!doctype html><title>app</title>");
    assert_eq!(
        index.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(index.header("cache-control"), Some("no-cache"));
    assert_security_headers(&index, false);

    let script = get(addr, "/assets/index-BVbJ_G1j.js?v=1").await;
    assert_eq!(script.status, 200);
    assert_eq!(script.body.len(), 200_000);
    assert_eq!(script.header("content-length"), Some("200000"));
    assert_eq!(
        script.header("cache-control"),
        Some("public, max-age=31536000, immutable")
    );
    assert_security_headers(&script, false);

    for target in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/assets/..%2f..%2fsecret.txt",
        "/assets/",
        "/missing.js",
    ] {
        let answer = get(addr, target).await;
        assert_eq!(answer.status, 404, "{target}");
        assert!(!answer.text().contains("secret"), "{target}");
        assert_security_headers(&answer, false);
    }
    assert_security_headers(&get(addr, "/healthz").await, false);
    server.shutdown().await.unwrap();
}

/// HSTS is sent behind an `https` public URL only, never with `includeSubDomains` or `preload`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hsts_only_behind_an_https_public_url() {
    let top = tempfile::tempdir().unwrap();
    let web = web_dir(top.path(), VERSION);
    for (public_url, hsts) in [
        ("https://cloud.example.com", true),
        ("http://localhost:8787", false),
    ] {
        let data = tempfile::tempdir().unwrap();
        let server = start(
            data.path(),
            &[
                ("CURVYO_SYNC_WEB", web.to_str().unwrap()),
                ("CURVYO_SYNC_PUBLIC_URL", public_url),
                ("CURVYO_SYNC_DISCOVERY", "false"),
                ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1/32"),
            ],
        )
        .await;
        for target in ["/", "/healthz", "/.well-known/curvyo-cloud", "/missing.js"] {
            assert_security_headers(&get(server.local_addr(), target).await, hsts);
        }
        server.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_well_known_document_names_the_cloud() {
    let data = tempfile::tempdir().unwrap();
    let server = start(
        data.path(),
        &[
            ("CURVYO_SYNC_NAME", "Workshop"),
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
            ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1/32"),
        ],
    )
    .await;
    let answer = get(server.local_addr(), "/.well-known/curvyo-cloud").await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("application/json"));
    assert_eq!(
        answer.text(),
        "{\"name\":\"Workshop\",\"protocols\":[1,6],\"login\":\"off\",\
         \"public_url\":\"https://cloud.lan\"}"
    );
    server.shutdown().await.unwrap();
}

/// A missing web app or one of another version: every page is the one notice, and the relay on
/// `/` keeps working.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_or_foreign_web_app_answers_the_notice_and_the_relay_works() {
    let top = tempfile::tempdir().unwrap();
    let foreign = web_dir(top.path(), "0.0.1");
    let missing = top.path().join("nothing");
    for web in [foreign, missing] {
        let data = tempfile::tempdir().unwrap();
        let server = start(data.path(), &[("CURVYO_SYNC_WEB", web.to_str().unwrap())]).await;
        let addr = server.local_addr();
        for target in ["/", "/assets/index-BVbJ_G1j.js"] {
            let answer = get(addr, target).await;
            assert_eq!(answer.status, 503, "{target}");
            let text = answer.text();
            assert!(text.contains(&format!(
                "No web app of version {VERSION} is installed on this server. Devices keep \
                 syncing. The operator installs it as the guide describes."
            )));
            assert!(!text.contains("<script"), "{text}");
            assert!(!text.contains(web.to_str().unwrap()), "{text}");
            assert_security_headers(&answer, false);
        }
        let (socket, response) = tokio_tungstenite::connect_async(format!("ws://{addr}/"))
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 101);
        drop(socket);
        server.shutdown().await.unwrap();
    }
}

/// A WebSocket upgrade on `/` reaches the relay with a web app installed, and a broken upgrade
/// is refused rather than answered with the page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_keeps_its_path_next_to_the_web_app() {
    let top = tempfile::tempdir().unwrap();
    let web = web_dir(top.path(), VERSION);
    let data = tempfile::tempdir().unwrap();
    let server = start(data.path(), &[("CURVYO_SYNC_WEB", web.to_str().unwrap())]).await;
    let addr = server.local_addr();
    let (socket, response) = tokio_tungstenite::connect_async(format!("ws://{addr}/"))
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 101);
    assert_eq!(
        response
            .headers()
            .get("content-security-policy")
            .and_then(|v| v.to_str().ok()),
        Some(CSP)
    );
    drop(socket);
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(
            b"GET / HTTP/1.1\r\nHost: cloud\r\nUpgrade: websocket\r\nConnection: upgrade\r\n\r\n",
        )
        .await
        .unwrap();
    let mut head = [0; 12];
    stream.read_exact(&mut head).await.unwrap();
    assert_ne!(&head, b"HTTP/1.1 200");
    server.shutdown().await.unwrap();
}

/// Criterion 4: a TLS handshake to the port gets no TLS answer (the server has no TLS).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tls_handshake_gets_no_tls_answer() {
    let data = tempfile::tempdir().unwrap();
    let server = start(data.path(), &[]).await;
    let mut stream = TcpStream::connect(server.local_addr()).await.unwrap();
    // A TLS 1.2 ClientHello record header and the start of its handshake.
    let hello: &[u8] = &[
        0x16, 0x03, 0x01, 0x00, 0x2f, 0x01, 0x00, 0x00, 0x2b, 0x03, 0x03, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00, 0x00, 0x02,
        0x00, 0x2f, 0x01, 0x00,
    ];
    stream.write_all(hello).await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut answer),
    )
    .await;
    assert_ne!(answer.first(), Some(&0x16), "a TLS record came back");
    assert!(
        answer.is_empty() || answer.starts_with(b"HTTP/1.1 "),
        "{:?}",
        String::from_utf8_lossy(&answer)
    );
    server.shutdown().await.unwrap();
}

/// The `healthcheck` subcommand's question: ready answers 200, nothing listening is not ready, a
/// wildcard listen address is asked on loopback.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_healthcheck_asks_the_servers_own_healthz() {
    let data = tempfile::tempdir().unwrap();
    let server = start(data.path(), &[]).await;
    let addr = server.local_addr();
    assert!(healthcheck(addr).await);
    let wildcard = SocketAddr::new("0.0.0.0".parse().unwrap(), addr.port());
    assert!(healthcheck(wildcard).await);
    server.shutdown().await.unwrap();
    assert!(!healthcheck(addr).await);
}
