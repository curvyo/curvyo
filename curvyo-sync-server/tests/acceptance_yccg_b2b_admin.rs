//! Plan task B2.3 (b2b), criteria 21, 24, 35, 37: the `/api/admin/*` routes over raw HTTP against a
//! real server: the 404 of every admin path for anybody who is not an admin with an active window,
//! the CSRF rule, the shapes of the answers, the settings, disable, enable, quota and Allow, and
//! that nothing an admin can do adds a provider or an admin.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{InstanceSettings, SettingKey, SettingValue, UnixTime};
use serde_json::{Value, json};
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, Reply};
use support::oidc_provider::{Provider, Who};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";

fn now() -> UnixTime {
    UnixTime(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
}

/// A cloud with login optional and accounts created at the first sign-in.
async fn cloud(extra: Option<&Provider>) -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(curvyo_account_core::Login::Optional),
            now(),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            now(),
        )
        .unwrap();
    let mut entries = vec![Entry::new("test", &provider)];
    if let Some(corp) = extra {
        entries.push(Entry {
            id: "corp",
            provider: corp,
            extra: "email_domain = \"corp.test\"\n",
        });
    }
    let cloud = Cloud::start_with(&entries, ADMIN, settings).await;
    (provider, cloud)
}

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

/// The accounts the admin's list shows, by name.
async fn account_of(admin: &mut Browser, name: &str) -> Value {
    let reply = admin.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .cloned()
        .unwrap_or(Value::Null)
}

fn csrf() -> [(&'static str, &'static str); 2] {
    [("Content-Type", JSON), ("Origin", PUBLIC)]
}

async fn post(who: &mut Browser, path: &str, body: &Value) -> Reply {
    who.post(path, &body.to_string()).await
}

/// Every admin path and method, with a body that would be valid for an admin.
fn matrix(account: &str) -> Vec<(&'static str, String, String)> {
    let get = |path: &str| ("GET", path.to_owned(), String::new());
    let post = |path: &str, body: Value| ("POST", path.to_owned(), body.to_string());
    vec![
        get("/api/admin/overview"),
        get("/api/admin/accounts"),
        get("/api/admin/identities"),
        get(&format!("/api/admin/rooms?account={account}")),
        post(
            "/api/admin/settings",
            json!({"key": "grace_days", "value": 3}),
        ),
        post(
            "/api/admin/account",
            json!({"account": account, "action": "disable"}),
        ),
        post("/api/admin/allow", json!({"ref": "K7QD"})),
        ("PUT", "/api/admin/settings".to_owned(), "{}".to_owned()),
        ("DELETE", "/api/admin/accounts".to_owned(), String::new()),
        get("/api/admin/"),
        get("/api/admin/nothing"),
    ]
}

/// Criterion 37: for no cookie, a regular user and an admin whose window ended, every admin path,
/// with or without the CSRF proof, answers exactly what a path that does not exist answers.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn every_admin_path_is_the_404_of_an_unknown_path_without_an_active_admin_window() {
    let (provider, mut cloud) = cloud(None).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    assert_eq!(root.me().await["admin"], "active");
    assert_eq!(ada.me().await["admin"], "none");
    let ada_id = account_of(&mut root, "ada").await["account"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut anon = cloud.browser();
    let unknown = anon.send("GET", "/api/nothing-here", &[], "").await;
    assert_eq!(unknown.status, 404);
    assert_eq!(unknown.json(), json!({"error": "not-found"}));

    for who in [&mut anon, &mut ada] {
        for (method, path, body) in matrix(&ada_id) {
            for headers in [csrf().to_vec(), Vec::new()] {
                let reply = who.send(method, &path, &headers, &body).await;
                assert_eq!(
                    (reply.status, reply.body.as_str()),
                    (404, unknown.body.as_str()),
                    "{method} {path} {headers:?}"
                );
                for name in ["content-type", "cache-control"] {
                    assert_eq!(reply.header(name), unknown.header(name), "{name}");
                }
            }
        }
    }
    // The admin gets real answers on the same paths.
    assert_eq!(
        root.send("GET", "/api/admin/overview", &[], "")
            .await
            .status,
        200
    );

    // The window ends (a restart ends every right): the same cookie is a regular user's now.
    cloud.stop().await;
    cloud.boot().await;
    let mut again = cloud.browser();
    again.jar = root.jar.clone();
    assert_eq!(again.me().await["admin"], "renew");
    for (method, path, body) in matrix(&ada_id) {
        let reply = again.send(method, &path, &csrf(), &body).await;
        assert_eq!(
            (reply.status, reply.body.as_str()),
            (404, unknown.body.as_str()),
            "after the window: {method} {path}"
        );
    }
    // A new sign-in renews it.
    let mut renewed = signin_as(&cloud, &provider, "root-sub", "root").await;
    assert_eq!(renewed.me().await["admin"], "active");
    assert_eq!(
        renewed
            .send("GET", "/api/admin/accounts", &[], "")
            .await
            .status,
        200
    );
    // With login off (the operator's switch) the whole `/api` is the 404 again.
    let off = support::admin_cli::json(
        &cloud.data(),
        r#"{"command":"settings-set","key":"login","value":"off"}"#,
    )
    .await;
    assert_eq!(off["ok"], true);
    let reply = renewed.send("GET", "/api/admin/overview", &[], "").await;
    assert_eq!(
        (reply.status, reply.body.as_str()),
        (404, unknown.body.as_str())
    );
}

/// The CSRF rule on every state-changing admin route: JSON and the cloud's own origin.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_state_changing_admin_route_needs_json_and_the_origin() {
    let (provider, cloud) = cloud(None).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let routes = [
        (
            "/api/admin/settings",
            json!({"key": "grace_days", "value": 3}),
        ),
        (
            "/api/admin/account",
            json!({"account": "ab".repeat(16), "action": "enable"}),
        ),
        ("/api/admin/allow", json!({"ref": "K7QD"})),
    ];
    for (path, body) in &routes {
        let text = body.to_string();
        for headers in [
            vec![("Content-Type", JSON)],
            vec![("Origin", PUBLIC)],
            vec![("Content-Type", JSON), ("Origin", "https://evil.test")],
            vec![("Content-Type", "text/plain"), ("Origin", PUBLIC)],
            vec![("Content-Type", JSON), ("Origin", "null")],
        ] {
            let reply = root.send("POST", path, &headers, &text).await;
            assert_eq!(
                (reply.status, reply.json()),
                (403, json!({"error": "forbidden"})),
                "{path} {headers:?}"
            );
        }
    }
    // Nothing was changed by the refused requests.
    let overview = root
        .send("GET", "/api/admin/overview", &[], "")
        .await
        .json();
    assert_eq!(overview["settings"]["grace_days"], 30);
    // A body that is not an object, has an unknown key or is too large is 400 for an admin.
    for body in ["[]", "{", r#"{"key":"grace_days","value":3,"more":1}"#] {
        let reply = root.post("/api/admin/settings", body).await;
        assert_eq!(reply.status, 400, "{body}");
    }
    let big = format!(r#"{{"ref":"{}"}}"#, "A".repeat(2_000));
    assert_eq!(root.post("/api/admin/allow", &big).await.status, 400);
}

/// The overview, the accounts, the settings and the account acts, with their audit lines.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_admin_reads_and_changes_settings_and_accounts_and_every_change_is_audited() {
    let corp = Provider::start().await;
    let (provider, cloud) = cloud(Some(&corp)).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;

    // The overview: settings as accounts.json, the login in force, the room counts, the providers
    // and the admins of the configuration file.
    let overview = root.send("GET", "/api/admin/overview", &[], "").await;
    assert_eq!(overview.status, 200);
    let overview = overview.json();
    assert_eq!(overview["settings"]["login"], "optional");
    assert_eq!(overview["settings"]["grace_days"], 30);
    assert_eq!(overview["settings"]["grace_end"], Value::Null);
    assert_eq!(overview["settings"]["create_on_first_login"], true);
    assert_eq!(overview["effective_login"]["login"], "optional");
    assert_eq!(overview["effective_login"]["off_because"], Value::Null);
    assert_eq!(
        overview["rooms"],
        json!({"total": 0, "unlinked": 0, "unlinked_bytes": 0})
    );
    assert_eq!(overview["providers"][0]["id"], "test");
    assert_eq!(overview["providers"][0]["name"], "Test test");
    assert_eq!(overview["providers"][0]["email_domain"], Value::Null);
    assert_eq!(overview["providers"][1]["id"], "corp");
    assert_eq!(overview["providers"][1]["email_domain"], "corp.test");
    assert_eq!(
        overview["admins"],
        json!([{"provider": "test", "subject": "root-sub"}])
    );

    // The accounts: provider name, days, rooms, bytes, quota, status, sessions.
    let accounts = root
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    let names: Vec<&str> = accounts["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ada", "root"], "by name");
    let ada_row = account_of(&mut root, "ada").await;
    let ada_id = ada_row["account"].as_str().unwrap().to_owned();
    assert_eq!(ada_row["provider"], "Test test");
    assert_eq!(ada_row["created"], ada_row["last_sign_in"]);
    assert_eq!(ada_row["created"].as_str().unwrap().len(), 10);
    assert_eq!(
        (
            ada_row["rooms"].clone(),
            ada_row["bytes"].clone(),
            ada_row["quota"].clone()
        ),
        (json!(0), json!(0), Value::Null)
    );
    assert_eq!(
        (
            ada_row["status"].clone(),
            ada_row["sessions"].clone(),
            ada_row["admin"].clone()
        ),
        (json!("enabled"), json!(1), json!(false))
    );
    assert_eq!(account_of(&mut root, "root").await["admin"], true);
    assert_eq!(account_of(&mut root, "ada").await["own"], false);

    // Settings: the answer is the new overview's settings; `off` is the operator's.
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "login", "value": "required"}),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    assert_eq!(body["settings"]["login"], "required");
    assert_eq!(body["effective_login"]["login"], "required");
    assert_eq!(body["rooms"]["total"], 0);
    assert_eq!(body["unreachable"], json!([]));
    let end = body["settings"]["grace_end"].as_u64().unwrap();
    assert!(end > now().0, "the grace ends in the future: {end}");
    for (key, value, status, error) in [
        ("login", json!("off"), 400, "invalid"),
        ("login", json!("sometimes"), 400, "invalid"),
        ("grace_days", json!(366), 400, "invalid"),
        ("grace_end", json!("2000-01-01"), 400, "day-in-the-past"),
        ("grace_end", json!("soon"), 400, "invalid"),
        ("room_quota", json!(1), 400, "invalid"),
        ("admin", json!("evil"), 400, "invalid"),
        ("provider", json!("evil"), 400, "invalid"),
    ] {
        let reply = post(
            &mut root,
            "/api/admin/settings",
            &json!({"key": key, "value": value}),
        )
        .await;
        assert_eq!(
            (reply.status, reply.json()["error"].clone()),
            (status, json!(error)),
            "{key} {value}"
        );
    }
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "grace_days", "value": 14}),
    )
    .await;
    assert_eq!(reply.json()["settings"]["grace_days"], 14);
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "grace_end", "value": "2999-01-01"}),
    )
    .await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json()["settings"]["grace_end"], 32_472_144_000_u64);
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "login", "value": "optional"}),
    )
    .await;
    assert_eq!(reply.json()["settings"]["login"], "optional");
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "grace_end", "value": "2999-01-01"}),
    )
    .await;
    assert_eq!(
        (reply.status, reply.json()["error"].clone()),
        (400, json!("not-required"))
    );
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "create_on_first_login", "value": false}),
    )
    .await;
    assert_eq!(reply.json()["settings"]["create_on_first_login"], false);

    // Quota per account: at least 1,000,000; null clears.
    for (quota, status) in [
        (json!(999_999), 400),
        (json!(5_000_000), 200),
        (Value::Null, 200),
    ] {
        let reply = post(
            &mut root,
            "/api/admin/account",
            &json!({"account": ada_id, "action": "quota", "quota": quota}),
        )
        .await;
        assert_eq!(reply.status, status, "{quota}");
        if status == 200 {
            assert_eq!(reply.json(), json!({"ok": true, "quota": quota}));
            assert_eq!(account_of(&mut root, "ada").await["quota"], quota);
        }
    }

    // Disable ends the account's sessions; its sign-in is refused; enable lets it in again.
    let reply = post(
        &mut root,
        "/api/admin/account",
        &json!({"account": ada_id, "action": "disable"}),
    )
    .await;
    assert_eq!(reply.json(), json!({"ok": true, "changed": true}));
    let again = post(
        &mut root,
        "/api/admin/account",
        &json!({"account": ada_id, "action": "disable"}),
    )
    .await;
    assert_eq!(again.json(), json!({"ok": true, "changed": false}));
    assert_eq!(ada.me().await["signed_in"], false);
    let refused = cloud.browser().signin("test").await.fragment();
    assert!(
        refused.starts_with("signin=refused&provider=test&ref="),
        "{refused}"
    );
    assert_eq!(account_of(&mut root, "ada").await["status"], "disabled");
    let reply = post(
        &mut root,
        "/api/admin/account",
        &json!({"account": ada_id, "action": "enable"}),
    )
    .await;
    assert_eq!(reply.json(), json!({"ok": true, "changed": true}));
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    assert_eq!(
        cloud.browser().signin("test").await.fragment(),
        "signin=ok&provider=test"
    );

    // Unknown accounts and malformed requests.
    let nobody = "00".repeat(16);
    for body in [
        json!({"account": nobody, "action": "disable"}),
        json!({"account": "xyz", "action": "disable"}),
    ] {
        let reply = post(&mut root, "/api/admin/account", &body).await;
        assert_eq!(
            (reply.status, reply.json()["error"].clone()),
            (400, json!("unknown-account"))
        );
    }
    for body in [
        json!({"account": ada_id, "action": "explode"}),
        json!({"account": ada_id, "action": "disable", "name": "x"}),
        json!({"account": ada_id, "action": "quota"}),
        json!({"account": ada_id, "action": "delete"}),
        json!({"action": "disable"}),
    ] {
        let reply = post(&mut root, "/api/admin/account", &body).await;
        assert_eq!(reply.status, 400, "{body}");
    }
    let rooms = root
        .send(
            "GET",
            &format!("/api/admin/rooms?account={nobody}"),
            &[],
            "",
        )
        .await;
    assert_eq!(
        (rooms.status, rooms.json()["error"].clone()),
        (400, json!("unknown-account"))
    );

    // The audit lines name the acting admin, in the keys of the ADR.
    let root_id = account_of(&mut root, "root").await["account"]
        .as_str()
        .unwrap()
        .to_owned();
    let audit = cloud.audit();
    for line in [
        &format!("event=settings-set key=login by={root_id}"),
        &format!("event=settings-set key=grace_days by={root_id}"),
        &format!("event=settings-set key=grace_end by={root_id}"),
        &format!("event=settings-set key=create_on_first_login by={root_id}"),
        &format!("event=account-quota account={ada_id} by={root_id}"),
        &format!("event=account-disabled account={ada_id} by={root_id}"),
        &format!("event=account-enabled account={ada_id} by={root_id}"),
    ] {
        assert!(audit.contains(line), "{line}\n{audit}");
    }
    assert_eq!(audit.matches("event=account-disabled").count(), 1, "once");

    // Nothing an admin can do adds a provider or an admin: no such route, no such setting.
    for path in [
        "/api/admin/provider",
        "/api/admin/providers",
        "/api/admin/admin",
        "/api/admin/admins",
    ] {
        for method in ["POST", "PUT", "GET"] {
            let reply = root.send(method, path, &csrf(), r#"{"id":"x"}"#).await;
            assert_eq!(reply.status, 404, "{method} {path}");
        }
    }
    let after = root
        .send("GET", "/api/admin/overview", &[], "")
        .await
        .json();
    assert_eq!(after["providers"], overview["providers"]);
    assert_eq!(after["admins"], overview["admins"]);
}

/// An admin cannot disable or delete his own account through the admin API (`own-account`);
/// enable and quota of oneself stay, and nothing changed.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn an_admin_cannot_disable_or_delete_his_own_account() {
    let (provider, cloud) = cloud(None).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let root_id = account_of(&mut root, "root").await["account"]
        .as_str()
        .unwrap()
        .to_owned();
    for body in [
        json!({"account": root_id, "action": "disable"}),
        json!({"account": root_id, "action": "delete", "name": "root"}),
    ] {
        let reply = post(&mut root, "/api/admin/account", &body).await;
        assert_eq!(
            (reply.status, reply.json()["error"].clone()),
            (400, json!("own-account")),
            "{body}"
        );
    }
    assert_eq!(account_of(&mut root, "root").await["status"], "enabled");
    assert_eq!(account_of(&mut root, "root").await["own"], true);
    assert_eq!(root.me().await["signed_in"], true, "still signed in");
    for body in [
        json!({"account": root_id, "action": "enable"}),
        json!({"account": root_id, "action": "quota", "quota": 5_000_000}),
    ] {
        let reply = post(&mut root, "/api/admin/account", &body).await;
        assert_eq!(reply.status, 200, "{body}: {}", reply.body);
    }
    let audit = cloud.audit();
    assert!(!audit.contains("event=account-disabled"), "{audit}");
    assert!(!audit.contains("event=account-deleted"), "{audit}");
}

/// Allow (criterion 24): a refused sign-in is listed by its reference, and Allow creates the
/// account once, only for a refusal for want of an account.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn allow_creates_the_account_of_a_listed_refusal_once_and_only_for_no_account() {
    let corp = Provider::start().await;
    let (provider, cloud) = cloud(Some(&corp)).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let reply = post(
        &mut root,
        "/api/admin/settings",
        &json!({"key": "create_on_first_login", "value": false}),
    )
    .await;
    assert_eq!(reply.status, 200);

    // Bob has no account: refused, listed with a reference and no subject.
    provider.script(|s| s.who = Who::new("bob-sub", "bob"));
    let fragment = cloud.browser().signin("test").await.fragment();
    let reference = fragment.rsplit("&ref=").next().unwrap().to_owned();
    assert_eq!(reference.len(), 4, "{fragment}");
    let list = root
        .send("GET", "/api/admin/identities", &[], "")
        .await
        .json();
    assert_eq!(list["login"], "optional");
    let row = &list["identities"][0];
    assert_eq!(row["ref"], reference.as_str());
    assert_eq!(row["reason"], "no-account");
    assert_eq!(row["name"], "bob");
    assert_eq!(row["provider"], "test");
    assert!(
        row.get("subject").is_none(),
        "no subject in the view: {row}"
    );

    // Refused by the provider's filter (not an e-mail of corp.test): Allow does not override it.
    corp.script(|s| s.who = Who::new("eve-sub", "eve"));
    let mut eve = cloud.browser();
    let eve_ref = eve.signin("corp").await.fragment();
    let eve_ref = eve_ref.rsplit("&ref=").next().unwrap().to_owned();
    for (reference, error) in [
        (eve_ref.as_str(), "filtered"),
        ("ZZZZ", "unknown-ref"),
        ("not a ref", "unknown-ref"),
    ] {
        let reply = post(&mut root, "/api/admin/allow", &json!({"ref": reference})).await;
        assert_eq!(
            (reply.status, reply.json()["error"].clone()),
            (400, json!(error)),
            "{reference}"
        );
    }
    assert_eq!(account_of(&mut root, "eve").await, Value::Null);

    // Allow, in lower case: the account exists; a second Allow finds nothing.
    let reply = post(
        &mut root,
        "/api/admin/allow",
        &json!({"ref": reference.to_lowercase()}),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let created = reply.json()["account"].as_str().unwrap().to_owned();
    let bob = account_of(&mut root, "bob").await;
    assert_eq!(bob["account"], created.as_str());
    assert_eq!(
        (bob["status"].clone(), bob["rooms"].clone()),
        (json!("enabled"), json!(0))
    );
    let reply = post(&mut root, "/api/admin/allow", &json!({"ref": reference})).await;
    assert_eq!(
        (reply.status, reply.json()["error"].clone()),
        (400, json!("unknown-ref"))
    );
    let accounts = root
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    assert_eq!(
        accounts["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["name"] == "bob")
            .count(),
        1
    );
    // Bob signs in again: the allowed account, not a second one.
    let mut bob_browser = cloud.browser();
    assert_eq!(
        bob_browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    assert_eq!(
        account_of(&mut root, "bob").await["account"],
        created.as_str()
    );

    // A disabled account's refusal cannot be allowed: the way back is Enable.
    let reply = post(
        &mut root,
        "/api/admin/account",
        &json!({"account": created, "action": "disable"}),
    )
    .await;
    assert_eq!(reply.status, 200);
    let fragment = cloud.browser().signin("test").await.fragment();
    let disabled_ref = fragment.rsplit("&ref=").next().unwrap().to_owned();
    let list = root
        .send("GET", "/api/admin/identities", &[], "")
        .await
        .json();
    assert_eq!(list["identities"][0]["reason"], "disabled");
    let reply = post(&mut root, "/api/admin/allow", &json!({"ref": disabled_ref})).await;
    assert_eq!(
        (reply.status, reply.json()["error"].clone()),
        (400, json!("disabled"))
    );

    let root_id = account_of(&mut root, "root").await["account"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        cloud.audit().contains(&format!(
            "event=account-allowed account={created} provider=test ref={reference} by={root_id}"
        )),
        "{}",
        cloud.audit()
    );
    assert_eq!(cloud.audit().matches("event=account-allowed").count(), 1);
}
