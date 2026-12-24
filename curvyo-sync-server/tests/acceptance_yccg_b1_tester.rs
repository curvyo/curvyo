//! Acceptance tests of the yccg epic's PR b1 (accounts and login), server side: criteria 4 (the
//! refusal half), 14, 22 to 27, 37 to 39, 43 and 110 to 112 of `specs/yccg-cloud/specification.md`,
//! written before the implementation was read (`docs/playbooks/tester.md`). Criterion 107 is a
//! licence and dependency check made outside the tests (see the report).
//!
//! Two kinds of cloud: the in-process cloud of `support::oidc_cloud` for the sign-in steps (raw HTTP
//! as a browser sends it, the test provider on loopback), and the real `curvyo-sync-server` binary
//! for start-up refusals, exit codes, the data directory marker and the operator's `admin` commands.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use support::http_get;
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, Reply, http};
use support::oidc_provider::{CLIENT_ID, CLIENT_SECRET, Provider, Script, Who};
use support::oidc_tokens::Key;

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-sync-server");
const KEY: &str = "kc";
const ADMIN_ADMIN_1: &str = "[[admin]]\nprovider = \"kc\"\nsubject = \"admin-1\"\n";
type Claims = Arc<dyn Fn(&mut Value) + Send + Sync>;

fn claims(change: impl Fn(&mut Value) + Send + Sync + 'static) -> Claims {
    Arc::new(change)
}

/// One refused-token case: a change of the provider's script.
type Case = (&'static str, fn(&mut Script));

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// `key=value` pairs of a URL query or a fragment, decoded.
fn pairs(text: &str) -> BTreeMap<String, String> {
    form_urlencoded::parse(text.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

/// The pairs after `?` of a path or an authorization URL.
fn query(url: &str) -> BTreeMap<String, String> {
    pairs(url.split_once('?').map_or("", |(_, q)| q))
}

/// The `signin` outcome in the fragment of a callback's answer.
fn outcome_of(reply: &Reply) -> String {
    let fragment = reply
        .header("location")
        .and_then(|l| l.split_once('#'))
        .map(|(_, f)| f.to_owned())
        .unwrap_or_default();
    pairs(&fragment)
        .remove("signin")
        .unwrap_or_else(|| format!("no-outcome-status-{}", reply.status))
}

fn signed_in(me: &Value) -> bool {
    me["signed_in"] == true
}

fn session_of(b: &Browser) -> String {
    b.jar
        .get("__Host-curvyo-session")
        .cloned()
        .expect("a session cookie in the jar")
}

async fn cloud_with(provider: &Provider, config: &str) -> Cloud {
    Cloud::start(&[Entry::new(KEY, provider)], config).await
}

/// The operator's command on the data directory's running server: (exit code, stdout and stderr).
fn admin(data: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(BIN)
        .arg("admin")
        .args(args)
        .arg("--data")
        .arg(data)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), text)
}

fn create_accounts_on(cloud: &Cloud) {
    let (code, out) = admin(
        &cloud.data(),
        &["settings", "set", "create_on_first_login", "on"],
    );
    assert_eq!(code, 0, "{out}");
}

/// `GET /api/me` with one session cookie and nothing else: a stolen or copied cookie.
async fn me_with_cookie(cloud: &Cloud, value: &str) -> Value {
    let cookie = format!("__Host-curvyo-session={value}");
    let reply = http(
        cloud.addr,
        "GET",
        "/api/me",
        &[("Cookie", cookie.as_str())],
        "",
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()
}

/// The `[[oidc]]` entry and the `[[admin]]` text of a whole config file for `cloud`.
fn config_text(cloud: &Cloud, provider: &Provider, admins: &str) -> String {
    format!(
        "public_url = \"{PUBLIC}\"\n[[oidc]]\nid = \"{KEY}\"\nname = \"Test {KEY}\"\nissuer = \"{}\"\nclient_id = \"{CLIENT_ID}\"\nclient_secret_file = \"{}\"\n{admins}",
        provider.issuer(),
        cloud.dir.path().join("secret").display()
    )
}

/// The real binary, started with a config file, its output read in the background.
struct Proc {
    child: Child,
    out: Arc<Mutex<String>>,
}

impl Proc {
    fn spawn(args: &[String]) -> Self {
        let mut child = Command::new(BIN)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = Arc::new(Mutex::new(String::new()));
        let mut pipes: Vec<Box<dyn Read + Send>> = Vec::new();
        if let Some(p) = child.stdout.take() {
            pipes.push(Box::new(p));
        }
        if let Some(p) = child.stderr.take() {
            pipes.push(Box::new(p));
        }
        for mut pipe in pipes {
            let out = Arc::clone(&out);
            std::thread::spawn(move || {
                let mut buf = [0_u8; 512];
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    out.lock()
                        .unwrap()
                        .push_str(&String::from_utf8_lossy(&buf[..n]));
                }
            });
        }
        Self { child, out }
    }

    fn text(&self) -> String {
        self.out.lock().unwrap().clone()
    }

    /// The output once it contains `needle` (or after 20 seconds, whatever it holds).
    fn wait_for(&self, needle: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let text = self.text();
            if text.contains(needle) || Instant::now() > deadline {
                return text;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The address of the `listening on` line.
    fn listen_addr(&self) -> SocketAddr {
        let text = self.wait_for("listening on ");
        let (_, rest) = text.split_once("listening on ").expect("a listen line");
        rest.split([' ', '"']).next().unwrap().parse().unwrap()
    }

    fn exit_code(&mut self) -> Option<i32> {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code();
            }
            if Instant::now() > deadline {
                let _ = self.child.kill();
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn server_args(data: &Path, config: &Path) -> Vec<String> {
    vec![
        "--config".into(),
        config.display().to_string(),
        "--data".into(),
        data.display().to_string(),
        "--listen".into(),
        "127.0.0.1:0".into(),
    ]
}

fn write_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

// ---------------------------------------------------------------------------------------------
// Criterion 22: OpenID Connect sign-in, the flow and the refused tokens.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c22_sign_in_uses_the_code_flow_with_pkce_state_and_nonce() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    let start = b.start(KEY).await;
    assert_eq!(start.status, 200, "{}", start.body);
    let location = start.json()["location"].as_str().unwrap().to_owned();
    let q = query(&location);
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["redirect_uri"], format!("{PUBLIC}/api/oidc/callback"));
    assert_eq!(q["code_challenge_method"], "S256");
    assert!(
        q["scope"].split(' ').any(|s| s == "openid"),
        "scope {}",
        q["scope"]
    );
    for key in ["state", "nonce", "code_challenge"] {
        assert!(!q[key].is_empty(), "{key} is missing");
    }
    let target = Browser::authorize(&start).await;
    let done = b.callback(&target).await;
    assert_eq!(outcome_of(&done), "ok", "{}", done.fragment());
    assert!(signed_in(&b.me().await));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c22_forged_wrong_or_expired_id_tokens_are_refused_each_case() {
    let cases: Vec<Case> = vec![
        ("bad signature", |s| s.signing.corrupt = true),
        ("signed by a key the provider does not publish", |s| {
            s.signing.key = Some(Key::RsaB);
        }),
        ("unknown kid", |s| s.signing.kid = Some("zz".to_owned())),
        ("alg none", |s| {
            s.signing.alg = "none".to_owned();
            s.signing.key = None;
        }),
        ("HS256 with a guessed secret", |s| {
            s.signing.alg = "HS256".to_owned();
            s.signing.key = None;
            s.signing.secret = Some("guess".to_owned());
        }),
        ("expired", |s| {
            s.claims = Some(claims(|c| c["exp"] = json!(unix_now() - 3600)));
        }),
        ("another audience (another client id)", |s| {
            s.claims = Some(claims(|c| c["aud"] = json!("someone-else")));
        }),
        ("wrong nonce", |s| {
            s.claims = Some(claims(|c| c["nonce"] = json!("not-the-nonce")));
        }),
        ("another issuer", |s| {
            s.claims = Some(claims(|c| c["iss"] = json!("https://evil.example")));
        }),
    ];
    for (name, change) in cases {
        let p = Provider::start().await;
        p.script(change);
        let cloud = cloud_with(&p, "").await;
        create_accounts_on(&cloud);
        let mut b = cloud.browser();
        let done = b.signin(KEY).await;
        assert_ne!(outcome_of(&done), "ok", "case `{name}` was accepted");
        assert!(!signed_in(&b.me().await), "case `{name}` signed in");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c22_replayed_callback_is_refused() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    let start = b.start(KEY).await;
    let target = Browser::authorize(&start).await;
    let first = b.callback(&target).await;
    assert_eq!(outcome_of(&first), "ok", "{}", first.fragment());
    let replay = b.callback(&target).await;
    assert_ne!(
        outcome_of(&replay),
        "ok",
        "the same callback signed in twice"
    );
    let mut other = cloud.browser();
    let elsewhere = other.callback(&target).await;
    assert_ne!(
        outcome_of(&elsewhere),
        "ok",
        "a replayed callback in a new browser signed in"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c22_callback_with_a_foreign_state_is_refused() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    let start = b.start(KEY).await;
    let target = Browser::authorize(&start).await;
    let state = query(&target)["state"].clone();
    let forged = target.replace(&format!("state={state}"), "state=forged-state-value");
    assert_ne!(forged, target);
    let reply = b.callback(&forged).await;
    assert_ne!(outcome_of(&reply), "ok", "a foreign state signed in");
    assert!(!signed_in(&b.me().await));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c22_admin_session_cannot_add_a_provider_or_an_admin() {
    let p = Provider::start().await;
    p.script(|s| s.who = Who::new("admin-1", "grace"));
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN_ADMIN_1).await;
    let mut admin_browser = cloud.browser();
    assert_eq!(outcome_of(&admin_browser.signin(KEY).await), "ok");
    assert_eq!(admin_browser.me().await["admin"], "active");
    let body =
        json!({"id": "evil", "issuer": "https://evil.example", "client_id": "x"}).to_string();
    for path in ["/api/admin/providers", "/api/admin/admins"] {
        let reply = admin_browser.post(path, &body).await;
        assert!(
            !(200..300).contains(&reply.status),
            "{path} answered {} for an admin session",
            reply.status
        );
    }
    let mut fresh = cloud.browser();
    let me = fresh.me().await;
    assert_eq!(me["providers"].as_array().unwrap().len(), 1, "{me}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 23: identity is issuer and subject, never e-mail; criterion 24: first login.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c23_a_changed_e_mail_keeps_the_account() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    assert_eq!(outcome_of(&cloud.browser().signin(KEY).await), "ok");
    p.script(|s| s.who.email = Some("new-address@example.net".to_owned()));
    let mut again = cloud.browser();
    assert_eq!(outcome_of(&again.signin(KEY).await), "ok");
    assert_eq!(
        cloud.accounts_file().matches("subject-1").count(),
        1,
        "{}",
        cloud.accounts_file()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c23_the_same_e_mail_at_two_providers_gives_two_accounts() {
    let p1 = Provider::start().await;
    let p2 = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new("kc", &p1), Entry::new("kc2", &p2)], "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin("kc").await), "ok");
    assert_eq!(outcome_of(&b.signin("kc2").await), "ok");
    assert_eq!(
        cloud.accounts_file().matches("subject-1").count(),
        2,
        "{}",
        cloud.accounts_file()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c23_an_unverified_e_mail_never_matches_an_account() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    assert_eq!(outcome_of(&cloud.browser().signin(KEY).await), "ok");
    p.script(|s| {
        s.who = Who {
            email_verified: false,
            ..Who::new("s-2", "bob")
        }
    });
    let mut bob = cloud.browser();
    assert_eq!(outcome_of(&bob.signin(KEY).await), "ok");
    assert_eq!(
        bob.me().await["display_name"],
        "bob",
        "signed into ada's account"
    );
    assert_eq!(cloud.accounts_file().matches("s-2").count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c24_unknown_identity_is_refused_with_a_reference_when_creation_is_off() {
    let p = Provider::start().await;
    p.script(|s| s.who = Who::new("stranger-24", "stranger"));
    let cloud = cloud_with(&p, "").await;
    let mut b = cloud.browser();
    let done = b.signin(KEY).await;
    assert_eq!(outcome_of(&done), "refused", "{}", done.fragment());
    assert!(
        pairs(&done.fragment()).contains_key("ref"),
        "no reference: {}",
        done.fragment()
    );
    assert!(!done.fragment().contains("stranger"));
    assert!(!signed_in(&b.me().await));
    assert!(!cloud.accounts_file().contains("stranger-24"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c24_with_creation_on_the_filters_of_the_entry_apply() {
    let p = Provider::start().await;
    let cloud = Cloud::start(
        &[Entry {
            id: KEY,
            provider: &p,
            extra: "email_domain = \"other.example\"\n",
        }],
        "",
    )
    .await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    let done = b.signin(KEY).await;
    assert_ne!(
        outcome_of(&done),
        "ok",
        "an e-mail outside the filter signed in"
    );
    assert!(!cloud.accounts_file().contains("subject-1"));
}

// ---------------------------------------------------------------------------------------------
// Criterion 25: the provider is down.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c25_signed_in_devices_keep_working_while_the_provider_is_down() {
    // Finding F1 (tester, 2026-12-13), fixed by the implementer on 2026-12-14: a start now reads the provider's discovery again, so a provider that is down answers 503 `unreachable`.
    let mut p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    p.stop().await;
    assert!(
        signed_in(&b.me().await),
        "the session ended with the provider"
    );
    let mut newcomer = cloud.browser();
    let began = Instant::now();
    let start = newcomer.start(KEY).await;
    assert!(began.elapsed() < Duration::from_secs(12), "the login hung");
    assert_eq!(start.status, 503, "{}", start.body);
    assert!(start.body.contains("unreachable"), "{}", start.body);
    p.restart().await;
    let mut later = cloud.browser();
    assert_eq!(
        outcome_of(&later.signin(KEY).await),
        "ok",
        "login did not come back"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 26: the session cookie, sign-out, sign-out everywhere, forged cross-site posts.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c26_the_session_cookie_has_the_required_attributes_and_no_token_in_the_url() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    let done = b.signin(KEY).await;
    assert_eq!(outcome_of(&done), "ok");
    let cookies = done.all("set-cookie");
    let session = cookies
        .iter()
        .find(|c| c.starts_with("__Host-curvyo-session="))
        .expect("a session cookie");
    for attribute in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"] {
        assert!(session.contains(attribute), "{session} lacks {attribute}");
    }
    assert!(
        !session.to_ascii_lowercase().contains("domain="),
        "{session} has a Domain"
    );
    let value = session
        .split(';')
        .next()
        .unwrap()
        .split_once('=')
        .unwrap()
        .1;
    assert_ne!(value, "");
    let location = done.header("location").unwrap_or_default();
    assert!(!location.contains(value), "the session is in the redirect");
    assert!(
        !cloud.log_text().contains(value),
        "the session is in the log"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c26_sign_out_ends_the_session_on_the_server() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    let value = session_of(&b);
    assert!(signed_in(&me_with_cookie(&cloud, &value).await));
    let out = b.post("/api/signout", "{}").await;
    assert_eq!(out.status, 200, "{}", out.body);
    assert!(
        !signed_in(&me_with_cookie(&cloud, &value).await),
        "the session survived sign-out"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c26_sign_out_everywhere_ends_every_session_of_the_user() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut first = cloud.browser();
    let mut second = cloud.browser();
    assert_eq!(outcome_of(&first.signin(KEY).await), "ok");
    assert_eq!(outcome_of(&second.signin(KEY).await), "ok");
    let (a, b) = (session_of(&first), session_of(&second));
    let out = first.post("/api/signout-everywhere", "{}").await;
    assert_eq!(out.status, 200, "{}", out.body);
    assert!(
        !signed_in(&me_with_cookie(&cloud, &a).await),
        "first session survived"
    );
    assert!(
        !signed_in(&me_with_cookie(&cloud, &b).await),
        "second session survived"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c26_a_cross_site_or_originless_post_is_refused_and_ends_nothing() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    let value = session_of(&b);
    let foreign = b
        .send(
            "POST",
            "/api/signout",
            &[("Content-Type", JSON), ("Origin", "https://evil.example")],
            "{}",
        )
        .await;
    assert_ne!(foreign.status, 200, "a foreign origin could sign out");
    let originless = b
        .send("POST", "/api/signout", &[("Content-Type", JSON)], "{}")
        .await;
    assert_ne!(
        originless.status, 200,
        "a post without an origin could sign out"
    );
    assert!(
        signed_in(&me_with_cookie(&cloud, &value).await),
        "the session was ended"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 27 (replaced in place): failed callbacks from one address are throttled.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c27_fifty_failed_callbacks_throttle_the_address_with_a_named_reason() {
    // Finding F2 (tester, 2026-12-13), fixed by the implementer on 2026-12-14: the 50th failed callback now blocks the address, so the 51st is throttled.
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    let mut b = cloud.browser();
    for i in 0..50 {
        let _ = b
            .callback(&format!("/api/oidc/callback?code=bogus{i}&state=bogus"))
            .await;
    }
    let refused = b
        .callback("/api/oidc/callback?code=bogus-51&state=bogus")
        .await;
    let throttled = refused.status == 429 || outcome_of(&refused) == "throttled";
    assert!(
        throttled,
        "51st callback: status {}, outcome `{}`, location {:?}",
        refused.status,
        outcome_of(&refused),
        refused.header("location")
    );
    let wait = serde_json::from_str::<Value>(&refused.body)
        .ok()
        .and_then(|v| v.get("wait").and_then(Value::as_u64))
        .or_else(|| {
            let fragment = refused
                .header("location")
                .and_then(|l| l.split_once('#'))
                .map(|(_, f)| f.to_owned())
                .unwrap_or_default();
            pairs(&fragment).get("wait").and_then(|w| w.parse().ok())
        });
    if let Some(wait) = wait {
        assert!(wait <= 900, "the wait {wait} s is above 15 minutes");
    }
    assert!(
        !cloud.audit().contains("bogus"),
        "a code or state reached the audit log"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 37: admin functions give the same answer to a user and to a stranger.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c37_admin_paths_look_the_same_as_unknown_paths_to_users_and_strangers() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let mut user = cloud.browser();
    assert_eq!(outcome_of(&user.signin(KEY).await), "ok");
    let mut stranger = cloud.browser();
    let mut answers = Vec::new();
    for path in ["/api/admin/accounts", "/api/admin/no-such-function"] {
        let u = user.send("GET", path, &[], "").await;
        let s = stranger.send("GET", path, &[], "").await;
        answers.push((path, u.status, u.body, s.status, s.body));
    }
    let (_, us1, ub1, ss1, sb1) = answers[0].clone();
    let (_, us2, ub2, ss2, sb2) = answers[1].clone();
    assert_eq!(us1, us2, "a user learns whether an admin function exists");
    assert_eq!(ub1, ub2, "a user learns whether an admin function exists");
    assert_eq!(
        ss1, ss2,
        "a stranger learns whether an admin function exists"
    );
    assert_eq!(
        sb1, sb2,
        "a stranger learns whether an admin function exists"
    );
    assert_ne!(us1, 200, "a user reached an admin function");
    assert_ne!(ss1, 200, "a stranger reached an admin function");
}

// ---------------------------------------------------------------------------------------------
// Criterion 38: the data kept per account; criterion 39: the audit log and no secret anywhere.
// ---------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c38_the_store_keeps_only_the_listed_fields() {
    let p = Provider::start().await;
    p.script(|s| {
        s.who = Who {
            groups: vec!["team-x".to_owned()],
            ..Who::new("s-38", "carol")
        }
    });
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    assert_eq!(outcome_of(&cloud.browser().signin(KEY).await), "ok");
    let store = cloud.accounts_file();
    assert!(store.contains("s-38"), "the subject is missing: {store}");
    assert!(
        store.contains(&p.issuer()),
        "the issuer is missing: {store}"
    );
    assert!(
        store.contains("carol"),
        "the display name is missing: {store}"
    );
    assert!(
        !store.contains("example.org"),
        "an e-mail address is stored: {store}"
    );
    assert!(!store.contains("team-x"), "a group is stored: {store}");
    let everything = cloud.everything().to_ascii_lowercase();
    assert!(
        !everything.contains("password"),
        "a password word is in the data or the log"
    );
    assert!(
        !everything.contains("password_hash") && !everything.contains("passwordhash"),
        "a password hash field is in the data or the log"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c39_the_audit_log_grows_and_no_secret_reaches_data_or_log() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    create_accounts_on(&cloud);
    let after_setting = cloud.audit().len();
    assert!(
        after_setting > 0,
        "the settings change is not in the audit log"
    );
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    let value = session_of(&b);
    let after_sign_in = cloud.audit().len();
    assert!(
        after_sign_in > after_setting,
        "the sign-in is not in the audit log"
    );
    p.script(|s| s.signing.corrupt = true);
    let mut bad = cloud.browser();
    let _ = bad.signin(KEY).await;
    let after_refusal = cloud.audit().len();
    assert!(
        after_refusal > after_sign_in,
        "the refusal is not in the audit log"
    );
    assert_eq!(b.post("/api/signout", "{}").await.status, 200);
    assert!(
        cloud.audit().len() > after_refusal,
        "the sign-out is not in the audit log"
    );
    let everything = cloud.everything();
    for secret in p.secrets() {
        assert!(
            !everything.contains(&secret),
            "a provider secret reached disk or the log"
        );
    }
    assert!(
        !everything.contains(&value),
        "a session token reached disk or the log"
    );
    assert!(
        !everything.contains(CLIENT_SECRET),
        "the client secret reached disk or the log"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 110 to 112: the provider, the first admin and login off.
// ---------------------------------------------------------------------------------------------

#[test]
fn b1_c110_login_on_is_refused_without_a_configured_provider() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        &format!("public_url = \"{PUBLIC}\"\n"),
    );
    let proc = Proc::spawn(&server_args(&data, &config));
    proc.listen_addr();
    let (code, out) = admin(&data, &["settings", "set", "login", "optional"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("Login stays off: configure an OpenID provider first."),
        "{out}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c111_nobody_named_means_nobody_is_admin() {
    let p = Provider::start().await;
    let cloud = cloud_with(&p, "").await;
    assert!(
        cloud.log_text().contains("no admin named"),
        "{}",
        cloud.log_text()
    );
    create_accounts_on(&cloud);
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    assert_eq!(b.me().await["admin"], "none");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c111_a_named_subject_is_admin_at_sign_in() {
    let p = Provider::start().await;
    p.script(|s| s.who = Who::new("admin-1", "grace"));
    let cloud = Cloud::start(&[Entry::new(KEY, &p)], ADMIN_ADMIN_1).await;
    let mut b = cloud.browser();
    assert_eq!(outcome_of(&b.signin(KEY).await), "ok");
    assert_eq!(b.me().await["admin"], "active");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c111_the_operator_learns_a_subject_and_a_removed_name_loses_admin_at_restart() {
    // Finding F3 (tester, 2026-12-13), fixed by the implementer on 2026-12-14: the accounts task ends every admin right when it loads the sessions.
    let p = Provider::start().await;
    p.script(|s| s.who = Who::new("s-learn", "dana"));
    let mut cloud = cloud_with(&p, "").await;
    let mut refused = cloud.browser();
    let done = refused.signin(KEY).await;
    let reference = pairs(&done.fragment())
        .get("ref")
        .cloned()
        .unwrap_or_default();
    assert_eq!(reference.chars().count(), 4, "{}", done.fragment());
    let (code, listed) = admin(&cloud.data(), &["identities"]);
    assert_eq!(code, 0, "{listed}");
    assert!(
        listed.contains("s-learn") && listed.contains(&reference),
        "{listed}"
    );
    // Name the subject, restart, sign in: admin.
    let text = config_text(
        &cloud,
        &p,
        "[[admin]]\nprovider = \"kc\"\nsubject = \"s-learn\"\n",
    );
    std::fs::write(cloud.dir.path().join("cloud.toml"), text).unwrap();
    cloud.stop().await;
    cloud.boot().await;
    let mut admin_browser = cloud.browser();
    assert_eq!(outcome_of(&admin_browser.signin(KEY).await), "ok");
    assert_eq!(admin_browser.me().await["admin"], "active");
    let value = session_of(&admin_browser);
    // Remove the name, restart: the session stays, the admin right goes.
    let text = config_text(&cloud, &p, "");
    std::fs::write(cloud.dir.path().join("cloud.toml"), text).unwrap();
    cloud.stop().await;
    cloud.boot().await;
    let me = me_with_cookie(&cloud, &value).await;
    assert!(signed_in(&me), "the restart dropped the session: {me}");
    assert_eq!(me["admin"], "renew", "a removed name kept admin: {me}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c112_login_off_needs_no_provider_and_no_admin() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        &format!("public_url = \"{PUBLIC}\"\n"),
    );
    let proc = Proc::spawn(&server_args(&data, &config));
    let addr = proc.listen_addr();
    let (status, body) = http_get(addr, "/healthz").await;
    assert_eq!((status, body.trim()), (200, "ok"));
    let text = proc.wait_for("listening on ");
    assert!(!text.to_ascii_lowercase().contains("error"), "{text}");
    assert!(!text.contains("OpenID"), "{text}");
    let reply = http(addr, "GET", "/api/me", &[], "").await;
    assert_eq!(
        reply.status, 404,
        "an account route answers with login off: {}",
        reply.body
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 4 (the refusal half): no login without an https public_url; no TLS on the port.
// ---------------------------------------------------------------------------------------------

#[test]
fn b1_c4_a_plain_http_public_url_for_a_remote_host_is_refused_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        "public_url = \"http://cloud.example.org\"\n",
    );
    let mut proc = Proc::spawn(&server_args(&data, &config));
    let code = proc.exit_code();
    let text = proc.text();
    assert!(code.is_some_and(|c| c != 0), "the server started: {text}");
    assert!(
        text.contains("public_url"),
        "the refusal does not name the key: {text}"
    );
    assert!(!text.contains("listening on"), "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn b1_c4_login_with_an_http_localhost_public_url_is_refused_and_has_no_account_route() {
    let dir = tempfile::tempdir().unwrap();
    let p = Provider::start().await;
    write_file(dir.path(), "secret", CLIENT_SECRET);
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        &format!(
            "public_url = \"http://localhost:8787\"\n[[oidc]]\nid = \"kc\"\nname = \"Test kc\"\nissuer = \"{}\"\nclient_id = \"{CLIENT_ID}\"\nclient_secret_file = \"{}\"\n",
            p.issuer(),
            dir.path().join("secret").display()
        ),
    );
    let proc = Proc::spawn(&server_args(&data, &config));
    let addr = proc.listen_addr();
    let text = proc.wait_for("login off");
    assert!(text.contains("login off"), "{text}");
    let (code, out) = admin(&data, &["settings", "set", "login", "optional"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("Login stays off: sign-in needs an https public_url."),
        "{out}"
    );
    let reply = http(
        addr,
        "POST",
        "/api/oidc/start",
        &[("Content-Type", JSON), ("Origin", "http://localhost:8787")],
        "{\"provider\":\"kc\"}",
    )
    .await;
    assert_eq!(
        reply.status, 404,
        "a cookie route answers without https: {}",
        reply.body
    );
    let (status, headers_text) = {
        let reply = http(addr, "GET", "/.well-known/curvyo-cloud", &[], "").await;
        (
            reply.status,
            reply.header("strict-transport-security").map(str::to_owned),
        )
    };
    assert_eq!(status, 200);
    assert!(headers_text.is_none(), "HSTS was sent over http");
}

#[test]
fn b1_c4_the_port_answers_no_tls() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        &format!("public_url = \"{PUBLIC}\"\n"),
    );
    let proc = Proc::spawn(&server_args(&data, &config));
    let addr = proc.listen_addr();
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    // A TLS 1.2 ClientHello prefix: record type 0x16, version 3.1, a handshake of 0x2f bytes.
    let hello = [
        0x16, 0x03, 0x01, 0x00, 0x2f, 0x01, 0x00, 0x00, 0x2b, 0x03, 0x03,
    ];
    stream.write_all(&hello).unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    assert!(
        answer.first() != Some(&0x16) && answer.first() != Some(&0x15),
        "the port answered with TLS: {answer:?}"
    );
    assert!(
        answer.is_empty() || answer.starts_with(b"HTTP/"),
        "{answer:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 14: the data directory format 3, migrations and refusals.
// ---------------------------------------------------------------------------------------------

#[test]
fn b1_c14_a_new_data_directory_is_format_3() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let config = write_file(
        dir.path(),
        "cloud.toml",
        &format!("public_url = \"{PUBLIC}\"\n"),
    );
    let proc = Proc::spawn(&server_args(&data, &config));
    proc.listen_addr();
    let text = proc.wait_for("new data directory, format 5");
    assert!(text.contains("new data directory, format 5"), "{text}");
    let marker = std::fs::read_to_string(data.join("curvyo-data.toml")).unwrap();
    assert!(marker.contains("format = 5"), "{marker}");
}

#[test]
fn b1_c14_a_format_1_directory_gets_only_its_marker_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("curvyo-data.toml"), "format = 1\n").unwrap();
    let proc = Proc::spawn(&[
        "--data".to_owned(),
        data.display().to_string(),
        "--listen".to_owned(),
        "127.0.0.1:0".to_owned(),
    ]);
    let text = proc.wait_for("migrated from format 1 to format 5");
    assert!(
        text.contains(
            "data directory migrated from format 1 to format 5: only its marker was rewritten"
        ),
        "{text}"
    );
    let marker = std::fs::read_to_string(data.join("curvyo-data.toml")).unwrap();
    assert!(marker.contains("format = 5"), "{marker}");
}

#[test]
fn b1_c14_a_newer_directory_is_refused_and_not_written() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(data.join("curvyo-data.toml"), "format = 6\n").unwrap();
    let mut proc = Proc::spawn(&[
        "--data".to_owned(),
        data.display().to_string(),
        "--listen".to_owned(),
        "127.0.0.1:0".to_owned(),
    ]);
    let code = proc.exit_code();
    let text = proc.text();
    assert!(
        code.is_some_and(|c| c != 0),
        "a format 6 directory was opened: {text}"
    );
    assert!(
        text.contains("written by a newer Curvyo cloud (format 6)"),
        "{text}"
    );
    assert_eq!(
        std::fs::read_to_string(data.join("curvyo-data.toml")).unwrap(),
        "format = 6\n"
    );
    assert!(
        !data.join("accounts").exists(),
        "the refusal wrote accounts/"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 43: the guide documents the setup (text check of docs/guides/sync-server.md).
// ---------------------------------------------------------------------------------------------

#[test]
fn b1_c43_guide_documents_the_admin_providers_and_recovery() {
    // The guide was split into four in stage e3 (criterion 106); the text is in the four.
    let guide: String = [
        "sync-server",
        "cloud-operations",
        "cloud-accounts",
        "connector",
    ]
    .iter()
    .map(|g| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../docs/guides/{g}.md"));
        std::fs::read_to_string(path).unwrap()
    })
    .collect();
    for needle in [
        "Naming the first admin",
        "[[admin]]",
        "Keycloak",
        "Authentik",
        "admin settings set login optional",
        "admin settings set login off",
        "admin identities",
        "What the cloud keeps about an account",
        "accounts/audit.log",
        "The admin forgot who they are, or the provider is gone",
        "is gone for good",
    ] {
        assert!(guide.contains(needle), "the guide lacks `{needle}`");
    }
}
