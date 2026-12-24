//! The cloud under test for the sign-in cases: a server over a temporary data directory with its
//! config file, raw HTTP exactly as a browser sends it, and the three steps of a browser's
//! sign-in (start, the provider, the callback).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_sync_server::{Config, Log, Server, save_settings};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::Captured;
use super::oidc_provider::{CLIENT_ID, CLIENT_SECRET, Provider};

/// The public URL of every test cloud: `https`, so login can be on, though the test server itself
/// listens plain on loopback.
pub const PUBLIC: &str = "https://cloud.test";

/// One HTTP answer.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.all(name).into_iter().next()
    }

    pub fn all(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("{e}: {}", self.body))
    }

    /// What follows `#` in `Location`.
    pub fn fragment(&self) -> String {
        let location = self
            .header("location")
            .unwrap_or_else(|| panic!("no Location: {}", self.status));
        location
            .split_once('#')
            .map(|(_, f)| f.to_owned())
            .unwrap_or_default()
    }
}

/// One request, `Connection: close`, read to the end.
pub async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (name, value) in headers {
        let _ = write!(request, "{name}: {value}\r\n");
    }
    let _ = write!(request, "Content-Length: {}\r\n\r\n{body}", body.len());
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let mut lines = head.lines();
    let status = lines
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    Reply {
        status,
        headers,
        body: body.to_owned(),
    }
}

/// One `[[oidc]]` entry of the test config.
pub struct Entry<'a> {
    pub id: &'a str,
    pub provider: &'a Provider,
    /// More keys of the table (`email_domain = "..."`).
    pub extra: &'a str,
}

impl<'a> Entry<'a> {
    pub fn new(id: &'a str, provider: &'a Provider) -> Self {
        Self {
            id,
            provider,
            extra: "",
        }
    }
}

/// A running cloud and its directory.
pub struct Cloud {
    pub dir: tempfile::TempDir,
    pub log: Captured,
    pub server: Option<Server>,
    pub addr: SocketAddr,
    config: PathBuf,
    discovers: bool,
}

impl Cloud {
    /// Starts a cloud with login `optional`; `config` is added to the config file after the
    /// providers, `public_url` is [`PUBLIC`] unless `config` sets one.
    pub async fn start(entries: &[Entry<'_>], config: &str) -> Self {
        let settings = InstanceSettings::default()
            .set(
                SettingKey::Login,
                SettingValue::Login(Login::Optional),
                UnixTime(0),
            )
            .unwrap();
        Self::start_with(entries, config, settings).await
    }

    /// As [`Cloud::start`], with these stored settings.
    pub async fn start_with(
        entries: &[Entry<'_>],
        config: &str,
        settings: InstanceSettings,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("secret"), format!("{CLIENT_SECRET}\n")).unwrap();
        // Top-level keys come before the first table.
        let (top, tables) = config
            .split_once("[[")
            .map_or((config, String::new()), |(top, rest)| {
                (top, format!("[[{rest}"))
            });
        let top_is_plain = top.contains("http://");
        let mut text = String::from(top);
        if !top.contains("public_url") {
            let _ = writeln!(text, "public_url = \"{PUBLIC}\"");
        }
        for e in entries {
            let _ = writeln!(
                text,
                "[[oidc]]\nid = \"{id}\"\nname = \"Test {id}\"\nissuer = \"{issuer}\"\nclient_id = \"{CLIENT_ID}\"\nclient_secret_file = \"{secret}\"\n{extra}",
                id = e.id,
                issuer = e.provider.issuer(),
                secret = dir.path().join("secret").display(),
                extra = e.extra
            );
        }
        text.push_str(&tables);
        let path = dir.path().join("cloud.toml");
        std::fs::write(&path, text).unwrap();
        save_settings(&dir.path().join("data"), &settings).unwrap();
        let mut cloud = Self {
            dir,
            log: Captured::default(),
            server: None,
            addr: "127.0.0.1:1".parse().unwrap(),
            config: path,
            discovers: settings.login == Login::Optional && !top_is_plain,
        };
        cloud.boot().await;
        cloud
    }

    /// Starts (or starts again) the server over the same directory.
    pub async fn boot(&mut self) {
        let config = Config::from_args_and_env(
            [
                "--config".to_owned(),
                self.config.display().to_string(),
                "--listen".to_owned(),
                "127.0.0.1:0".to_owned(),
                "--data".to_owned(),
                self.data().display().to_string(),
            ],
            |_| None,
        )
        .unwrap();
        let server = Server::start(&config, Log::new(self.log.clone()))
            .await
            .unwrap();
        self.addr = server.local_addr();
        self.server = Some(server);
        self.wait_for_discovery().await;
    }

    /// Waits until the start has said for every provider whether it could read it.
    async fn wait_for_discovery(&self) {
        let text = std::fs::read_to_string(&self.config).unwrap();
        // Below `info` the provider lines are not written (criterion 99).
        let quiet = ["error", "warn"]
            .iter()
            .any(|level| text.contains(&format!("log_level = \"{level}\"")));
        if !self.discovers || quiet {
            return;
        }
        let ids: Vec<String> = text
            .lines()
            .filter_map(|l| l.strip_prefix("id = \""))
            .map(|l| l.trim_end_matches('"').to_owned())
            .collect();
        for _ in 0..200 {
            let log = self.log_text();
            if ids
                .iter()
                .all(|id| log.contains(&format!("OpenID provider {id}: ")))
            {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        // Login off: nothing is read, nothing to wait for.
    }

    pub async fn stop(&mut self) {
        if let Some(server) = self.server.take() {
            server.shutdown().await.unwrap();
        }
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    pub fn audit(&self) -> String {
        std::fs::read_to_string(self.data().join("accounts/audit.log")).unwrap_or_default()
    }

    pub fn accounts_file(&self) -> String {
        std::fs::read_to_string(self.data().join("accounts/accounts.json")).unwrap_or_default()
    }

    pub fn log_text(&self) -> String {
        String::from_utf8_lossy(&self.log.bytes()).into_owned()
    }

    /// Every byte of the data directory and of the log, as text, for the search of the leak test.
    pub fn everything(&self) -> String {
        let mut all = self.log_text();
        let mut pending = vec![self.data()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else if let Ok(bytes) = std::fs::read(&path) {
                    all.push_str(&String::from_utf8_lossy(&bytes));
                }
            }
        }
        all
    }

    pub fn browser(&self) -> Browser {
        Browser {
            addr: self.addr,
            jar: BTreeMap::new(),
        }
    }
}

/// A browser's three steps of a sign-in, with its cookie jar.
pub struct Browser {
    pub addr: SocketAddr,
    pub jar: BTreeMap<String, String>,
}

pub const JSON: &str = "application/json";

impl Browser {
    fn cookie_header(&self) -> String {
        self.jar
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn remember(&mut self, reply: &Reply) {
        for cookie in reply.all("set-cookie") {
            let (pair, attributes) = cookie.split_once(';').unwrap_or((cookie, ""));
            let (name, value) = pair.split_once('=').unwrap();
            if value.is_empty() || attributes.contains("Max-Age=0") {
                self.jar.remove(name);
            } else {
                self.jar.insert(name.to_owned(), value.to_owned());
            }
        }
    }

    /// A request with the jar's cookies; the jar learns the answer's cookies.
    pub async fn send(
        &mut self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Reply {
        let cookie = self.cookie_header();
        let mut all: Vec<(&str, &str)> = headers.to_vec();
        if !cookie.is_empty() {
            all.push(("Cookie", &cookie));
        }
        let reply = http(self.addr, method, path, &all, body).await;
        self.remember(&reply);
        reply
    }

    /// A state-changing request as the page sends it: JSON and the right `Origin`.
    pub async fn post(&mut self, path: &str, body: &str) -> Reply {
        self.send(
            "POST",
            path,
            &[("Content-Type", JSON), ("Origin", PUBLIC)],
            body,
        )
        .await
    }

    /// Step 1: `POST /api/oidc/start`.
    pub async fn start(&mut self, provider: &str) -> Reply {
        self.post(
            "/api/oidc/start",
            &format!("{{\"provider\":\"{provider}\"}}"),
        )
        .await
    }

    /// Step 2: the provider's page approves; the path and query of the callback it redirects to.
    pub async fn authorize(start: &Reply) -> String {
        let location = start.json()["location"].as_str().unwrap().to_owned();
        let rest = location
            .strip_prefix("http://")
            .expect("a loopback http provider");
        let (host, path) = rest.split_once('/').unwrap();
        let reply = http(host.parse().unwrap(), "GET", &format!("/{path}"), &[], "").await;
        assert_eq!(reply.status, 302, "{}", reply.body);
        let target = reply.header("location").unwrap();
        target
            .strip_prefix(PUBLIC)
            .expect("the redirect URI is the public URL's")
            .to_owned()
    }

    /// Step 3: the callback, with the jar's cookies.
    pub async fn callback(&mut self, target: &str) -> Reply {
        self.send("GET", target, &[], "").await
    }

    /// The three steps; the callback's answer.
    pub async fn signin(&mut self, provider: &str) -> Reply {
        let start = self.start(provider).await;
        assert_eq!(start.status, 200, "{}", start.body);
        let target = Self::authorize(&start).await;
        self.callback(&target).await
    }

    pub async fn me(&mut self) -> Value {
        let reply = self.send("GET", "/api/me", &[], "").await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.json()
    }
}
