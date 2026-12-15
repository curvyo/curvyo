//! A desktop app's side of the sign-in for the tests: the start's address, the system browser's
//! steps (start, provider, callback), the redeem and a bearer request, as raw HTTP.

use std::collections::HashMap;

use curvyo_account_core::app_signin::s256;
use curvyo_account_core::{Secret, UnixTime};
use serde_json::Value;

use super::oidc_cloud::{Browser, Cloud, JSON, Reply, http};

/// What the app made for one sign-in: its port, `state` and verifier (the challenge follows).
pub struct App {
    pub port: u16,
    pub state: Secret,
    pub verifier: Secret,
}

impl App {
    pub fn new(seed: u8) -> Self {
        Self {
            port: 41_000 + u16::from(seed),
            state: Secret([seed; 32]),
            verifier: Secret([seed.wrapping_add(100); 32]),
        }
    }

    pub fn challenge(&self) -> Secret {
        Secret(s256(&self.verifier.to_text()))
    }

    /// The path and query of the start the app opens in the system browser.
    pub fn start_path(&self, provider: &str) -> String {
        format!(
            "/api/oidc/start?provider={provider}&app={}&state={}&challenge={}",
            self.port,
            self.state.to_text(),
            self.challenge().to_text()
        )
    }

    /// The start, the provider's page and the callback, as the system browser walks them; the
    /// callback's answer (a `303` to the loopback address).
    pub async fn through(&self, browser: &mut Browser, provider: &str) -> Reply {
        let start = browser
            .send("GET", &self.start_path(provider), &[], "")
            .await;
        assert_eq!(start.status, 303, "{}", start.body);
        let location = start.header("location").unwrap().to_owned();
        let target = authorize(&location).await;
        browser.callback(&target).await
    }

    /// The loopback address's query as a map, and the address's head.
    pub fn loopback(&self, reply: &Reply) -> HashMap<String, String> {
        let location = reply.header("location").unwrap();
        let head = format!("http://127.0.0.1:{}/curvyo-signin?", self.port);
        let query = location
            .strip_prefix(&head)
            .unwrap_or_else(|| panic!("{location}"));
        query
            .split('&')
            .map(|p| p.split_once('=').unwrap())
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    }

    /// The code of a successful sign-in's loopback address.
    pub fn code(&self, reply: &Reply) -> String {
        let query = self.loopback(reply);
        assert_eq!(query["outcome"], "ok", "{query:?}");
        assert_eq!(query["state"], self.state.to_text());
        query["code"].clone()
    }

    /// The whole sign-in: the token of the app's session.
    pub async fn sign_in(&self, cloud: &Cloud, provider: &str) -> String {
        let mut browser = cloud.browser();
        let back = self.through(&mut browser, provider).await;
        let code = self.code(&back);
        let reply = redeem(cloud, &code, &self.verifier.to_text()).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.json()["token"].as_str().unwrap().to_owned()
    }
}

/// The provider's page approves; the path and query of the callback it redirects to.
pub async fn authorize(location: &str) -> String {
    let rest = location
        .strip_prefix("http://")
        .expect("a loopback http provider");
    let (host, path) = rest.split_once('/').unwrap();
    let reply = http(host.parse().unwrap(), "GET", &format!("/{path}"), &[], "").await;
    assert_eq!(reply.status, 302, "{}", reply.body);
    reply
        .header("location")
        .unwrap()
        .strip_prefix(super::oidc_cloud::PUBLIC)
        .expect("the redirect URI is the public URL's")
        .to_owned()
}

/// `POST /api/oidc/redeem` as the desktop sends it: JSON, no `Origin`, no cookie.
pub async fn redeem(cloud: &Cloud, code: &str, verifier: &str) -> Reply {
    redeem_body(
        cloud,
        &format!("{{\"code\":\"{code}\",\"verifier\":\"{verifier}\"}}"),
    )
    .await
}

pub async fn redeem_body(cloud: &Cloud, body: &str) -> Reply {
    http(
        cloud.addr,
        "POST",
        "/api/oidc/redeem",
        &[("Content-Type", JSON)],
        body,
    )
    .await
}

/// A request with `Authorization: Bearer`; a POST carries JSON and no `Origin`, as the app sends.
pub async fn bearer(cloud: &Cloud, method: &str, path: &str, token: &str, body: &str) -> Reply {
    let authorization = format!("Bearer {token}");
    let mut headers = vec![("Authorization", authorization.as_str())];
    if method == "POST" {
        headers.push(("Content-Type", JSON));
    }
    http(cloud.addr, method, path, &headers, body).await
}

pub fn now() -> UnixTime {
    UnixTime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
}

pub fn field<'a>(value: &'a Value, key: &str) -> &'a Value {
    &value[key]
}
