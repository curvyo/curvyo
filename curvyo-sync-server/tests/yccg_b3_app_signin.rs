//! Plan task B3.1, criterion 40 (a to c, f): a desktop's sign-in over raw HTTP against the test
//! provider: the start, the redirect to `127.0.0.1`, the redeem, the bearer routes, the app
//! session, and that no code, verifier, state or token is in any log or file.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use serde_json::json;
use support::app_client::{App, bearer, now, redeem, redeem_body};
use support::oidc_cloud::{Cloud, Entry, JSON, PUBLIC, http};
use support::oidc_provider::{Provider, Who};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

fn settings(create: bool) -> InstanceSettings {
    InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(0),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(create),
            UnixTime(0),
        )
        .unwrap()
}

async fn cloud(create: bool) -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings(create)).await;
    (provider, cloud)
}

/// The start's query is exactly the four keys, else the app's bug: 400 `invalid`; without `app`
/// it is the wrong method; with an `Authorization` header it is the 404 of any other path.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_start_reads_exactly_four_keys() {
    let (_provider, cloud) = cloud(true).await;
    let app = App::new(1);
    let good = app.start_path("test");
    let (state, challenge) = (app.state.to_text(), app.challenge().to_text());
    for bad in [
        good.replace("provider=test", "provider=nope"),
        good.replace("app=41001", "app=1023"),
        good.replace("app=41001", "app=65536"),
        good.replace("app=41001", "app=041001"),
        format!("{good}&extra=1"),
        format!("{good}&app=41002"),
        good.replace(&format!("&state={state}"), ""),
        good.replace(&challenge, &challenge[..42]),
        good.replace("provider=test", "provider=%74est"),
    ] {
        let reply = http(cloud.addr, "GET", &bad, &[], "").await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (400, r#"{"error":"invalid"}"#),
            "{bad}"
        );
        assert_eq!(reply.all("set-cookie"), [] as [&str; 0]);
    }
    let no_app = http(cloud.addr, "GET", "/api/oidc/start?provider=test", &[], "").await;
    assert_eq!(no_app.status, 404);
    let with_header = http(
        cloud.addr,
        "GET",
        &good,
        &[("Authorization", "Bearer x")],
        "",
    )
    .await;
    assert_eq!(with_header.status, 404);
    // Not under the CSRF rule: no `Origin`, no content type, and it starts.
    let ok = http(cloud.addr, "GET", &good, &[], "").await;
    assert_eq!(ok.status, 303);
    assert_eq!(ok.header("cache-control"), Some("no-store"));
    let location = ok.header("location").unwrap();
    for part in [
        "code_challenge_method=S256",
        "response_type=code",
        "client_id=curvyo",
    ] {
        assert!(location.contains(part), "{part} in {location}");
    }
    assert!(!location.contains(&state) && !location.contains(&challenge));
    let cookies = ok.all("set-cookie");
    assert_eq!(cookies.len(), 1);
    assert!(
        cookies[0].starts_with("__Host-curvyo-oidc=") && cookies[0].ends_with("; SameSite=Lax"),
        "{cookies:?}"
    );
}

/// Criterion 40 b, c: the redirect carries the code and the app's state; no cookie of a session
/// is set; the code redeems once for a bearer token of an app session that is never admin.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_desktop_signs_in_and_its_session_is_an_app_session_that_is_never_admin() {
    let (_provider, cloud) = cloud(true).await;
    let app = App::new(2);
    let mut browser = cloud.browser();
    let back = app.through(&mut browser, "test").await;
    assert_eq!(back.status, 303);
    assert_eq!(back.header("cache-control"), Some("no-store"));
    assert_eq!(
        back.all("set-cookie"),
        ["__Host-curvyo-oidc=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"]
    );
    let query = app.loopback(&back);
    assert_eq!(query.len(), 4, "{query:?}");
    assert_eq!(query["provider"], "test");
    let code = app.code(&back);
    assert_eq!(code.len(), 43);

    // A wrong verifier uses the code up; the right one is then too late.
    let wrong = redeem(&cloud, &code, &app.state.to_text()).await;
    assert_eq!(
        (wrong.status, wrong.body.as_str()),
        (400, r#"{"error":"invalid"}"#)
    );
    let late = redeem(&cloud, &code, &app.verifier.to_text()).await;
    assert_eq!(
        (late.status, late.body.as_str()),
        (400, r#"{"error":"invalid"}"#)
    );

    // A second sign-in, redeemed right, once.
    let app = App::new(3);
    let back = app.through(&mut browser, "test").await;
    let code = app.code(&back);
    let ok = redeem(&cloud, &code, &app.verifier.to_text()).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.header("cache-control"), Some("no-store"));
    assert_eq!(ok.all("set-cookie"), [] as [&str; 0]);
    let body = ok.json();
    assert_eq!(body.as_object().unwrap().len(), 1);
    let token = body["token"].as_str().unwrap().to_owned();
    let again = redeem(&cloud, &code, &app.verifier.to_text()).await;
    assert_eq!(again.status, 400);

    // `subject-1` is a named admin; its desktop session still has no admin rights.
    let me = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(me.status, 200, "{}", me.body);
    assert_eq!(
        me.json(),
        json!({"signed_in": true, "display_name": "ada", "provider_id": "test",
               "provider": "Test test", "admin": "none"})
    );
    // The browser's own sign-in beside it is admin: the two are different sessions.
    let mut named = cloud.browser();
    named.signin("test").await;
    assert_eq!(named.me().await["admin"], "active");

    // Each token only through its own channel.
    let cookie = format!("__Host-curvyo-session={token}");
    let as_cookie = http(cloud.addr, "GET", "/api/me", &[("Cookie", &cookie)], "").await;
    assert_eq!(as_cookie.json()["signed_in"], false);
    let browser_token = named.jar["__Host-curvyo-session"].clone();
    let as_bearer = bearer(&cloud, "GET", "/api/me", &browser_token, "").await;
    assert_eq!(
        (as_bearer.status, as_bearer.body.as_str()),
        (401, r#"{"error":"signed-out"}"#)
    );

    // The file knows the kind, never the token.
    let file = std::fs::read_to_string(cloud.data().join("accounts/sessions.json")).unwrap();
    assert!(file.contains("\"kind\": \"app\"") && file.contains("\"kind\": \"browser\""));
    assert!(!file.contains(&token));
}

/// The desktop sign-in never ends the session of the browser whose cookie the system browser
/// may carry (ADR k68q note b3).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_desktop_sign_in_leaves_the_browsers_session_alone() {
    let (_provider, cloud) = cloud(true).await;
    let mut browser = cloud.browser();
    browser.signin("test").await;
    let before = browser.jar["__Host-curvyo-session"].clone();
    let app = App::new(4);
    let back = app.through(&mut browser, "test").await;
    app.code(&back);
    assert_eq!(browser.jar["__Host-curvyo-session"], before);
    assert_eq!(browser.me().await["signed_in"], true);
}

/// How a desktop sign-in that did not work ends: the same words as the browser's, on the
/// loopback address, with the app's state.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_desktop_sign_in_is_told_to_the_app_in_our_words() {
    let (provider, cloud) = cloud(false).await;
    // A person with no account and no automatic creation: refused with a reference.
    provider.script(|s| s.who = Who::new("stranger", "sam"));
    let app = App::new(5);
    let mut browser = cloud.browser();
    let back = app.through(&mut browser, "test").await;
    let query = app.loopback(&back);
    assert_eq!(query["outcome"], "refused");
    assert_eq!(query["ref"].len(), 4);
    assert!(!query.contains_key("code"));
    assert_eq!(query["state"], app.state.to_text());

    // The provider answers the redirect with an error.
    let start = browser.send("GET", &app.start_path("test"), &[], "").await;
    assert_eq!(start.status, 303);
    let back = browser
        .callback("/api/oidc/callback?error=access_denied&state=x")
        .await;
    assert_eq!(app.loopback(&back)["outcome"], "incomplete");

    // The provider is down: the start itself goes to the loopback address.
    let mut provider = provider;
    provider.stop().await;
    let down = http(cloud.addr, "GET", &App::new(6).start_path("test"), &[], "").await;
    assert_eq!(down.status, 303);
    let down_query = App::new(6).loopback(&down);
    assert_eq!(down_query["outcome"], "unreachable");
    assert_eq!(down_query["provider"], "test");

    // A callback with no transaction cannot know the app: the browser's own words.
    let lost = http(
        cloud.addr,
        "GET",
        "/api/oidc/callback?code=x&state=y",
        &[],
        "",
    )
    .await;
    assert_eq!(lost.status, 303);
    assert!(
        lost.header("location")
            .unwrap()
            .starts_with("https://cloud.test/#signin=incomplete")
    );
}

/// Decision 9: more than 30 starts in a minute from one address end at the loopback address with
/// `throttled` and the wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn too_many_starts_are_told_to_the_app() {
    let (_provider, cloud) = cloud(true).await;
    let app = App::new(7);
    let mut last = None;
    for _ in 0..40 {
        let reply = http(cloud.addr, "GET", &app.start_path("test"), &[], "").await;
        assert_eq!(reply.status, 303);
        last = Some(reply);
    }
    let query = app.loopback(&last.unwrap());
    assert_eq!(query["outcome"], "throttled");
    assert!(query["wait"].parse::<u64>().unwrap() > 0);
}

/// Every failure of a redeem is the one 400; the CSRF rule is JSON and no `Origin`; a bearer on
/// the redeem is the 404; failures count against the address and end in 429.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_redeem_has_one_failure_answer_and_a_throttle() {
    let (_provider, cloud) = cloud(true).await;
    let app = App::new(8);
    let code = app.code(&app.through(&mut cloud.browser(), "test").await);
    let verifier = app.verifier.to_text();
    let short = &code[..42];
    for body in [
        String::new(),
        "{}".to_owned(),
        "[]".to_owned(),
        format!("{{\"code\":\"{code}\"}}"),
        format!("{{\"code\":\"{code}\",\"verifier\":\"{verifier}\",\"x\":1}}"),
        format!("{{\"code\":1,\"verifier\":\"{verifier}\"}}"),
        format!("{{\"code\":\"{short}\",\"verifier\":\"{verifier}\"}}"),
        format!(
            "{{\"code\":\"{code}\",\"verifier\":\"{}\"}}",
            &verifier[..42]
        ),
        format!(
            "{{\"code\":\"{}\",\"verifier\":\"{verifier}\"}}",
            "A".repeat(43)
        ),
    ] {
        let reply = redeem_body(&cloud, &body).await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (400, r#"{"error":"invalid"}"#),
            "{body}"
        );
    }
    // A code that reaches the task is used up whatever follows; these cases are on a fresh one.
    let code = app.code(&app.through(&mut cloud.browser(), "test").await);
    let real = format!("{{\"code\":\"{code}\",\"verifier\":\"{verifier}\"}}");
    for (headers, status) in [
        (vec![("Content-Type", JSON), ("Origin", PUBLIC)], 403),
        (vec![("Content-Type", "text/plain")], 403),
        (vec![], 403),
        (
            vec![("Content-Type", JSON), ("Authorization", "Bearer x")],
            404,
        ),
        (
            vec![
                ("Content-Type", JSON),
                ("Cookie", "__Host-curvyo-session=zz"),
            ],
            200,
        ),
    ] {
        let reply = http(cloud.addr, "POST", "/api/oidc/redeem", &headers, &real).await;
        assert_eq!(reply.status, status, "{headers:?}");
        if status == 200 {
            assert!(reply.json()["token"].is_string());
        }
    }
    // 50 failures fill the window; the next is blocked with the wait.
    let mut blocked = None;
    for n in 0..60 {
        let reply = redeem(&cloud, &"B".repeat(43), &verifier).await;
        if reply.status == 429 {
            blocked = Some((n, reply));
            break;
        }
        assert_eq!(reply.status, 400);
    }
    let (n, reply) = blocked.expect("the source is blocked");
    assert!((40..=55).contains(&n), "blocked after {n}");
    assert_eq!(reply.json()["outcome"], "throttled");
    assert!(reply.header("retry-after").is_some());
    let audit = cloud.audit();
    assert!(
        audit.contains(" event=signin-failed provider=- source=127.0.0.1 reason=code"),
        "{audit}"
    );
    assert!(audit.contains(" event=signin-throttled source=127.0.0.1 reason=callbacks"));
}

/// The bearer routes and their CSRF rule; every other path with `Authorization` is the one 404.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bearer_is_read_on_its_seven_routes_and_nowhere_else() {
    let (_provider, cloud) = cloud(true).await;
    let token = App::new(9).sign_in(&cloud, "test").await;

    let account = bearer(&cloud, "GET", "/api/account", &token, "").await;
    assert_eq!(account.status, 200, "{}", account.body);
    let ticket = bearer(&cloud, "POST", "/api/ticket", &token, "{}").await;
    assert_eq!(ticket.status, 200, "{}", ticket.body);
    assert_eq!(ticket.json()["expires_in"], 60);

    // CSRF for a bearer: JSON and no Origin.
    let auth = format!("Bearer {token}");
    for (headers, status) in [
        (
            vec![
                ("Authorization", auth.as_str()),
                ("Content-Type", JSON),
                ("Origin", PUBLIC),
            ],
            403,
        ),
        (vec![("Authorization", auth.as_str())], 403),
        (
            vec![
                ("Authorization", auth.as_str()),
                ("Content-Type", "text/plain"),
            ],
            403,
        ),
        (
            vec![
                ("Authorization", auth.to_lowercase().as_str()),
                ("Content-Type", JSON),
            ],
            401,
        ),
    ] {
        let reply = http(cloud.addr, "POST", "/api/ticket", &headers, "{}").await;
        assert_eq!(reply.status, status, "{headers:?}");
    }
    let upper = format!("BEARER {token}");
    let ok = http(
        cloud.addr,
        "POST",
        "/api/ticket",
        &[("Authorization", &upper), ("Content-Type", JSON)],
        "{}",
    )
    .await;
    assert_eq!(ok.status, 200, "the scheme is case-insensitive");

    // A malformed credential is 401 and the cookie is not read.
    let browser_cookie = {
        let mut b = cloud.browser();
        b.signin("test").await;
        format!("__Host-curvyo-session={}", b.jar["__Host-curvyo-session"])
    };
    for value in [
        "Bearer",
        "Bearer short",
        "Basic abc",
        &format!("Bearer  {token}"),
        &format!("Bearer {token}x"),
    ] {
        let reply = http(
            cloud.addr,
            "GET",
            "/api/me",
            &[("Authorization", value), ("Cookie", &browser_cookie)],
            "",
        )
        .await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (401, r#"{"error":"signed-out"}"#),
            "{value}"
        );
    }

    // Every other path or method with the header: the 404 of an unknown path.
    for (method, path) in [
        ("GET", "/api/admin/overview"),
        ("POST", "/api/admin/settings"),
        ("POST", "/api/account/delete"),
        ("POST", "/api/oidc/start"),
        ("GET", "/api/oidc/callback"),
        ("POST", "/api/oidc/redeem"),
        ("GET", "/api/nothing"),
        ("POST", "/api/me"),
        ("GET", "/api/signout"),
        ("DELETE", "/api/sessions"),
    ] {
        let reply = bearer(&cloud, method, path, &token, "{}").await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (404, r#"{"error":"not-found"}"#),
            "{method} {path}"
        );
    }

    // Sign out ends the session; no cookie is sent for a bearer.
    let out = bearer(&cloud, "POST", "/api/signout", &token, "{}").await;
    assert_eq!((out.status, out.body.as_str()), (200, r#"{"ok":true}"#));
    assert_eq!(out.all("set-cookie"), [] as [&str; 0]);
    let gone = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(
        (gone.status, gone.body.as_str()),
        (401, r#"{"error":"signed-out"}"#)
    );
    let ticket = bearer(&cloud, "POST", "/api/ticket", &token, "{}").await;
    assert_eq!(ticket.status, 401);
}

/// The app session lives as long as the file: a restart keeps it and it has no admin rights.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_app_session_survives_a_restart_without_admin_rights() {
    let (_provider, mut cloud) = cloud(true).await;
    let token = App::new(10).sign_in(&cloud, "test").await;
    cloud.stop().await;
    cloud.boot().await;
    let me = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(me.status, 200, "{}", me.body);
    assert_eq!(me.json()["admin"], "none");
    let sessions = std::fs::read_to_string(cloud.data().join("accounts/sessions.json")).unwrap();
    assert!(sessions.contains("\"admin_until\": null"));
    assert!(now().0 > 0);
}

/// Criterion 40 b: neither the code, the verifier, the app's state, the challenge, the token nor
/// the hash of any of them is in the server's log, the audit log or the data directory.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_code_verifier_state_or_token_is_in_any_log_or_file() {
    let (provider, mut cloud) = cloud(true).await;
    let app = App::new(11);
    let mut browser = cloud.browser();
    let back = app.through(&mut browser, "test").await;
    let code = app.code(&back);
    let reply = redeem(&cloud, &code, &app.verifier.to_text()).await;
    let token = reply.json()["token"].as_str().unwrap().to_owned();
    for path in ["/api/me", "/api/sessions", "/api/account"] {
        assert_eq!(bearer(&cloud, "GET", path, &token, "").await.status, 200);
    }
    let ticket = bearer(&cloud, "POST", "/api/ticket", &token, "{}")
        .await
        .json();
    let rows = bearer(&cloud, "GET", "/api/sessions", &token, "")
        .await
        .json();
    let id = rows["sessions"][0]["id"].as_str().unwrap().to_owned();
    let revoke = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &format!("{{\"id\":\"{id}\"}}"),
    )
    .await;
    assert_eq!(revoke.status, 200);
    let wrong = redeem(&cloud, &code, &app.verifier.to_text()).await;
    assert_eq!(wrong.status, 400);
    cloud.stop().await;
    cloud.boot().await;

    let mut secrets = vec![
        code,
        app.verifier.to_text(),
        app.state.to_text(),
        app.challenge().to_text(),
        token.clone(),
        ticket["ticket"].as_str().unwrap().to_owned(),
    ];
    for text in secrets.clone() {
        if let Some(secret) = curvyo_account_core::Secret::from_text(&text) {
            secrets.push(secret.hash().to_string());
            secrets.push(secret.to_text().to_lowercase());
        }
    }
    // The revoked session is gone from `sessions.json`, so its hash is nowhere either.
    let all = cloud.everything();
    for secret in &secrets {
        assert!(!all.contains(secret.as_str()), "found {secret}");
    }
    let log = cloud.log_text();
    let audit = cloud.audit();
    for secret in &secrets {
        assert!(
            !log.contains(secret.as_str()) && !audit.contains(secret.as_str()),
            "{secret}"
        );
    }
    assert!(audit.contains(" event=signin account="), "{audit}");
    assert!(
        audit.contains(" provider=test source=127.0.0.1 kind=app"),
        "{audit}"
    );
    assert!(audit.contains(" event=session-revoked account="));
    assert!(audit.contains(" kind=app"));
    // The provider saw its own secrets and none of the app's.
    for secret in provider.secrets() {
        assert_ne!(secret, app.verifier.to_text());
        assert_ne!(secret, app.state.to_text());
    }
}
