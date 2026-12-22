//! Plan task C1b.3, criteria 133 a, b, c, e and 32 d1: the start of Start in this browser, its
//! callback, and the one-time confirmation a page asks for before it founds a device group, over
//! real sockets, a real data directory and a scripted provider.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::path::Path;
use std::sync::Arc;

use curvyo_account_core::{InstanceSettings, Login, UnixTime};
use curvyo_sync_core::{LinkKind, LinkOutcome, RefusalReason, RelayFrame, RoomId};
use curvyo_sync_server::room_hex;
use serde_json::{Value, json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, Reply, http};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";
const GROUP_1: RoomId = RoomId([0x91; 16]);
const GROUP_2: RoomId = RoomId([0x92; 16]);
const FOUND: &str = "/api/account/found";
const CONFIRMED: &str = "/api/account/confirmed";
const ASK_FOUND: &str = r#"{"act":"found"}"#;
const ASK_START_OVER: &str = r#"{"act":"start-over"}"#;

async fn cloud() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let settings = InstanceSettings {
        login: Login::Required,
        grace_end: Some(UnixTime(1_000)),
        create_on_first_login: true,
        ..InstanceSettings::default()
    };
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings).await;
    (provider, cloud)
}

async fn signin_as(cloud: &Cloud, provider: &Provider, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(&format!("{name}-sub"), name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

/// Step 1 of a fresh act; the provider's answer is the callback's path and query.
async fn begin(browser: &mut Browser, path: &str, body: &str) -> String {
    let start = browser.post(path, body).await;
    assert_eq!(start.status, 200, "{}", start.body);
    Browser::authorize(&start).await
}

/// A whole fresh act; the fragment it returns with. No fresh act touches the session cookie.
async fn act(browser: &mut Browser, path: &str, body: &str) -> String {
    let target = begin(browser, path, body).await;
    let reply = browser.callback(&target).await;
    assert!(
        !reply
            .all("set-cookie")
            .iter()
            .any(|c| c.starts_with("__Host-curvyo-session=")),
        "{:?}",
        reply.headers
    );
    reply.fragment()
}

async fn found(browser: &mut Browser) -> String {
    act(browser, FOUND, "{}").await
}

fn said(reply: &Reply) -> (u16, Value) {
    (reply.status, reply.json())
}

/// The answer to "did this session confirm the act".
async fn ask(browser: &mut Browser, body: &str) -> (u16, Value) {
    said(&browser.post(CONFIRMED, body).await)
}

fn yes() -> (u16, Value) {
    (200, json!({"ok": true}))
}

fn no() -> (u16, Value) {
    (409, json!({"error": "none"}))
}

/// Every file under `dir` with its bytes: what the server holds of rooms, links and backups.
fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(tree(&path));
        } else {
            out.push((path.display().to_string(), std::fs::read(&path).unwrap()));
        }
    }
    out.sort();
    out
}

/// The rooms, tombstones, backups and `links.json`.
fn stored(cloud: &Cloud) -> Vec<(String, Vec<u8>)> {
    let data = cloud.data();
    let mut all = tree(&data.join("rooms"));
    all.extend(tree(&data.join("tombstones")));
    all.extend(tree(&data.join("backups")));
    let links = data.join("accounts/links.json");
    if let Ok(bytes) = std::fs::read(&links) {
        all.push((links.display().to_string(), bytes));
    }
    all
}

async fn group(url: &str, browser: &mut Browser, who: u8, room: RoomId) -> (Raw, LinkOutcome) {
    let (t, account) = ticket(browser).await;
    let mut raw = Raw::create(url, Some(t), &identity(who), &[], room).await;
    assert!(raw.admitted().await);
    raw.link(&identity(who), room, account, LinkKind::Group)
        .await;
    let Some(RelayFrame::LinkDone { outcome }) = raw
        .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
        .await
    else {
        panic!("no answer to the Link");
    };
    (raw, outcome)
}

async fn account(browser: &mut Browser) -> Value {
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()
}

/// Criterion 133 b and c: a fresh account's act writes nothing at all (rooms, links, session); the
/// page's question is answered `200` once.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_fresh_account_is_confirmed_once_and_nothing_is_written() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let before = stored(&cloud);
    let audit = cloud.audit();
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no(), "nothing was started");
    let target = begin(&mut ada, FOUND, "{}").await;
    let asked = provider.authorizations().pop().unwrap();
    assert_eq!(asked.get("prompt").map(String::as_str), Some("login"));
    assert_eq!(asked.get("max_age").map(String::as_str), Some("0"));
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no(), "no callback yet");
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "found=done&provider=test"
    );
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, no(), "the other act");
    assert_eq!(ask(&mut ada, ASK_FOUND).await, yes());
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no(), "a reload, a copy");
    assert_eq!(stored(&cloud), before);
    assert_eq!(cloud.audit(), audit, "no line but on a refusal");
    let held = account(&mut ada).await;
    assert_eq!(held["linked_group"], Value::Null);
    assert_eq!((&held["rooms"], &held["old"]), (&json!(0), &Value::Null));
    assert_eq!(ada.me().await["signed_in"], true);
}

/// Criterion 133 c: an act that did not end well confirms nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn an_act_that_did_not_complete_confirms_nothing() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let before = stored(&cloud);
    let ada_id = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();

    provider.script(|s| s.approve = false);
    assert_eq!(found(&mut ada).await, "found=incomplete&provider=test");
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());

    provider.script(|s| {
        s.approve = true;
        s.claims = Some(Arc::new(|c: &mut Value| {
            c["auth_time"] = json!(c["iat"].as_i64().unwrap() - 301);
        }));
    });
    assert_eq!(found(&mut ada).await, "found=not-fresh&provider=test");
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());

    provider.script(|s| {
        s.claims = None;
        s.who = Who::new("cy-sub", "cy");
    });
    assert_eq!(found(&mut ada).await, "found=other-account&provider=test");
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
    for reason in ["not-fresh", "other-account"] {
        let line = cloud
            .audit()
            .lines()
            .find(|l| l.ends_with(&format!("reason={reason}")))
            .unwrap()
            .to_owned();
        assert!(
            line.contains(&format!(
                "event=fresh-signin-refused act=found account={ada_id} provider=test source="
            )),
            "{line}"
        );
    }
    assert_eq!(stored(&cloud), before);
}

/// Criterion 133 c: only the session that started the act is answered, and it still is after
/// others asked; a restart forgets.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn only_the_session_that_started_the_act_is_confirmed() {
    let (provider, mut cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let mut second = signin_as(&cloud, &provider, "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob").await;
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    assert_eq!(found(&mut ada).await, "found=done&provider=test");
    assert_eq!(ask(&mut second, ASK_FOUND).await, no());
    assert_eq!(ask(&mut bob, ASK_FOUND).await, no());
    assert_eq!(
        ask(&mut cloud.browser(), ASK_FOUND).await,
        (401, json!({"error": "signed-out"}))
    );
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, no());
    assert_eq!(ask(&mut ada, ASK_FOUND).await, yes());

    assert_eq!(found(&mut ada).await, "found=done&provider=test");
    cloud.stop().await;
    cloud.boot().await;
    ada.addr = cloud.addr;
    assert_eq!(ada.me().await["signed_in"], true);
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
}

/// Criterion 32 d1: Start over's `done` is confirmed the same way, Delete old cloud space's
/// `deleted` never.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn start_over_is_confirmed_too_and_delete_old_is_not() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let (_raw, outcome) = group(&url, &mut ada, 41, GROUP_1).await;
    assert_eq!(outcome, LinkOutcome::Done);
    let name = r#"{"name":"ada"}"#;
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, no());
    assert_eq!(
        act(&mut ada, "/api/account/start-over", name).await,
        "start-over=done&provider=test"
    );
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, yes());
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, no());
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", name).await,
        "delete-old=deleted&provider=test"
    );
    assert_eq!(ask(&mut ada, ASK_START_OVER).await, no());
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
}

/// Criterion 133 a and e: an account with a current group or with an old cloud space is `linked`,
/// one with less than 1 MiB left `full`, at the start and again at the callback.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_group_an_old_space_and_a_full_quota_refuse_at_the_start_and_at_the_callback() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let ada_id = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();
    let linked = (409, json!({"error": "linked"}));
    let quota =
        |value: Value| json!({"account": ada_id, "action": "quota", "quota": value}).to_string();

    // The quota: lowered while the person is at the provider, then at the start.
    let target = begin(&mut ada, FOUND, "{}").await;
    let low = quota(json!(1_000_000));
    assert_eq!(root.post("/api/admin/account", &low).await.status, 200);
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "found=full&provider=test"
    );
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
    assert_eq!(
        said(&ada.post(FOUND, "{}").await),
        (409, json!({"error": "full"}))
    );
    let none = quota(Value::Null);
    assert_eq!(root.post("/api/admin/account", &none).await.status, 200);

    // A group linked while the person is at the provider, then at the start.
    let target = begin(&mut ada, FOUND, "{}").await;
    let (_raw, outcome) = group(&url, &mut ada, 42, GROUP_1).await;
    assert_eq!(outcome, LinkOutcome::Done);
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "found=linked&provider=test"
    );
    assert_eq!(ask(&mut ada, ASK_FOUND).await, no());
    assert_eq!(said(&ada.post(FOUND, "{}").await), linked);

    // Only an old space: Start with an empty cloud space is that account's way.
    assert_eq!(
        act(&mut ada, "/api/account/start-over", r#"{"name":"ada"}"#).await,
        "start-over=done&provider=test"
    );
    assert_eq!(account(&mut ada).await["linked_group"], Value::Null);
    assert_eq!(said(&ada.post(FOUND, "{}").await), linked);
}

/// The two routes are a browser session's only, of the page's own origin, with exact bodies; with
/// login off they do not exist.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_routes_take_a_browser_session_the_own_origin_and_exact_bodies() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada").await;
    let not_found = (404, json!({"error": "not-found"}));
    let signed_out = (401, json!({"error": "signed-out"}));
    let forbidden = (403, json!({"error": "forbidden"}));
    let invalid = (400, json!({"error": "invalid"}));
    for (path, body) in [(FOUND, "{}"), (CONFIRMED, ASK_FOUND)] {
        assert_eq!(said(&cloud.browser().post(path, body).await), signed_out);
        let bearer = [
            ("Authorization", "Bearer x"),
            ("Content-Type", JSON),
            ("Origin", PUBLIC),
        ];
        assert_eq!(
            said(&ada.send("POST", path, &bearer, body).await),
            not_found
        );
        assert_eq!(said(&ada.send("GET", path, &[], "").await), not_found);
        for headers in [
            vec![("Content-Type", JSON)],
            vec![("Content-Type", JSON), ("Origin", "https://evil.example")],
            vec![("Content-Type", JSON), ("Origin", "null")],
            vec![("Content-Type", "text/plain"), ("Origin", PUBLIC)],
        ] {
            let reply = ada.send("POST", path, &headers, body).await;
            assert_eq!(said(&reply), forbidden, "{path} {headers:?}");
        }
    }
    for body in ["", "[]", "null", r#"{"name":"ada"}"#] {
        assert_eq!(said(&ada.post(FOUND, body).await), invalid, "{body}");
    }
    for body in [
        "",
        "{}",
        r#"{"act":"delete-old"}"#,
        r#"{"act":"Found"}"#,
        r#"{"act":"found","more":1}"#,
        r#"{"act":["found"]}"#,
    ] {
        assert_eq!(said(&ada.post(CONFIRMED, body).await), invalid, "{body}");
    }

    let off = Cloud::start_with(
        &[Entry::new("test", &provider)],
        "",
        InstanceSettings::default(),
    )
    .await;
    for (path, body) in [(FOUND, "{}"), (CONFIRMED, ASK_FOUND)] {
        let headers = [("Content-Type", JSON), ("Origin", PUBLIC)];
        assert_eq!(
            said(&http(off.addr, "POST", path, &headers, body).await),
            not_found
        );
    }
}

/// Criterion 133 e: two browsers of one account are both confirmed and both make a room; one link
/// wins, the loser deletes its room, and one room and one group link are the account's.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn two_browsers_at_once_leave_one_group() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut first = signin_as(&cloud, &provider, "ada").await;
    let mut second = signin_as(&cloud, &provider, "ada").await;
    let target_1 = begin(&mut first, FOUND, "{}").await;
    let target_2 = begin(&mut second, FOUND, "{}").await;
    for (browser, target) in [(&mut first, target_1), (&mut second, target_2)] {
        let reply = browser.callback(&target).await;
        assert_eq!(reply.fragment(), "found=done&provider=test");
        assert_eq!(ask(browser, ASK_FOUND).await, yes());
    }
    let (_winner, outcome) = group(&url, &mut first, 51, GROUP_1).await;
    assert_eq!(outcome, LinkOutcome::Done);
    let (mut loser, outcome) = group(&url, &mut second, 52, GROUP_2).await;
    assert_eq!(outcome, LinkOutcome::LinkedAccount);
    assert_eq!(account(&mut second).await["rooms"], 2);

    loser.delete(&identity(52), GROUP_2).await;
    assert_eq!(loser.ends_with().await, Some(RefusalReason::Deleted));
    let held = account(&mut second).await;
    assert_eq!(held["rooms"], 1);
    assert_eq!(held["linked_group"], room_hex(GROUP_1));
    assert_eq!(held["old"], Value::Null);
    let tombstones = cloud.data().join("tombstones");
    assert!(tombstones.join(room_hex(GROUP_2)).exists());
    assert!(!tombstones.join(room_hex(GROUP_1)).exists());
    let links = std::fs::read_to_string(cloud.data().join("accounts/links.json")).unwrap();
    assert!(!links.contains(&room_hex(GROUP_2)), "{links}");
}
