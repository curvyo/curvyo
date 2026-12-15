//! Acceptance tests of the yccg epic's sub-slice b3 (sign in from the desktop app), written from
//! `specs/yccg-cloud/specification.md` criterion 40 (points a to f) and the regressions 21, 26,
//! 29, 30, 39 and 42 as they touch app sessions, and from `wire-as-built` (the server's routes),
//! before the implementation was read (`docs/playbooks/tester.md`).
//!
//! The real loopback listener: each sign-in binds a `127.0.0.1` port of its own, the cloud's
//! answer names it, and the test accepts the system browser's request on it. The server is the
//! in-process cloud of `support::oidc_cloud` with the test provider; the restart and the
//! login-off routes use the same harness.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use curvyo_account_core::InstanceSettings;
use curvyo_document_core::Document;
use curvyo_sync_core::{LinkKind, LinkOutcome, RefusalReason, RoomId, SessionEvent};
use ring::digest;
use serde_json::{Value, json};
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, Reply, http};
use support::oidc_provider::{Provider, Who};
use support::{Device, run_until};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const KEY: &str = "test";
const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn hex16(text: &str) -> [u8; 16] {
    let mut out = [0_u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap();
    }
    out
}

fn ws_url(cloud: &Cloud) -> String {
    format!("ws://{}/", cloud.addr)
}

fn room(n: u8) -> RoomId {
    RoomId([n; 16])
}

/// The operator's command on the cloud's data directory; panics unless it exits 0.
fn admin_ok(cloud: &Cloud, args: &[&str]) -> String {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .arg("admin")
        .args(args)
        .arg("--data")
        .arg(cloud.data())
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "admin {args:?}: {text}");
    text
}

fn create_accounts_on(cloud: &Cloud) {
    admin_ok(cloud, &["settings", "set", "create_on_first_login", "on"]);
}

/// Login required with the grace already over.
fn require_login_now(cloud: &Cloud) {
    admin_ok(cloud, &["settings", "set", "grace_days", "0"]);
    admin_ok(cloud, &["settings", "set", "login", "required"]);
}

fn sha256_b64(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, text.as_bytes()))
}

/// One desktop sign-in: its loopback listener, `state` and verifier (the challenge follows).
struct Attempt {
    listener: TcpListener,
    port: u16,
    state: String,
    verifier: String,
    challenge: String,
}

impl Attempt {
    async fn new(seed: u8) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let verifier = URL_SAFE_NO_PAD.encode([seed.wrapping_add(100); 32]);
        Self {
            port,
            state: URL_SAFE_NO_PAD.encode([seed; 32]),
            challenge: sha256_b64(&verifier),
            verifier,
            listener,
        }
    }

    fn start_path(&self, provider: &str) -> String {
        format!(
            "/api/oidc/start?provider={provider}&app={}&state={}&challenge={}",
            self.port, self.state, self.challenge
        )
    }
}

/// What the system browser was sent back to, and what the listener received.
struct Back {
    query: HashMap<String, String>,
    location: String,
    request: String,
}

/// The provider's authorization page approves at once; the cloud's callback target on `PUBLIC`.
async fn provider_redirect(url: &str) -> String {
    let rest = url.strip_prefix("http://").expect("a loopback provider");
    let (host, path) = rest.split_once('/').unwrap();
    let reply = http(host.parse().unwrap(), "GET", &format!("/{path}"), &[], "").await;
    assert_eq!(reply.status, 302, "{}", reply.body);
    reply
        .header("location")
        .unwrap()
        .strip_prefix(PUBLIC)
        .expect("the redirect URI is the public URL's")
        .to_owned()
}

/// Accepts the system browser's request on the attempt's listener and answers it; returns the
/// request text. The address must be `127.0.0.1` on the attempt's own port.
async fn deliver(listener: &TcpListener, location: &str) -> String {
    let rest = location
        .strip_prefix("http://127.0.0.1:")
        .unwrap_or_else(|| panic!("not a loopback address: {location}"));
    let (port, path) = rest.split_once('/').unwrap();
    let port: u16 = port.parse().unwrap();
    assert_eq!(port, listener.local_addr().unwrap().port());
    let client = async {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let request =
            format!("GET /{path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        s.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).await.unwrap();
        String::from_utf8_lossy(&raw).into_owned()
    };
    let server = async {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut got = Vec::new();
        let mut buf = [0_u8; 1024];
        while !got.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = sock.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
        }
        sock.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
        )
        .await
        .unwrap();
        let _ = sock.shutdown().await;
        String::from_utf8_lossy(&got).into_owned()
    };
    let (answer, request) = tokio::join!(client, server);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    request
}

/// Start, provider, callback, and the loopback delivery, with the given browser's jar.
async fn run_flow(browser: &mut Browser, att: &Attempt, provider: &str) -> Back {
    let start = browser
        .send("GET", &att.start_path(provider), &[], "")
        .await;
    assert_eq!(start.status, 303, "{}", start.body);
    let target = provider_redirect(start.header("location").unwrap()).await;
    let back = browser.callback(&target).await;
    assert_eq!(back.status, 303, "{}", back.body);
    let location = back.header("location").unwrap().to_owned();
    let (_, query) = location.split_once('?').unwrap_or(("", ""));
    let query = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let request = deliver(&att.listener, &location).await;
    Back {
        query,
        location,
        request,
    }
}

async fn redeem(cloud: &Cloud, code: &str, verifier: &str) -> Reply {
    let body = json!({"code": code, "verifier": verifier}).to_string();
    http(
        cloud.addr,
        "POST",
        "/api/oidc/redeem",
        &[("Content-Type", JSON)],
        &body,
    )
    .await
}

/// A whole desktop sign-in: the token the redeem gives.
async fn app_token(cloud: &Cloud, att: &Attempt) -> String {
    let mut browser = cloud.browser();
    let back = run_flow(&mut browser, att, KEY).await;
    assert_eq!(
        back.query.get("outcome").map(String::as_str),
        Some("ok"),
        "{}",
        back.location
    );
    let code = back.query.get("code").unwrap().clone();
    let got = redeem(cloud, &code, &att.verifier).await;
    assert_eq!(got.status, 200, "{}", got.body);
    got.json()["token"].as_str().unwrap().to_owned()
}

/// A request with the bearer; POSTs carry JSON and no `Origin`, as a desktop sends them.
async fn bearer(cloud: &Cloud, method: &str, path: &str, token: &str, body: &str) -> Reply {
    let auth = format!("Bearer {token}");
    let mut headers = vec![("Authorization", auth.as_str())];
    if method == "POST" {
        headers.push(("Content-Type", JSON));
    }
    http(cloud.addr, method, path, &headers, body).await
}

async fn bearer_ticket(cloud: &Cloud, token: &str) -> ([u8; 16], [u8; 32]) {
    let reply = bearer(cloud, "POST", "/api/ticket", token, "{}").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let json = reply.json();
    let bytes = URL_SAFE_NO_PAD
        .decode(json["ticket"].as_str().unwrap())
        .unwrap();
    assert_eq!(bytes.len(), 32);
    let mut ticket = [0_u8; 32];
    ticket.copy_from_slice(&bytes);
    (hex16(json["account"].as_str().unwrap()), ticket)
}

async fn sessions_of_browser(b: &mut Browser) -> Vec<Value> {
    let reply = b.send("GET", "/api/sessions", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["sessions"].as_array().unwrap().clone()
}

async fn sessions_of_bearer(cloud: &Cloud, token: &str) -> Vec<Value> {
    let reply = bearer(cloud, "GET", "/api/sessions", token, "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["sessions"].as_array().unwrap().clone()
}

fn row_id(rows: &[Value], kind: &str, current: bool) -> String {
    rows.iter()
        .find(|r| r["kind"] == kind && r["current"] == current)
        .unwrap_or_else(|| panic!("no {kind} row with current={current}: {rows:?}"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Signed out as the server answers it on a bearer: 401 with the `signed-out` word.
fn is_signed_out(reply: &Reply) -> bool {
    reply.status == 401 && reply.body.contains("signed-out")
}

async fn me_signed_in(cloud: &Cloud, token: &str) -> bool {
    let reply = bearer(cloud, "GET", "/api/me", token, "").await;
    reply.status == 200 && reply.json()["signed_in"] == true
}

/// A device of `n` sharing a new room with the ticket (a genesis that links the room).
fn ticketed_share(
    n: u8,
    url: &str,
    room_id: RoomId,
    doc_seed: u64,
    acct: [u8; 16],
    tkt: [u8; 32],
    link: Option<LinkKind>,
) -> Device {
    let mut d = Device::share(n, url, room_id, Document::new(doc_seed));
    d.session.present_ticket(acct, tkt, link);
    d
}

fn refused(d: &Device, reason: RefusalReason) -> bool {
    d.events
        .iter()
        .any(|e| matches!(e, SessionEvent::Refused(r) if *r == reason))
}

fn any_refusal(d: &Device) -> bool {
    d.events
        .iter()
        .any(|e| matches!(e, SessionEvent::Refused(_)))
}

fn link_outcomes(d: &Device) -> Vec<LinkOutcome> {
    d.events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::LinkDone(o) => Some(*o),
            _ => None,
        })
        .collect()
}

/// A device linked to the account of `acct` through its ticket; the link answer is `Done`.
async fn linked_device(n: u8, cloud: &Cloud, acct: [u8; 16], tkt: [u8; 32]) -> Device {
    let url = ws_url(cloud);
    let mut device = ticketed_share(
        n,
        &url,
        room(n),
        100 + u64::from(n),
        acct,
        tkt,
        Some(LinkKind::Group),
    );
    let ok = run_until(&mut [&mut device], Duration::from_secs(10), |d| {
        !link_outcomes(d[0]).is_empty()
    })
    .await;
    assert!(ok.is_some(), "no link answer");
    assert_eq!(link_outcomes(&device), vec![LinkOutcome::Done]);
    device
}

// ---------------------------------------------------------------------------------------------
// Criterion 40 a: the start, the real loopback listener, and the whole flow.
// ---------------------------------------------------------------------------------------------

/// The start takes exactly its four keys, each once, a loopback port from 1024 up, and no
/// `Authorization` header; every other query is the 400 `invalid`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40a_the_start_takes_exactly_its_four_keys_and_a_registered_port() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    let att = Attempt::new(0x40).await;
    let good = att.start_path(KEY);
    let mut b = cloud.browser();
    for bad in [
        format!("{good}&extra=1"),
        good.replace(&format!("app={}", att.port), "app=80"),
        good.replace(&att.state, &att.state[..42]),
        format!("{good}&state={}", att.state),
        good.replace("provider=test", "provider=nobody"),
    ] {
        let reply = b.send("GET", &bad, &[], "").await;
        assert_eq!(reply.status, 400, "{bad}: {}", reply.body);
        assert!(reply.body.contains("invalid"), "{}", reply.body);
    }
    let with_header = b
        .send("GET", &good, &[("Authorization", "Bearer abc")], "")
        .await;
    assert_eq!(
        with_header.status, 404,
        "a start with a bearer is not the start: {}",
        with_header.body
    );
    let ok = b.send("GET", &good, &[], "").await;
    assert_eq!(ok.status, 303, "{}", ok.body);
}

/// The whole desktop flow over a real loopback listener: the listener gets the one-time code,
/// the code redeems once to a token, and the bearer routes answer for that session.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40ab_the_whole_flow_over_a_real_loopback_listener_then_the_bearer_routes() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x41).await;
    let mut browser = cloud.browser();
    let back = run_flow(&mut browser, &att, KEY).await;
    assert!(
        back.location
            .starts_with(&format!("http://127.0.0.1:{}/curvyo-signin?", att.port))
    );
    assert!(
        back.request.starts_with("GET /curvyo-signin?"),
        "{}",
        back.request
    );
    assert_eq!(back.query.get("outcome").map(String::as_str), Some("ok"));
    assert_eq!(back.query.get("state"), Some(&att.state));
    assert_eq!(back.query.get("provider").map(String::as_str), Some(KEY));
    let code = back.query.get("code").unwrap().clone();
    assert_eq!(code.len(), 43, "a one-time code is 43 base64url characters");
    let got = redeem(&cloud, &code, &att.verifier).await;
    assert_eq!(got.status, 200, "{}", got.body);
    let token = got.json()["token"].as_str().unwrap().to_owned();
    assert_eq!(token.len(), 43);
    assert!(
        !got.body.contains(&code),
        "the redeem answer repeats the code"
    );

    let me = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(me.status, 200, "{}", me.body);
    assert_eq!(me.json()["signed_in"], true);
    assert_eq!(me.json()["admin"], "none", "an app session is never admin");
    let account = bearer(&cloud, "GET", "/api/account", &token, "").await;
    assert_eq!(account.status, 200, "{}", account.body);
    let sessions = bearer(&cloud, "GET", "/api/sessions", &token, "").await;
    assert_eq!(sessions.status, 200, "{}", sessions.body);
    let ticket = bearer(&cloud, "POST", "/api/ticket", &token, "{}").await;
    assert_eq!(ticket.status, 200, "{}", ticket.body);
    // Sign out ends the desktop's session on the server.
    let out = bearer(&cloud, "POST", "/api/signout", &token, "{}").await;
    assert_eq!(out.status, 200, "{}", out.body);
    let after = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert!(
        is_signed_out(&after),
        "a signed-out token still works: {}",
        after.body
    );
}

/// Points b: a second redeem, a wrong verifier, and another sign-in's code give no session.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40b_a_second_redeem_a_wrong_verifier_and_another_signins_code_give_no_session() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);

    // A wrong verifier: refused, and no token in the answer.
    let a = Attempt::new(0x42).await;
    let b_att = Attempt::new(0x43).await;
    let mut browser = cloud.browser();
    let back = run_flow(&mut browser, &a, KEY).await;
    let code_a = back.query.get("code").unwrap().clone();
    let wrong = redeem(&cloud, &code_a, &b_att.verifier).await;
    assert_eq!(wrong.status, 400, "{}", wrong.body);
    assert!(!wrong.body.contains("token"), "{}", wrong.body);

    // Another sign-in's code, with this sign-in's verifier: refused.
    let mut browser_b = cloud.browser();
    let back_b = run_flow(&mut browser_b, &b_att, KEY).await;
    let code_b = back_b.query.get("code").unwrap().clone();
    let other = redeem(&cloud, &code_b, &a.verifier).await;
    assert_eq!(other.status, 400, "{}", other.body);
    assert!(!other.body.contains("token"), "{}", other.body);

    // The right verifier gives the session once; the second redeem is refused. (code_b was used
    // up by the attempt above, so this uses a fresh sign-in.)
    let c_att = Attempt::new(0x52).await;
    let mut browser_c = cloud.browser();
    let back_c = run_flow(&mut browser_c, &c_att, KEY).await;
    let code_c = back_c.query.get("code").unwrap().clone();
    let first = redeem(&cloud, &code_c, &c_att.verifier).await;
    assert_eq!(first.status, 200, "{}", first.body);
    let token = first.json()["token"].as_str().unwrap().to_owned();
    assert!(me_signed_in(&cloud, &token).await);
    let second = redeem(&cloud, &code_c, &c_att.verifier).await;
    assert_eq!(
        second.status, 400,
        "a second redeem gave an answer: {}",
        second.body
    );
    assert!(!second.body.contains("token"), "{}", second.body);

    // A code that reached a redeem with a wrong verifier is used up (wire-as-built).
    let used = redeem(&cloud, &code_a, &a.verifier).await;
    assert_eq!(used.status, 400, "a used code redeemed: {}", used.body);
}

/// Point b: a code older than 60 s is refused. Sleeps 61 s, so it is a nightly test.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40b_a_code_older_than_sixty_seconds_is_refused() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x44).await;
    let mut browser = cloud.browser();
    let back = run_flow(&mut browser, &att, KEY).await;
    let code = back.query.get("code").unwrap().clone();
    tokio::time::sleep(Duration::from_secs(61)).await;
    let late = redeem(&cloud, &code, &att.verifier).await;
    assert_eq!(late.status, 400, "a 61 s code redeemed: {}", late.body);
    assert!(!late.body.contains("token"));
}

/// Point b: the token, the code and the verifier are in no log, no audit line and no file of the
/// data directory, and no URL the browser was sent to carries the token or the verifier.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40b_no_token_code_or_verifier_in_any_url_log_audit_or_data_file() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x45).await;
    let mut browser = cloud.browser();
    let start_path = att.start_path(KEY);
    assert!(
        !start_path.contains(&att.verifier),
        "the verifier is in the start address"
    );
    let back = run_flow(&mut browser, &att, KEY).await;
    let code = back.query.get("code").unwrap().clone();
    let got = redeem(&cloud, &code, &att.verifier).await;
    let token = got.json()["token"].as_str().unwrap().to_owned();
    // A desktop use of the token, and a refused one, to write more log lines.
    let _ = bearer(&cloud, "GET", "/api/me", &token, "").await;
    let _ = bearer(&cloud, "GET", "/api/me", "x".repeat(43).as_str(), "").await;
    let _ = redeem(&cloud, &code, &att.verifier).await;
    let everything = cloud.everything();
    for secret in [&token, &code, &att.verifier] {
        assert!(
            !everything.contains(secret.as_str()),
            "a secret is in a log or file: {secret}"
        );
    }
    assert!(!back.location.contains(&token));
    assert!(!back.request.contains(&token));
    assert!(
        cloud.audit().contains("signin"),
        "the audit log has no sign-in line"
    );
    assert!(!cloud.audit().contains(&att.verifier));
}

// ---------------------------------------------------------------------------------------------
// Criterion 40 c: the kind, the header, the restart; never admin.
// ---------------------------------------------------------------------------------------------

/// Point c: the token is accepted only in `Authorization: Bearer`; in an address, in another
/// scheme or a malformed header it is not a session; the session survives a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40c_the_token_is_only_in_the_header_and_the_session_survives_a_restart() {
    let p = Provider::start().await;
    let mut cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x46).await;
    let token = app_token(&cloud, &att).await;

    let in_address = http(
        cloud.addr,
        "GET",
        &format!("/api/me?token={token}"),
        &[],
        "",
    )
    .await;
    assert_eq!(in_address.status, 200);
    assert_ne!(
        in_address.json()["signed_in"],
        true,
        "a token in an address signed in"
    );

    let other_scheme = http(
        cloud.addr,
        "GET",
        "/api/me",
        &[("Authorization", &format!("Token {token}"))],
        "",
    )
    .await;
    assert!(is_signed_out(&other_scheme), "{}", other_scheme.body);

    cloud.stop().await;
    cloud.boot().await;
    let after_restart = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(after_restart.status, 200, "{}", after_restart.body);
    assert_eq!(
        after_restart.json()["signed_in"],
        true,
        "the session did not survive a restart"
    );
}

/// Point c's kind and criterion 39's "no token": a named admin's desktop session is `admin: none`
/// and every `/api/admin/*` path answers exactly as an unknown path does.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40c_a_named_admin_app_session_is_never_admin_and_admin_paths_are_the_unknown_404() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x47).await;
    let token = app_token(&cloud, &att).await;

    let me = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(me.json()["admin"], "none", "{}", me.body);

    // The browser of the same named admin is an admin session.
    let mut browser = cloud.browser();
    let signed = browser.signin(KEY).await;
    assert!(
        signed.fragment().contains("signin=ok"),
        "{}",
        signed.fragment()
    );
    let me_browser = browser.me().await;
    assert_ne!(
        me_browser["admin"], "none",
        "the named admin is not admin in a browser"
    );

    for method in ["GET", "POST", "PUT", "DELETE"] {
        let unknown = bearer(&cloud, method, "/api/no-such-route", &token, "{}").await;
        assert_eq!(unknown.status, 404, "{method}: {}", unknown.body);
        for path in [
            "/api/admin/settings",
            "/api/admin/accounts",
            "/api/admin/rooms",
            "/api/admin",
            "/api/admin/accounts/x/disable",
        ] {
            let reply = bearer(&cloud, method, path, &token, "{}").await;
            assert_eq!(reply.status, unknown.status, "{method} {path}");
            assert_eq!(
                reply.body, unknown.body,
                "{method} {path} differs from the unknown path"
            );
            assert_eq!(
                reply.header("content-type"),
                unknown.header("content-type"),
                "{method} {path} content type differs"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 40 f: the sessions list, revoke each way, another account's id, sign-out everywhere.
// ---------------------------------------------------------------------------------------------

/// The list shows both kinds of one account, marks only the own session, and names no device.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40f_the_sessions_list_shows_both_kinds_without_device_names_and_only_the_own_account() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let mut browser = cloud.browser();
    assert!(browser.signin(KEY).await.fragment().contains("signin=ok"));
    let att = Attempt::new(0x48).await;
    let token = app_token(&cloud, &att).await;

    let rows = sessions_of_bearer(&cloud, &token).await;
    let kinds: Vec<&str> = rows.iter().map(|r| r["kind"].as_str().unwrap()).collect();
    assert!(
        kinds.contains(&"browser") && kinds.contains(&"app"),
        "{kinds:?}"
    );
    assert_eq!(rows.iter().filter(|r| r["current"] == true).count(), 1);
    assert_eq!(row_id(&rows, "app", true).len(), 16);
    for row in &rows {
        let keys: Vec<&str> = row
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut keys = keys;
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["created", "current", "id", "kind", "last_use"],
            "a row names more: {row}"
        );
        assert_eq!(row["id"].as_str().unwrap().len(), 16);
    }
    // The browser sees the same account's sessions, with its own one marked.
    let browser_rows = sessions_of_browser(&mut browser).await;
    assert_eq!(browser_rows.len(), rows.len());
    assert_eq!(row_id(&browser_rows, "browser", true).len(), 16);
    // Another account's session is not listed.
    p.script(|s| s.who = Who::new("other-sub", "bo"));
    let mut other = cloud.browser();
    assert!(other.signin(KEY).await.fragment().contains("signin=ok"));
    let other_rows = sessions_of_browser(&mut other).await;
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    for row in &other_rows {
        assert!(
            !ids.contains(&row["id"].as_str().unwrap()),
            "a foreign session is listed"
        );
    }
}

/// Revoke from the browser: the desktop's session is refused at once with 401.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40f_a_browser_revokes_an_app_session_and_the_desktop_is_refused_at_once() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let mut browser = cloud.browser();
    assert!(browser.signin(KEY).await.fragment().contains("signin=ok"));
    let att = Attempt::new(0x49).await;
    let token = app_token(&cloud, &att).await;
    let app_id = row_id(&sessions_of_browser(&mut browser).await, "app", false);

    let revoked = browser
        .post("/api/sessions/revoke", &json!({"id": app_id}).to_string())
        .await;
    assert_eq!(revoked.status, 200, "{}", revoked.body);
    assert_eq!(revoked.json()["ok"], true);
    assert_eq!(revoked.json()["current"], false);
    assert!(is_signed_out(
        &bearer(&cloud, "GET", "/api/me", &token, "").await
    ));
    assert!(is_signed_out(
        &bearer(&cloud, "GET", "/api/account", &token, "").await
    ));
    assert_ne!(
        bearer(&cloud, "POST", "/api/ticket", &token, "{}")
            .await
            .status,
        200
    );
    // The browser's own session is untouched.
    assert_eq!(browser.me().await["signed_in"], true);
}

/// Revoke from the desktop: a browser session ends; a foreign account's id is `unknown`; a
/// desktop request with an `Origin` is refused (403).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40f_the_desktop_revokes_a_browser_session_and_a_foreign_id_is_unknown() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let mut browser = cloud.browser();
    assert!(browser.signin(KEY).await.fragment().contains("signin=ok"));
    let att = Attempt::new(0x4a).await;
    let token = app_token(&cloud, &att).await;
    let browser_id = row_id(&sessions_of_bearer(&cloud, &token).await, "browser", false);

    // Another account's browser session.
    p.script(|s| s.who = Who::new("other-sub", "bo"));
    let mut other = cloud.browser();
    assert!(other.signin(KEY).await.fragment().contains("signin=ok"));
    let other_id = row_id(&sessions_of_browser(&mut other).await, "browser", true);
    let foreign = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &json!({"id": other_id}).to_string(),
    )
    .await;
    assert_eq!(foreign.status, 400, "{}", foreign.body);
    assert!(foreign.body.contains("unknown"), "{}", foreign.body);
    assert_eq!(
        other.me().await["signed_in"],
        true,
        "a foreign session was revoked"
    );

    // With an Origin header the desktop's POST is refused (the page rule of the wire).
    let with_origin = http(
        cloud.addr,
        "POST",
        "/api/sessions/revoke",
        &[
            ("Authorization", &format!("Bearer {token}")),
            ("Content-Type", JSON),
            ("Origin", PUBLIC),
        ],
        &json!({"id": browser_id}).to_string(),
    )
    .await;
    assert_eq!(with_origin.status, 403, "{}", with_origin.body);

    let revoked = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &json!({"id": browser_id}).to_string(),
    )
    .await;
    assert_eq!(revoked.status, 200, "{}", revoked.body);
    assert_eq!(revoked.json()["current"], false);
    let browser_me = browser.send("GET", "/api/me", &[], "").await;
    assert_ne!(
        browser_me.json()["signed_in"],
        true,
        "the revoked browser session still signs in: {}",
        browser_me.body
    );
}

/// Sign out everywhere with the desktop's bearer ends the account's browser and app sessions.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40f_signout_everywhere_with_a_bearer_ends_every_session_of_the_account() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let mut browser = cloud.browser();
    assert!(browser.signin(KEY).await.fragment().contains("signin=ok"));
    let first = app_token(&cloud, &Attempt::new(0x4b).await).await;
    let second = app_token(&cloud, &Attempt::new(0x4c).await).await;
    let out = bearer(&cloud, "POST", "/api/signout-everywhere", &first, "{}").await;
    assert_eq!(out.status, 200, "{}", out.body);
    assert!(is_signed_out(
        &bearer(&cloud, "GET", "/api/me", &first, "").await
    ));
    assert!(is_signed_out(
        &bearer(&cloud, "GET", "/api/me", &second, "").await
    ));
    assert_ne!(
        browser.me().await["signed_in"],
        true,
        "the browser survived sign out everywhere"
    );
}

// ---------------------------------------------------------------------------------------------
// Criteria 29 and 30 on a desktop alone; criterion 42 and 21 for a relay connection.
// ---------------------------------------------------------------------------------------------

/// On a login-required cloud a desktop with no browser creates its own group, linked to its
/// account; the account route names the group.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c29_c30_a_desktop_alone_creates_and_links_a_group_on_a_login_required_cloud() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    require_login_now(&cloud);
    let token = app_token(&cloud, &Attempt::new(0x4d).await).await;
    let (acct, tkt) = bearer_ticket(&cloud, &token).await;
    let device = linked_device(0x4d, &cloud, acct, tkt).await;
    assert!(device.is_online());
    assert!(!refused(&device, RefusalReason::LoginRequired));
    let account = bearer(&cloud, "GET", "/api/account", &token, "").await;
    assert_eq!(account.status, 200, "{}", account.body);
    assert_eq!(
        account.json()["linked_group"],
        hex(&[0x4d; 16]),
        "{}",
        account.body
    );
    assert!(
        account.json()["rooms"].as_u64().unwrap() >= 1,
        "{}",
        account.body
    );
}

/// Points c and f with criterion 42: a relay connection that entered with an app session's
/// ticket stays open when that session is revoked, and closes on disable within 1.5 s (21).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c42_c21_an_app_ticket_connection_stays_open_after_revoke_and_closes_on_disable() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let mut browser = cloud.browser();
    assert!(browser.signin(KEY).await.fragment().contains("signin=ok"));
    let att = Attempt::new(0x4e).await;
    let token = app_token(&cloud, &att).await;
    let (acct, tkt) = bearer_ticket(&cloud, &token).await;
    let mut device = linked_device(0x4e, &cloud, acct, tkt).await;
    let app_id = row_id(&sessions_of_browser(&mut browser).await, "app", false);

    let revoked = browser
        .post("/api/sessions/revoke", &json!({"id": app_id}).to_string())
        .await;
    assert_eq!(revoked.status, 200, "{}", revoked.body);
    assert!(is_signed_out(
        &bearer(&cloud, "GET", "/api/me", &token, "").await
    ));
    settle(&mut device, Duration::from_secs(3)).await;
    assert!(
        device.is_online() && !any_refusal(&device),
        "a revoked app session closed its relay connection"
    );

    admin_ok(&cloud, &["disable", &hex(&acct)]);
    let cut = run_until(&mut [&mut device], Duration::from_millis(1_500), |d| {
        refused(d[0], RefusalReason::AccountDisabled)
    })
    .await;
    assert!(cut.is_some(), "a disabled account's connection stayed open");
    assert!(!device.is_online());
}

/// Criterion 21 for the desktop: a disabled account's app session, its ticket and a new desktop
/// sign-in give no session and no ticket.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c21_a_disabled_account_refuses_the_app_session_the_ticket_and_a_new_app_sign_in() {
    let p = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN).await;
    create_accounts_on(&cloud);
    let att = Attempt::new(0x4f).await;
    let token = app_token(&cloud, &att).await;
    let (acct, _) = bearer_ticket(&cloud, &token).await;
    admin_ok(&cloud, &["disable", &hex(&acct)]);
    assert!(
        !me_signed_in(&cloud, &token).await,
        "a disabled account's desktop session is signed in"
    );
    assert_ne!(
        bearer(&cloud, "POST", "/api/ticket", &token, "{}")
            .await
            .status,
        200
    );

    let again = Attempt::new(0x50).await;
    let mut browser = cloud.browser();
    let back = run_flow(&mut browser, &again, KEY).await;
    if back.query.get("outcome").map(String::as_str) == Some("ok") {
        let code = back.query.get("code").unwrap().clone();
        let got = redeem(&cloud, &code, &again.verifier).await;
        assert_ne!(
            got.status, 200,
            "a disabled account got a desktop session: {}",
            got.body
        );
    }
    assert!(!back.location.contains("token"));
}

/// Criterion 42/29 on the login-off side and the old relay protocol: with login off every app
/// route, the start included, is the unknown-path 404 of the server.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c40_with_login_off_every_app_route_is_the_unknown_404() {
    let p = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new(KEY, &p)], "", InstanceSettings::default()).await;
    let att = Attempt::new(0x51).await;
    let unknown = http(cloud.addr, "GET", "/api/no-such-route", &[], "").await;
    assert_eq!(unknown.status, 404);
    let start = http(cloud.addr, "GET", &att.start_path(KEY), &[], "").await;
    assert_eq!(start.status, 404, "{}", start.body);
    assert_eq!(start.body, unknown.body);
    let red = redeem(&cloud, "x", &att.verifier).await;
    assert_eq!(red.status, 404, "{}", red.body);
    assert_eq!(red.body, unknown.body);
    let me = bearer(&cloud, "GET", "/api/me", "x".repeat(43).as_str(), "").await;
    assert_eq!(me.status, 404, "{}", me.body);
    assert_eq!(me.body, unknown.body);
}

async fn settle(d: &mut Device, window: Duration) {
    let _ = run_until(&mut [d], window, |_| false).await;
}
