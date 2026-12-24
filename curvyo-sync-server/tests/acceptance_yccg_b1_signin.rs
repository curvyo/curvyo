//! Plan tasks B1.4 and B1.6, criteria 4, 22 to 24, 26, 27, 37 to 39 and 112: the sign-in routes
//! against a test provider, with raw HTTP as a browser sends it (cookies, CSRF, the one 404, the
//! fragment of the redirect, the throttle, the audit log and what the data directory never holds).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use serde_json::json;
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, http};
use support::oidc_provider::{CLIENT_SECRET, IssParam, Provider, Who};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

fn mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn is_token(text: &str) -> bool {
    text.len() == 43
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

async fn cloud_with(provider: &Provider, config: &str) -> Cloud {
    Cloud::start(&[Entry::new("test", provider)], config).await
}

/// Criteria 37 and 112: every `/api` path answers the same 404 with login off and, with login on,
/// for an unknown path and a wrong method.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_404_for_login_off_unknown_paths_and_wrong_methods() {
    let provider = Provider::start().await;
    let off = InstanceSettings::default();
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, off).await;
    let expected = json!({"error": "not-found"});
    for (method, path) in [
        ("GET", "/api/me"),
        ("POST", "/api/oidc/start"),
        ("GET", "/api/oidc/callback"),
        ("POST", "/api/signout"),
        ("GET", "/api/anything"),
        ("GET", "/api"),
    ] {
        let reply = http(
            cloud.addr,
            method,
            path,
            &[("Content-Type", JSON), ("Origin", PUBLIC)],
            "{}",
        )
        .await;
        assert_eq!(reply.status, 404, "{method} {path}");
        assert_eq!(reply.json(), expected);
        assert_eq!(reply.header("content-type"), Some("application/json"));
        assert_eq!(reply.header("cache-control"), Some("no-store"));
        assert_eq!(reply.all("set-cookie"), [] as [&str; 0]);
    }
    drop(cloud);
    let on = cloud_with(&provider, ADMIN).await;
    let mut bodies = Vec::new();
    for (method, path) in [
        ("GET", "/api/nothing"),
        ("GET", "/api/oidc/start"),
        ("POST", "/api/me"),
        ("DELETE", "/api/signout"),
        ("GET", "/api"),
        ("GET", "/api/oidc/callback/extra"),
    ] {
        let reply = http(
            on.addr,
            method,
            path,
            &[("Content-Type", JSON), ("Origin", PUBLIC)],
            "{}",
        )
        .await;
        assert_eq!(reply.status, 404, "{method} {path}");
        bodies.push(reply.body);
    }
    assert!(
        bodies.iter().all(|b| b == r#"{"error":"not-found"}"#),
        "{bodies:?}"
    );
}

/// Criterion 4 (the half of a cloud that cannot set cookies): login is stored `optional`, but a
/// plain `http` public URL keeps every cookie route silent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_cookie_route_answers_without_an_https_public_url() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, "public_url = \"http://localhost:8787\"\n").await;
    let mut browser = cloud.browser();
    for path in ["/api/me", "/api/oidc/callback"] {
        let reply = browser.send("GET", path, &[], "").await;
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.all("set-cookie"), [] as [&str; 0]);
    }
    let start = browser.start("test").await;
    assert_eq!(start.status, 404);
    assert_eq!(browser.jar.len(), 0);
}

/// Criteria 22, 26, 38: a named admin signs in, is shown to themselves and signs out; the
/// cookies, the fragment, the files and the audit log are exactly as decided.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_named_admin_signs_in_is_shown_and_signs_out() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();
    let me = browser.me().await;
    assert_eq!(
        me,
        json!({"signed_in": false, "providers": [{"id": "test", "name": "Test test"}]})
    );

    let start = browser.start("test").await;
    assert_eq!(start.status, 200);
    let cookies = start.all("set-cookie");
    assert_eq!(cookies.len(), 1);
    let value = cookies[0].strip_prefix("__Host-curvyo-oidc=").unwrap();
    let (token, attributes) = value.split_once(';').unwrap();
    assert!(is_token(token), "{token}");
    assert_eq!(
        attributes,
        " Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax"
    );
    let location = start.json()["location"].as_str().unwrap().to_owned();
    for part in [
        "code_challenge_method=S256",
        "redirect_uri=https%3A%2F%2Fcloud.test%2Fapi%2Foidc%2Fcallback",
        "response_type=code",
        "client_id=curvyo",
    ] {
        assert!(location.contains(part), "{part} in {location}");
    }
    let target = Browser::authorize(&start).await;
    let done = browser.callback(&target).await;
    assert_eq!(done.status, 303);
    assert_eq!(
        done.header("location"),
        Some("https://cloud.test/#signin=ok&provider=test")
    );
    assert_eq!(done.header("cache-control"), Some("no-store"));
    let set: Vec<&str> = done.all("set-cookie");
    assert_eq!(set.len(), 2, "{set:?}");
    assert_eq!(
        set[0],
        "__Host-curvyo-oidc=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"
    );
    let session = set[1].strip_prefix("__Host-curvyo-session=").unwrap();
    let (session_token, attributes) = session.split_once(';').unwrap();
    assert!(is_token(session_token));
    assert_eq!(
        attributes,
        " Path=/; Max-Age=2592000; Secure; HttpOnly; SameSite=Strict"
    );

    let me = browser.me().await;
    assert_eq!(
        me,
        json!({"signed_in": true, "display_name": "ada", "provider_id": "test",
               "provider": "Test test", "admin": "active"})
    );

    let accounts = cloud.data().join("accounts");
    assert_eq!(mode(&accounts), 0o700);
    for file in ["accounts.json", "sessions.json", "audit.log"] {
        assert_eq!(mode(&accounts.join(file)), 0o600, "{file}");
    }
    let sessions = std::fs::read_to_string(accounts.join("sessions.json")).unwrap();
    assert!(
        !sessions.contains(session_token),
        "only the digest is stored"
    );
    let audit = cloud.audit();
    let lines: Vec<&str> = audit.lines().collect();
    assert_eq!(lines.len(), 2, "{audit}");
    assert!(
        lines[0].contains(" event=account-created account=")
            && lines[0].ends_with(" provider=test source=127.0.0.1"),
        "{audit}"
    );
    assert!(
        lines[1].contains(" event=signin account=")
            && lines[1].ends_with(" provider=test source=127.0.0.1"),
        "{audit}"
    );

    let out = browser.post("/api/signout", "{}").await;
    assert_eq!((out.status, out.json()), (200, json!({"ok": true})));
    assert_eq!(
        out.all("set-cookie"),
        ["__Host-curvyo-session=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Strict"]
    );
    assert_eq!(browser.me().await["signed_in"], json!(false));
    assert!(
        std::fs::read_to_string(accounts.join("sessions.json"))
            .unwrap()
            .contains("\"sessions\": []")
    );
    let again = browser.post("/api/signout", "{}").await;
    assert_eq!(again.status, 200, "no session is no error");

    browser.signin("test").await;
    let audit = cloud.audit();
    assert_eq!(audit.matches("event=account-created").count(), 1, "{audit}");
    assert_eq!(audit.matches("event=signin ").count(), 2);
    assert_eq!(audit.matches("event=signout ").count(), 1);
}

/// Criterion 26: "sign out everywhere" ends the account's other sessions as well.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_out_everywhere_ends_every_session_of_the_account() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let (mut first, mut second) = (cloud.browser(), cloud.browser());
    first.signin("test").await;
    second.signin("test").await;
    assert_eq!(second.me().await["signed_in"], json!(true));
    let out = first.post("/api/signout-everywhere", "{}").await;
    assert_eq!(out.status, 200);
    assert_eq!(first.me().await["signed_in"], json!(false));
    assert_eq!(second.me().await["signed_in"], json!(false));
    assert_eq!(
        cloud.audit().matches("event=signout-everywhere ").count(),
        1
    );
}

/// Decision 7: JSON and the right `Origin`, else 403; a body that is not the one object, 400.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_csrf_rule_and_the_body_limits() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let post = |headers: Vec<(&'static str, &'static str)>, body: String| {
        let addr = cloud.addr;
        async move { http(addr, "POST", "/api/oidc/start", &headers, &body).await }
    };
    let body = r#"{"provider":"test"}"#.to_owned();
    for headers in [
        vec![("Content-Type", JSON)],
        vec![("Content-Type", JSON), ("Origin", "https://evil.test")],
        vec![("Content-Type", JSON), ("Origin", "https://cloud.test/")],
        vec![("Content-Type", JSON), ("Origin", "https://CLOUD.test")],
        vec![("Content-Type", JSON), ("Origin", "null")],
        vec![("Content-Type", "text/plain"), ("Origin", PUBLIC)],
        vec![("Origin", PUBLIC)],
    ] {
        let reply = post(headers.clone(), body.clone()).await;
        assert_eq!(
            (reply.status, reply.json()),
            (403, json!({"error": "forbidden"})),
            "{headers:?}"
        );
        assert_eq!(reply.all("set-cookie"), [] as [&str; 0]);
    }
    let ok = post(
        vec![
            ("Content-Type", "application/json; charset=utf-8"),
            ("Origin", PUBLIC),
        ],
        body.clone(),
    )
    .await;
    assert_eq!(ok.status, 200, "{}", ok.body);
    for bad in [
        r#"{"provider":"test","extra":1}"#.to_owned(),
        r#"{"provider":"nobody"}"#.to_owned(),
        r#"{"provider":7}"#.to_owned(),
        "not json".to_owned(),
        format!("{{\"provider\":\"{}\"}}", "t".repeat(2000)),
    ] {
        let reply = post(vec![("Content-Type", JSON), ("Origin", PUBLIC)], bad).await;
        assert_eq!(
            (reply.status, reply.json()),
            (400, json!({"error": "invalid"}))
        );
    }
    for path in ["/api/signout", "/api/signout-everywhere"] {
        let reply = http(cloud.addr, "POST", path, &[("Content-Type", JSON)], "{}").await;
        assert_eq!(reply.status, 403, "{path}");
    }
}

/// Criterion 24: an identity that nobody named has no account; the person gets a reference, the
/// operator the reason; with `create_on_first_login` the account is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unnamed_identity_is_refused_with_a_reference_until_accounts_are_created_at_first_sign_in()
 {
    let provider = Provider::start().await;
    provider.script(|s| s.who = Who::new("stranger-9", "eve"));
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();
    let done = browser.signin("test").await;
    let fragment = done.fragment();
    let reference = fragment
        .strip_prefix("signin=refused&provider=test&ref=")
        .unwrap()
        .to_owned();
    assert_eq!(reference.len(), 4);
    assert!(
        reference
            .bytes()
            .all(|b| b"0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(&b))
    );
    assert_eq!(
        done.all("set-cookie").len(),
        1,
        "only the transaction cookie is cleared"
    );
    assert_eq!(browser.me().await["signed_in"], json!(false));
    let audit = cloud.audit();
    assert!(
        audit.contains(&format!(" event=signin-refused provider=test source=127.0.0.1 reason=no-account ref={reference}\n")),
        "{audit}"
    );
    assert!(!audit.contains("stranger-9") && !cloud.log_text().contains("stranger-9"));
    assert!(!cloud.accounts_file().contains("stranger-9"));
    drop(cloud);

    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(0),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(0),
        )
        .unwrap();
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings).await;
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let me = browser.me().await;
    assert_eq!(
        (me["display_name"].clone(), me["admin"].clone()),
        (json!("eve"), json!("none"))
    );
}

/// Criterion 22: the e-mail filter looks only at a verified e-mail of the domain.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unverified_email_or_another_domain_never_passes_the_filter() {
    let provider = Provider::start().await;
    let entry = Entry {
        id: "test",
        provider: &provider,
        extra: "email_domain = \"Example.ORG\"\n",
    };
    let cloud = Cloud::start(&[entry], ADMIN).await;
    let mut browser = cloud.browser();
    let mut who = Who::new("subject-1", "ada");
    for (email, verified, passes) in [
        ("ada@example.org", false, false),
        ("ada@other.org", true, false),
        ("ada@sub.example.org", true, false),
        ("ada", true, false),
        ("ada@EXAMPLE.org", true, true),
    ] {
        who.email = Some(email.to_owned());
        who.email_verified = verified;
        let who = who.clone();
        provider.script(move |s| s.who = who);
        let fragment = browser.signin("test").await.fragment();
        assert_eq!(
            fragment.starts_with("signin=ok"),
            passes,
            "{email} {verified}: {fragment}"
        );
        if !passes {
            assert!(
                fragment.starts_with("signin=refused&provider=test&ref="),
                "{fragment}"
            );
        }
    }
    let audit = cloud.audit();
    assert_eq!(audit.matches("reason=email-domain").count(), 4, "{audit}");
}

/// Criterion 23: an account is (issuer, subject); two providers that say the same subject and
/// e-mail give two accounts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_providers_with_the_same_email_give_two_accounts() {
    let (one, two) = (Provider::start().await, Provider::start().await);
    for provider in [&one, &two] {
        provider.script(|s| s.who = Who::new("same-subject", "pat"));
    }
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(0),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(0),
        )
        .unwrap();
    let entries = [Entry::new("one", &one), Entry::new("two", &two)];
    let cloud = Cloud::start_with(&entries, "", settings).await;
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("one").await.fragment(),
        "signin=ok&provider=one"
    );
    assert_eq!(
        browser.signin("two").await.fragment(),
        "signin=ok&provider=two"
    );
    let file: serde_json::Value = serde_json::from_str(&cloud.accounts_file()).unwrap();
    let accounts = file["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 2);
    assert_ne!(accounts[0]["id"], accounts[1]["id"]);
    assert_ne!(accounts[0]["issuer"], accounts[1]["issuer"]);
    assert_eq!(browser.me().await["provider_id"], json!("two"));
}

/// Criterion 27 and decision 4: a replayed callback, a wrong `state`, no cookie, the provider's
/// `error`, and an `iss` that is not the issuer all end `incomplete`, each with its audit word.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_callback_that_is_not_the_one_started_does_not_complete() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();

    let start = browser.start("test").await;
    let cookie = browser.jar.get("__Host-curvyo-oidc").unwrap().clone();
    let target = Browser::authorize(&start).await;
    assert_eq!(
        browser.callback(&target).await.fragment(),
        "signin=ok&provider=test"
    );
    let replay = http(
        cloud.addr,
        "GET",
        &target,
        &[("Cookie", &format!("__Host-curvyo-oidc={cookie}"))],
        "",
    )
    .await;
    assert_eq!(
        replay.fragment(),
        "signin=incomplete&provider=",
        "a used transaction"
    );

    let start = browser.start("test").await;
    let target = Browser::authorize(&start).await;
    let wrong = target.replace("state=", "state=x");
    assert_eq!(
        browser.callback(&wrong).await.fragment(),
        "signin=incomplete&provider=test"
    );
    assert_eq!(
        browser.callback(&target).await.fragment(),
        "signin=incomplete&provider=",
        "the transaction ended with the wrong state"
    );

    let start = browser.start("test").await;
    let target = Browser::authorize(&start).await;
    browser.jar.remove("__Host-curvyo-oidc");
    assert_eq!(
        browser.callback(&target).await.fragment(),
        "signin=incomplete&provider="
    );

    provider.script(|s| s.approve = false);
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=incomplete&provider=test"
    );
    provider.script(|s| s.approve = true);

    provider.script(|s| s.iss_param = IssParam::Other("https://elsewhere.example".to_owned()));
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=incomplete&provider=test"
    );
    provider.script(|s| s.iss_param = IssParam::Issuer);
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );

    let audit = cloud.audit();
    for reason in ["no-transaction", "state", "provider-error", "issuer"] {
        assert!(
            audit.contains(&format!(
                " event=signin-failed provider={} source=127.0.0.1 reason={reason}\n",
                if reason == "no-transaction" {
                    "-"
                } else {
                    "test"
                }
            )),
            "{reason}: {audit}"
        );
    }
    assert!(cloud.accounts_file().matches("\"subject\"").count() <= 1);
}

/// Criterion 27 (RFC 9207): a provider that announces the `iss` parameter must send it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_announced_iss_parameter_is_required() {
    let provider = Provider::start().await;
    provider.script(|s| s.announce_iss = true);
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=incomplete&provider=test"
    );
    provider.script(|s| s.iss_param = IssParam::Issuer);
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
}

/// Criterion 27: 49 failures a minute are free, the 50th blocks the address for 2 s (a callback
/// meanwhile is refused as throttled, even a good one), once audited; after it the address is
/// served again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fifty_failures_then_a_two_second_block() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();
    for n in 1..=50 {
        let reply = browser.callback("/api/oidc/callback?code=x&state=y").await;
        assert_eq!(
            reply.fragment(),
            "signin=incomplete&provider=",
            "failure {n}"
        );
    }
    let blocked = browser.callback("/api/oidc/callback?code=x&state=y").await;
    let fragment = blocked.fragment();
    let wait: u64 = fragment
        .strip_prefix("signin=throttled&provider=&wait=")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=2).contains(&wait), "{fragment}");
    let start = browser.start("test").await;
    let target = Browser::authorize(&start).await;
    let good = browser.callback(&target).await.fragment();
    assert!(
        good.starts_with("signin=throttled"),
        "a good callback is refused too: {good}"
    );
    let audit = cloud.audit();
    assert_eq!(
        audit
            .matches("event=signin-throttled source=127.0.0.1 reason=callbacks")
            .count(),
        1,
        "{audit}"
    );
    assert_eq!(audit.matches("event=signin-failed").count(), 50);
    let log = cloud.log_text();
    assert!(
        log.contains(
            "sign-in attempts limited for one address; its failures are in accounts/audit.log"
        ),
        "{log}"
    );
    assert!(
        !log.lines()
            .any(|l| l.contains("limited") && l.contains("127.0.0.1")),
        "no address on the console"
    );

    tokio::time::sleep(Duration::from_millis(2300)).await;
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
}

/// Criterion 27: 30 starts a minute per address; the 31st answers 429 with the wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn thirty_starts_a_minute() {
    let provider = Provider::start().await;
    let cloud = cloud_with(&provider, ADMIN).await;
    let mut browser = cloud.browser();
    for n in 1..=30 {
        assert_eq!(browser.start("test").await.status, 200, "start {n}");
    }
    let reply = browser.start("test").await;
    assert_eq!(reply.status, 429);
    let body = reply.json();
    let wait = body["wait"].as_u64().unwrap();
    assert!((1..=60).contains(&wait));
    assert_eq!(body["outcome"], json!("throttled"));
    assert_eq!(reply.header("retry-after"), Some(wait.to_string().as_str()));
    assert_eq!(reply.all("set-cookie"), [] as [&str; 0]);
    assert_eq!(
        cloud
            .audit()
            .matches("event=signin-throttled source=127.0.0.1 reason=starts")
            .count(),
        1
    );
}

/// Criterion 39: no token, code, state, nonce, verifier, session or secret is in the data
/// directory or the log, and no claim but the account's own subject and name is in the files.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_secret_is_written_anywhere() {
    let provider = Provider::start().await;
    let mut who = Who::new("subject-1", "ada-lovelace");
    who.groups = vec!["curvyo-staff".to_owned()];
    provider.script(move |s| s.who = who);
    let entry = Entry {
        id: "test",
        provider: &provider,
        extra: "group_claim = \"groups\"\n",
    };
    let cloud = Cloud::start(&[entry], ADMIN).await;
    let mut browser = cloud.browser();
    let mut seen = vec![CLIENT_SECRET.to_owned()];
    // A good sign-in, a replay, a wrong state and a refusal, all of them leave nothing behind.
    let start = browser.start("test").await;
    seen.push(browser.jar.get("__Host-curvyo-oidc").unwrap().clone());
    let target = Browser::authorize(&start).await;
    browser.callback(&target).await;
    seen.push(browser.jar.get("__Host-curvyo-session").unwrap().clone());
    browser.callback(&target).await;
    let start = browser.start("test").await;
    seen.push(browser.jar.get("__Host-curvyo-oidc").unwrap().clone());
    let target = Browser::authorize(&start).await;
    browser.callback(&target.replace("state=", "state=x")).await;
    provider.script(|s| s.who = Who::new("stranger-2", "mallory"));
    browser.signin("test").await;
    seen.extend(provider.secrets());
    assert!(seen.len() > 12);
    let everything = cloud.everything();
    for secret in &seen {
        assert_ne!(secret.as_str(), "");
        assert!(!everything.contains(secret.as_str()), "found {secret}");
    }
    for claim in [
        "ada-lovelace@example.org",
        "mallory@example.org",
        "curvyo-staff",
        "stranger-2",
        "mallory",
    ] {
        assert!(!everything.contains(claim), "found claim {claim}");
    }
    let audit_and_log = format!("{}{}", cloud.audit(), cloud.log_text());
    assert!(!audit_and_log.contains("subject-1") && !audit_and_log.contains("ada-lovelace"));
}
