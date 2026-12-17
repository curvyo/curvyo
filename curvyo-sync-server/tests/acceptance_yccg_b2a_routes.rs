//! Plan tasks B2.2 and B2.3 (b2a), criteria 21, 29, 34, 37: `POST /api/ticket`, `GET /api/account`,
//! the `admin` word of `/api/me`, the operator's switch to `required` with its grace, and disable,
//! enable and quota of an account, over raw HTTP and the admin socket of a real server.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use serde_json::json;
use support::admin_cli::{command, json as admin_json, line};
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, http};
use support::oidc_provider::{Provider, Who};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

fn now() -> UnixTime {
    UnixTime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
}

fn settings(login: Login) -> InstanceSettings {
    InstanceSettings::default()
        .set(SettingKey::Login, SettingValue::Login(login), now())
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            now(),
        )
        .unwrap()
}

async fn cloud(login: Login) -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings(login)).await;
    (provider, cloud)
}

async fn signed_in(cloud: &Cloud) -> Browser {
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

/// The ticket route: only a session, only the CSRF rule, only the body `{}`; the answer's shape.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ticket_is_for_a_session_under_the_csrf_rule_and_an_empty_body() {
    let (_provider, cloud) = cloud(Login::Required).await;
    let mut out = cloud.browser();
    let reply = out.post("/api/ticket", "{}").await;
    assert_eq!(
        (reply.status, reply.json()),
        (401, json!({"error": "signed-out"}))
    );
    let mut browser = signed_in(&cloud).await;
    // The CSRF rule of b1: a JSON media type and the https origin of the public URL.
    for headers in [
        vec![("Content-Type", JSON)],
        vec![("Content-Type", JSON), ("Origin", "https://evil.test")],
        vec![("Content-Type", "text/plain"), ("Origin", PUBLIC)],
        vec![("Origin", PUBLIC)],
    ] {
        let reply = browser.send("POST", "/api/ticket", &headers, "{}").await;
        assert_eq!(
            (reply.status, reply.json()),
            (403, json!({"error": "forbidden"}))
        );
    }
    for body in ["", "[]", "{\"x\":1}", "null", "1", "{\"a\":{}}"] {
        let reply = browser.post("/api/ticket", body).await;
        assert_eq!(reply.status, 400, "{body}");
    }
    let big = format!("{{\"x\":\"{}\"}}", "a".repeat(2_000));
    assert_eq!(browser.post("/api/ticket", &big).await.status, 400);
    let reply = browser.send("GET", "/api/ticket", &[], "").await;
    assert_eq!(
        (reply.status, reply.json()),
        (404, json!({"error": "not-found"}))
    );

    let reply = browser.post("/api/ticket", "{}").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    let body = reply.json();
    let ticket = body["ticket"].as_str().unwrap();
    assert_eq!(ticket.len(), 43);
    assert!(
        ticket
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    );
    let account = body["account"].as_str().unwrap();
    assert_eq!(account.len(), 32);
    assert!(account.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(body["expires_in"], 60);
    assert_eq!(body.as_object().unwrap().len(), 3, "{body}");
    let second = browser.post("/api/ticket", "{}").await.json();
    assert_ne!(second["ticket"], body["ticket"], "a new draw each time");
    assert_eq!(second["account"], body["account"]);
}

/// No ticket, session token or cookie value reaches the log, the audit log or the data
/// directory; the ticket's hash is not on disk either (it lives in memory).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_ticket_or_token_is_in_the_log_the_audit_log_or_the_data_directory() {
    let (_provider, cloud) = cloud(Login::Required).await;
    let mut browser = signed_in(&cloud).await;
    let cookie = browser.jar.values().cloned().collect::<Vec<_>>();
    let mut secrets = cookie;
    for _ in 0..3 {
        let body = browser.post("/api/ticket", "{}").await.json();
        let text = body["ticket"].as_str().unwrap().to_owned();
        let bytes = curvyo_account_core::Secret::from_text(&text).unwrap();
        secrets.push(bytes.hash().to_string());
        secrets.push(text);
    }
    let all = cloud.everything();
    for secret in &secrets {
        assert!(!all.contains(secret.as_str()), "found {secret}");
    }
    assert!(
        !cloud.audit().contains("ticket"),
        "no audit line per ticket"
    );
}

/// Login off: the ticket and account routes are as unknown as any other path.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_login_off_there_is_no_ticket_and_no_account_route() {
    let (_provider, cloud) = cloud(Login::Off).await;
    let mut browser = cloud.browser();
    for (method, path) in [("POST", "/api/ticket"), ("GET", "/api/account")] {
        let reply = http(
            cloud.addr,
            method,
            path,
            &[("Content-Type", JSON), ("Origin", PUBLIC)],
            "{}",
        )
        .await;
        assert_eq!(
            (reply.status, reply.json()),
            (404, json!({"error": "not-found"}))
        );
    }
    assert_eq!(browser.post("/api/ticket", "{}").await.status, 404);
}

/// `GET /api/account`: signed out 401, signed in the rooms, bytes and group room (none yet).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_account_route_counts_rooms_and_names_the_group() {
    let (_provider, cloud) = cloud(Login::Optional).await;
    let mut out = cloud.browser();
    let reply = out.send("GET", "/api/account", &[], "").await;
    assert_eq!(
        (reply.status, reply.json()),
        (401, json!({"error": "signed-out"}))
    );
    let mut browser = signed_in(&cloud).await;
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    assert_eq!(
        reply.json(),
        json!({"rooms": 0, "bytes": 0, "linked_group": null, "backups": [], "old": null})
    );
    let reply = browser.post("/api/account", "{}").await;
    assert_eq!(reply.status, 404, "a POST is not a route");
    // A ticket route also exists with login optional.
    assert_eq!(browser.post("/api/ticket", "{}").await.status, 200);
    let me = browser.me().await;
    assert_eq!(me["admin"], "active", "the named subject is admin");
}

/// The operator's switch: `required` with its grace end, the room counts in the reply, the grace
/// keys, back to `optional`; the file and the audit log follow; a restart keeps it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_operator_requires_a_login_sets_the_grace_and_it_survives_a_restart() {
    let (_provider, mut cloud) = cloud(Login::Optional).await;
    let data = cloud.data();
    let reply = admin_json(
        &data,
        r#"{"command":"settings-set","key":"login","value":"required"}"#,
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["settings"]["login"], "required");
    assert_eq!(reply["settings"]["grace_days"], 30);
    assert_eq!(
        reply["rooms"],
        json!({"total": 0, "unlinked": 0, "unlinked_bytes": 0})
    );
    let end = reply["settings"]["grace_end"].as_u64().unwrap();
    // The first midnight at or after now plus 30 days.
    let earliest = now().0 + 30 * 86_400;
    assert!(
        end >= earliest && end < earliest + 86_400 && end % 86_400 == 0,
        "{end}"
    );
    assert!(cloud.accounts_file().contains("\"login\": \"required\""));

    let (code, out, _) = command(&data, "settings set login required").await;
    assert_eq!(
        (code, out.as_str()),
        (0, "Login is now required. Every room has an account.\n")
    );
    let (_, out, _) = command(&data, "settings").await;
    assert!(
        out.contains("Login: required (rooms without an account sync until "),
        "{out}"
    );
    assert!(out.contains("Grace period: 30 days\n"), "{out}");
    let (code, out, _) = command(&data, "settings set grace_days 14").await;
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "The grace period is now 14 days. It starts when login becomes required.\n"
        )
    );
    let after = admin_json(&data, r#"{"command":"settings"}"#).await;
    assert_eq!(
        after["settings"]["grace_end"],
        json!(end),
        "a running grace is not moved"
    );
    let (code, _, err) = command(&data, "settings set grace_days 366").await;
    assert_eq!(
        (code, err.as_str()),
        (
            2,
            "The grace period is at most 365 days. Nothing was changed.\n"
        )
    );
    let (code, out, _) = command(&data, "settings set grace_end 2099-01-01").await;
    assert_eq!(
        (code, out.as_str()),
        (0, "Rooms without an account sync until 2099-01-01.\n")
    );
    let (code, _, err) = command(&data, "settings set grace_end 2001-01-01").await;
    assert_eq!(
        (code, err.as_str()),
        (1, "The date must be today or later.\n")
    );

    cloud.stop().await;
    cloud.boot().await;
    let log = cloud.log_text();
    assert!(
        log.contains(
            "login required; sign-in with test; rooms without an account sync until 2099-01-01"
        ),
        "{log}"
    );
    let data = cloud.data();
    let (_, out, _) = command(&data, "settings").await;
    assert!(
        out.contains("Login: required (rooms without an account sync until 2099-01-01)"),
        "{out}"
    );

    let (code, out, _) = command(&data, "settings set login optional").await;
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "Login is now optional. Rooms without an account sync again.\n"
        )
    );
    let (code, _, err) = command(&data, "settings set grace_end 2099-01-01").await;
    assert_eq!(
        (code, err.as_str()),
        (1, "Login is not required; set grace_days instead.\n")
    );
    assert!(cloud.accounts_file().contains("\"grace_end\": null"));
    let audit = cloud.audit();
    for key in ["login", "grace_days", "grace_end"] {
        assert!(
            audit.contains(&format!("event=settings-set key={key}")),
            "{audit}"
        );
    }
}

/// Without a provider or an https address a required login stays off, as optional does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn required_is_refused_like_optional_without_a_provider() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let config = curvyo_sync_server::Config::from_args_and_env(
        [
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            data.display().to_string(),
        ],
        |_| None,
    )
    .unwrap();
    let server =
        curvyo_sync_server::Server::start(&config, curvyo_sync_server::Log::new(std::io::sink()))
            .await
            .unwrap();
    let reply = line(
        &data,
        r#"{"command":"settings-set","key":"login","value":"required"}"#,
    )
    .await;
    assert_eq!(reply, r#"{"ok":false,"error":"no-provider"}"#);
    let (code, _, err) = command(&data, "settings set login required").await;
    assert_eq!(
        (code, err.as_str()),
        (1, "Login stays off: configure an OpenID provider first.\n")
    );
    server.shutdown().await.unwrap();
}

/// Disable ends the sessions, refuses a ticket and a new sign-in (`disabled`, listed and
/// audited); enable lets them back; unknown accounts and bad quotas are answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disable_ends_sessions_and_tickets_enable_returns_and_the_quota_is_kept() {
    let (provider, cloud) = cloud(Login::Required).await;
    let data = cloud.data();
    provider.script(|s| s.who = Who::new("subject-2", "ben"));
    let mut ben = signed_in(&cloud).await;
    let account = ben.post("/api/ticket", "{}").await.json()["account"]
        .as_str()
        .unwrap()
        .to_owned();
    let request = |command: &str| format!(r#"{{"command":"{command}","account":"{account}"}}"#);

    let reply = admin_json(&data, &request("account-disable")).await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["result"], "disabled");
    assert_eq!(reply["changed"], true);
    assert_eq!(reply["name"], "ben");
    assert_eq!(reply["rooms"], json!([]));
    assert_eq!(ben.me().await["signed_in"], false, "the sessions ended");
    assert_eq!(ben.post("/api/ticket", "{}").await.status, 401);
    let again = admin_json(&data, &request("account-disable")).await;
    assert_eq!(again["changed"], false);
    let signin = ben.signin("test").await;
    assert!(
        signin
            .fragment()
            .starts_with("signin=refused&provider=test&ref="),
        "{}",
        signin.fragment()
    );
    let (_, out, _) = command(&data, "identities").await;
    assert!(out.contains("disabled account"), "{out}");
    let (_, out, _) = command(&data, "accounts").await;
    assert!(out.contains("disabled"), "STATE column: {out}");
    assert!(cloud.accounts_file().contains("\"status\": \"disabled\""));
    let audit = cloud.audit();
    assert!(audit.contains(&format!(
        "event=account-disabled account={account} by=operator"
    )));
    assert!(audit.contains("event=signin-refused provider=test"));
    assert!(audit.contains("reason=disabled"));

    let reply = admin_json(&data, &request("account-enable")).await;
    assert_eq!(
        (reply["result"].as_str(), reply["changed"].as_bool()),
        (Some("enabled"), Some(true))
    );
    assert_eq!(
        admin_json(&data, &request("account-enable")).await["changed"],
        false
    );
    assert_eq!(
        ben.signin("test").await.fragment(),
        "signin=ok&provider=test",
        "sessions do not come back, a sign-in does"
    );
    assert_eq!(ben.post("/api/ticket", "{}").await.status, 200);
    assert!(audit_has(
        &cloud,
        &format!("event=account-enabled account={account} by=operator")
    ));

    // The quota: at least 1 MB, null clears, the file and the audit log follow.
    let quota =
        |q: &str| format!(r#"{{"command":"account-quota","account":"{account}","quota":{q}}}"#);
    assert_eq!(
        line(&data, &quota("999999")).await,
        r#"{"ok":false,"error":"invalid"}"#
    );
    let reply = admin_json(&data, &quota("5000000")).await;
    assert_eq!(
        (reply["result"].as_str(), reply["quota"].as_u64()),
        (Some("quota"), Some(5_000_000))
    );
    assert!(cloud.accounts_file().contains("\"quota\": 5000000"));
    assert_eq!(
        admin_json(&data, &quota("null")).await["quota"],
        json!(null)
    );
    assert!(cloud.accounts_file().contains("\"quota\": null"));
    assert!(audit_has(
        &cloud,
        &format!("event=account-quota account={account} by=operator")
    ));
    let unknown = format!(
        r#"{{"command":"account-disable","account":"{}"}}"#,
        "0".repeat(32)
    );
    assert_eq!(
        line(&data, &unknown).await,
        r#"{"ok":false,"error":"unknown-account"}"#
    );
}

fn audit_has(cloud: &Cloud, text: &str) -> bool {
    cloud.audit().contains(text)
}

/// The command line's account arguments: an id or a prefix of 8 or more digits; the texts of
/// UX notes 15.11.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_commands_take_an_id_or_a_prefix_and_say_what_they_did() {
    let (_provider, cloud) = cloud(Login::Required).await;
    let data = cloud.data();
    let mut browser = signed_in(&cloud).await;
    let account = browser.post("/api/ticket", "{}").await.json()["account"]
        .as_str()
        .unwrap()
        .to_owned();
    let short = &account[..8];
    let (code, out, _) = command(&data, &format!("disable {short}")).await;
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        format!(
            "Disabled ada ({short}). Their sessions ended. No room is linked to this account.\n"
        )
    );
    let (code, out, _) = command(&data, &format!("disable {account}")).await;
    assert_eq!((code, out.as_str()), (0, "Already disabled.\n"));
    let (code, out, _) = command(&data, &format!("enable {short}")).await;
    assert_eq!(
        (code, out),
        (
            0,
            format!("Enabled ada ({short}). Their rooms are open again.\n")
        )
    );
    let (code, out, _) = command(&data, &format!("enable {short}")).await;
    assert_eq!((code, out.as_str()), (0, "Not disabled.\n"));
    let (code, out, _) = command(&data, &format!("quota {short} 5MB")).await;
    assert_eq!((code, out.as_str()), (0, "Quota of ada is now 5 MB.\n"));
    let (code, out, _) = command(&data, &format!("quota {short} none")).await;
    assert_eq!((code, out.as_str()), (0, "ada has no quota now.\n"));
    let (code, _, err) = command(&data, &format!("quota {short} 100kB")).await;
    assert_eq!(
        (code, err.as_str()),
        (2, "A quota is at least 1 MB. Nothing was changed.\n")
    );
    let (code, _, err) = command(&data, "disable 00000000").await;
    assert_eq!(
        (code, err.as_str()),
        (1, "No account 00000000 on this cloud.\n")
    );
    let (code, _, err) = command(&data, &format!("disable {}", &account[..4])).await;
    assert_eq!(
        (code, err),
        (
            2,
            format!(
                "{} is too short; give at least 8 hex digits.\n",
                &account[..4]
            )
        )
    );
}
