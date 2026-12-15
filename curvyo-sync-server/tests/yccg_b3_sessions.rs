//! Plan task B3.3, criterion 40 point f: `GET /api/sessions` and `POST /api/sessions/revoke` for
//! a cookie and for a bearer token: what a row shows, whose sessions it lists, how a revoked
//! session is refused, and the audit lines.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use serde_json::{Value, json};
use support::app_client::{App, bearer};
use support::oidc_cloud::{Cloud, Entry, JSON, PUBLIC, http};
use support::oidc_provider::{Provider, Who};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

async fn cloud() -> (Provider, Cloud) {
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
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings).await;
    (provider, cloud)
}

fn rows(reply: &support::oidc_cloud::Reply) -> Vec<Value> {
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body.as_object().unwrap().len(), 1);
    body["sessions"].as_array().unwrap().clone()
}

fn revoke_body(id: &str) -> String {
    format!("{{\"id\":\"{id}\"}}")
}

/// A row is the opaque id, the kind, two times and the mark; both channels list the same.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_browser_and_a_desktop_list_the_same_sessions_newest_first() {
    let (_provider, cloud) = cloud().await;
    let mut browser = cloud.browser();
    browser.signin("test").await;
    let token = App::new(20).sign_in(&cloud, "test").await;

    let from_browser = rows(&browser.send("GET", "/api/sessions", &[], "").await);
    let from_app = rows(&bearer(&cloud, "GET", "/api/sessions", &token, "").await);
    assert_eq!(from_browser.len(), 2);
    for row in &from_browser {
        let keys: Vec<&str> = row
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["created", "current", "id", "kind", "last_use"]);
        let id = row["id"].as_str().unwrap();
        assert!(
            id.len() == 16
                && id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(
            row["last_use"].as_u64().unwrap() % 3_600,
            0,
            "rounded to the hour"
        );
        assert!(row["created"].as_u64().unwrap() >= row["last_use"].as_u64().unwrap() / 2);
    }
    // Newest first (two sessions of the same second are in no stated order).
    assert!(from_browser[0]["created"].as_u64() >= from_browser[1]["created"].as_u64());
    // The same rows; only the mark differs, and it is on the caller's own.
    let strip = |rows: &[Value]| -> Vec<(Value, Value)> {
        rows.iter()
            .map(|r| (r["id"].clone(), r["kind"].clone()))
            .collect()
    };
    assert_eq!(strip(&from_browser), strip(&from_app));
    let current = |rows: &[Value]| -> Vec<Value> {
        rows.iter()
            .filter(|r| r["current"] == true)
            .map(|r| r["kind"].clone())
            .collect()
    };
    assert_eq!(current(&from_browser), [json!("browser")]);
    assert_eq!(current(&from_app), [json!("app")]);
    // The id is a prefix of the stored hash and nothing more of it is sent.
    let file = std::fs::read_to_string(cloud.data().join("accounts/sessions.json")).unwrap();
    for row in &from_app {
        assert!(file.contains(&format!("\"hash\": \"{}", row["id"].as_str().unwrap())));
    }
    let text = bearer(&cloud, "GET", "/api/sessions", &token, "")
        .await
        .body;
    assert!(!text.contains("127.0.0.1") && !text.to_lowercase().contains("agent"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_session_the_list_and_the_revoke_are_401() {
    let (_provider, cloud) = cloud().await;
    let list = http(cloud.addr, "GET", "/api/sessions", &[], "").await;
    assert_eq!(
        (list.status, list.body.as_str()),
        (401, r#"{"error":"signed-out"}"#)
    );
    let revoke = http(
        cloud.addr,
        "POST",
        "/api/sessions/revoke",
        &[("Content-Type", JSON), ("Origin", PUBLIC)],
        &revoke_body("0123456789abcdef"),
    )
    .await;
    assert_eq!(revoke.status, 401);
    let bad = bearer(&cloud, "GET", "/api/sessions", &"A".repeat(43), "").await;
    assert_eq!(bad.status, 401);
}

/// Revoking another session ends it at once; a revoked app session is refused on its next call;
/// revoking the caller's own is a sign-out; the CSRF rule and the body are exact.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_is_revoked_from_the_other_channel_and_is_refused_at_once() {
    let (_provider, cloud) = cloud().await;
    let mut browser = cloud.browser();
    browser.signin("test").await;
    let token = App::new(21).sign_in(&cloud, "test").await;
    let list = rows(&browser.send("GET", "/api/sessions", &[], "").await);
    let id_of = |kind: &str| {
        list.iter().find(|r| r["kind"] == kind).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (app_id, browser_id) = (id_of("app"), id_of("browser"));

    // The CSRF rule of the page (JSON and Origin) and a body of exactly `{"id"}`.
    let no_origin = browser
        .send(
            "POST",
            "/api/sessions/revoke",
            &[("Content-Type", JSON)],
            &revoke_body(&app_id),
        )
        .await;
    assert_eq!(no_origin.status, 403);
    for body in ["", "{}", "[]", "{\"id\":1}", "{\"id\":\"x\",\"y\":1}"] {
        let reply = browser.post("/api/sessions/revoke", body).await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (400, r#"{"error":"invalid"}"#),
            "{body}"
        );
    }
    for id in ["", "0000000000000000", "ABCDEF0123456789", &app_id[..15]] {
        let reply = browser.post("/api/sessions/revoke", &revoke_body(id)).await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (400, r#"{"error":"unknown"}"#),
            "{id}"
        );
    }
    assert_eq!(
        rows(&browser.send("GET", "/api/sessions", &[], "").await).len(),
        2
    );

    let done = browser
        .post("/api/sessions/revoke", &revoke_body(&app_id))
        .await;
    assert_eq!(
        (done.status, done.json()),
        (200, json!({"ok": true, "current": false}))
    );
    assert_eq!(done.all("set-cookie"), [] as [&str; 0]);
    let refused = bearer(&cloud, "GET", "/api/me", &token, "").await;
    assert_eq!(
        (refused.status, refused.body.as_str()),
        (401, r#"{"error":"signed-out"}"#)
    );
    assert_eq!(
        rows(&browser.send("GET", "/api/sessions", &[], "").await).len(),
        1
    );

    // The caller's own session: the answer says so, a browser gets its cookie cleared.
    let own = browser
        .post("/api/sessions/revoke", &revoke_body(&browser_id))
        .await;
    assert_eq!(
        (own.status, own.json()),
        (200, json!({"ok": true, "current": true}))
    );
    assert_eq!(
        own.all("set-cookie"),
        ["__Host-curvyo-session=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Strict"]
    );
    assert_eq!(browser.me().await["signed_in"], false);

    // A desktop revokes the browser's session and its own.
    let mut browser = cloud.browser();
    browser.signin("test").await;
    let token = App::new(22).sign_in(&cloud, "test").await;
    let list = rows(&bearer(&cloud, "GET", "/api/sessions", &token, "").await);
    assert_eq!(list.len(), 2);
    let browser_id = list.iter().find(|r| r["kind"] == "browser").unwrap()["id"]
        .as_str()
        .unwrap();
    let app_id = list.iter().find(|r| r["kind"] == "app").unwrap()["id"]
        .as_str()
        .unwrap();
    let reply = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &revoke_body(browser_id),
    )
    .await;
    assert_eq!(
        (reply.status, reply.json()),
        (200, json!({"ok": true, "current": false}))
    );
    assert_eq!(browser.me().await["signed_in"], false);
    // A bearer request that carries an `Origin` is refused by the CSRF rule.
    let auth = format!("Bearer {token}");
    let with_origin = http(
        cloud.addr,
        "POST",
        "/api/sessions/revoke",
        &[
            ("Authorization", &auth),
            ("Content-Type", JSON),
            ("Origin", PUBLIC),
        ],
        &revoke_body(app_id),
    )
    .await;
    assert_eq!(with_origin.status, 403);
    let own = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &revoke_body(app_id),
    )
    .await;
    assert_eq!(
        (own.status, own.json()),
        (200, json!({"ok": true, "current": true}))
    );
    assert_eq!(own.all("set-cookie"), [] as [&str; 0]);
    assert_eq!(
        bearer(&cloud, "GET", "/api/sessions", &token, "")
            .await
            .status,
        401
    );

    let audit = cloud.audit();
    assert!(audit.contains(" event=session-revoked account="), "{audit}");
    assert!(
        audit
            .lines()
            .any(|l| l.ends_with(" source=127.0.0.1 kind=app") && l.contains("session-revoked"))
    );
    assert!(audit.lines().any(|l| l.ends_with(" source=127.0.0.1 kind=browser") && l.contains("session-revoked")));
}

/// Only the caller's own account's sessions are listed and reachable by an id.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_accounts_session_is_neither_listed_nor_revocable() {
    let (provider, cloud) = cloud().await;
    let mut ada = cloud.browser();
    ada.signin("test").await;
    let ada_rows = rows(&ada.send("GET", "/api/sessions", &[], "").await);
    provider.script(|s| s.who = Who::new("sub-2", "bob"));
    let token = App::new(23).sign_in(&cloud, "test").await;
    let bob_rows = rows(&bearer(&cloud, "GET", "/api/sessions", &token, "").await);
    assert_eq!(bob_rows.len(), 1);
    assert_ne!(bob_rows[0]["id"], ada_rows[0]["id"]);
    let ada_id = ada_rows[0]["id"].as_str().unwrap();
    let reply = bearer(
        &cloud,
        "POST",
        "/api/sessions/revoke",
        &token,
        &revoke_body(ada_id),
    )
    .await;
    assert_eq!(
        (reply.status, reply.body.as_str()),
        (400, r#"{"error":"unknown"}"#)
    );
    assert_eq!(ada.me().await["signed_in"], true);
}

/// Login off: the two routes are as unknown as any path.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_login_off_the_session_routes_are_unknown() {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(
        &[Entry::new("test", &provider)],
        ADMIN,
        InstanceSettings::default(),
    )
    .await;
    for (method, path) in [
        ("GET", "/api/sessions"),
        ("POST", "/api/sessions/revoke"),
        ("POST", "/api/oidc/redeem"),
        ("GET", "/api/oidc/start"),
    ] {
        let reply = http(cloud.addr, method, path, &[("Content-Type", JSON)], "{}").await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (404, r#"{"error":"not-found"}"#),
            "{path}"
        );
    }
}
