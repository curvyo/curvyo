//! Tester acceptance for sub-slice b2b of the cloud epic (`specs/yccg-cloud/specification.md`):
//! criteria 21, 24, 28, 29, 34 to 37, 110 and 111, the admin half of 28, 29 and 110, and the
//! operator's side as `docs/guides/sync-server.md` documents it. Written from the specification and
//! the guide, before the production code was read. Real server, real sockets, the test provider.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value
)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{RefusalReason, RoomId};
use curvyo_sync_server::room_hex;
use serde_json::{Value, json};
use support::admin_cli::command;
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry, Reply};
use support::oidc_provider::{CLIENT_SECRET, Provider, Who};
use support::raw_room::{Raw, ticket};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";
const ADA_OWN: RoomId = RoomId([0x11; 16]);
const ADA_SHARED: RoomId = RoomId([0x12; 16]);
const BOB_OWN: RoomId = RoomId([0x21; 16]);
const BOB_SHARED: RoomId = RoomId([0x22; 16]);
const ANON_1: RoomId = RoomId([0x31; 16]);
const ANON_2: RoomId = RoomId([0x32; 16]);
const EVIL: &str = "https://evil.example";

/// The admin calls of the view, as method, path and body (ADR k68q decisions 3 and 7).
const ADMIN_CALLS: &[(&str, &str, &str)] = &[
    ("GET", "/api/admin/overview", ""),
    ("GET", "/api/admin/accounts", ""),
    ("GET", "/api/admin/identities", ""),
    (
        "GET",
        "/api/admin/rooms?account=00000000000000000000000000000000",
        "",
    ),
    (
        "POST",
        "/api/admin/settings",
        r#"{"key":"login","value":"optional"}"#,
    ),
    (
        "POST",
        "/api/admin/account",
        r#"{"action":"disable","account":"00000000000000000000000000000000"}"#,
    ),
    ("POST", "/api/admin/allow", r#"{"ref":"ZZZZ"}"#),
    ("DELETE", "/api/admin/accounts", ""),
];

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn settings(login: Login, create: bool) -> InstanceSettings {
    let mut s = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(login),
            UnixTime(now_secs()),
        )
        .unwrap();
    if create {
        s = s
            .set(
                SettingKey::CreateOnFirstLogin,
                SettingValue::Flag(true),
                UnixTime(now_secs()),
            )
            .unwrap();
    }
    s
}

async fn cloud_with(login: Login, create: bool, admin: bool) -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let config = if admin { ADMIN } else { "" };
    let cloud = Cloud::start_with(
        &[Entry::new("test", &provider)],
        config,
        settings(login, create),
    )
    .await;
    (provider, cloud)
}

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    let reply = browser.signin("test").await;
    assert_eq!(
        reply.fragment(),
        "signin=ok&provider=test",
        "{}",
        reply.body
    );
    browser
}

fn url(cloud: &Cloud) -> String {
    format!("ws://{}/", cloud.addr)
}

async fn rows(admin: &mut Browser) -> Vec<Value> {
    let reply = admin.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["accounts"].as_array().unwrap().clone()
}

fn row_id(rows: &[Value], name: &str) -> String {
    let found = rows.iter().find(|r| r["name"] == name);
    let row = found.unwrap_or_else(|| panic!("no account named {name}: {rows:?}"));
    row["account"].as_str().unwrap().to_owned()
}

fn listed(rows: &[Value], name: &str) -> bool {
    rows.iter().any(|r| r["name"] == name)
}

async fn act(admin: &mut Browser, body: Value) -> Reply {
    admin.post("/api/admin/account", &body.to_string()).await
}

/// A room the browser's account creates (with its ticket), linked to that account.
async fn owned_room(url: &str, browser: &mut Browser, me: u8, room: RoomId, others: &[u8]) -> Raw {
    let (frame, _) = ticket(browser).await;
    let keys: Vec<IdentityKeys> = others.iter().map(|n| identity(*n)).collect();
    let refs: Vec<&IdentityKeys> = keys.iter().collect();
    let mut raw = Raw::create(url, Some(frame), &identity(me), &refs, room).await;
    assert!(
        raw.alive().await,
        "the owner's room {} is created",
        room_hex(room)
    );
    raw
}

/// A room created by a device without any sign-in (login optional).
async fn anon_room(url: &str, me: u8, room: RoomId) -> Raw {
    let mut raw = Raw::create(url, None, &identity(me), &[], room).await;
    assert!(raw.alive().await, "the anonymous room is created");
    raw
}

async fn admitted_as(url: &str, me: u8, room: RoomId) -> bool {
    let mut raw = Raw::open(url, None, &identity(me), room).await;
    raw.admitted().await
}

async fn refusal_as(url: &str, me: u8, room: RoomId) -> Option<RefusalReason> {
    let mut raw = Raw::open(url, None, &identity(me), room).await;
    raw.refusal().await
}

fn is_deleted(reason: Option<RefusalReason>) -> bool {
    reason
        .as_ref()
        .is_some_and(|r| format!("{r:?}").to_ascii_lowercase().contains("deleted"))
}

/// Frames of `raw` until it closes; the time it took, `None` when it stays open past `limit`.
async fn closed_within(raw: &mut Raw, limit: Duration) -> Option<Duration> {
    let start = Instant::now();
    loop {
        let left = limit.checked_sub(start.elapsed())?;
        match tokio::time::timeout(left, raw.next()).await {
            Ok(None) => return Some(start.elapsed()),
            Ok(Some(_)) => {}
            Err(_) => return None,
        }
    }
}

/// Self-deletion as the Account block does it: the start, the provider, the callback. The
/// fragment of the answer.
async fn self_delete(browser: &mut Browser, typed: &str) -> String {
    let start = browser
        .post("/api/account/delete", &json!({ "name": typed }).to_string())
        .await;
    assert_eq!(start.status, 200, "{}", start.body);
    let target = Browser::authorize(&start).await;
    browser.callback(&target).await.fragment()
}

/// Every file or directory under `dir` whose name holds `needle`.
fn names_containing(dir: &Path, needle: &str, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().contains(needle))
        {
            found.push(path.clone());
        }
        if path.is_dir() {
            names_containing(&path, needle, found);
        }
    }
}

/// Where a room's name is still on disk, outside the tombstones.
fn live_names(cloud: &Cloud, room: RoomId) -> Vec<PathBuf> {
    let mut found = Vec::new();
    names_containing(&cloud.data(), &room_hex(room), &mut found);
    found
        .into_iter()
        .filter(|p| !p.components().any(|c| c.as_os_str() == "tombstones"))
        .collect()
}

fn without_date(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(k, _)| k != "date")
        .cloned()
        .collect()
}

async fn ask(caller: &mut Browser, method: &str, path: &str, body: &str) -> Reply {
    if method == "POST" {
        caller.post(path, body).await
    } else {
        caller.send(method, path, &[], body).await
    }
}

/// The answer to an admin path is the same bytes as the answer to an address that does not exist.
async fn same_as_unknown(caller: &mut Browser, method: &str, path: &str, body: &str) {
    let real = ask(caller, method, path, body).await;
    let unknown = ask(caller, method, "/api/no-such-path-7731", body).await;
    assert_eq!(
        real.status, 404,
        "{method} {path} answered {}: {}",
        real.status, real.body
    );
    assert_eq!(real.status, unknown.status, "{method} {path}");
    assert_eq!(
        real.body, unknown.body,
        "{method} {path} body differs from unknown"
    );
    assert_eq!(
        without_date(&real.headers),
        without_date(&unknown.headers),
        "{method} {path} headers differ from unknown"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c21_disable_closes_connections_and_sessions_within_a_second() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut ada_conn = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");

    let started = Instant::now();
    let reply = act(
        &mut admin,
        json!({ "action": "disable", "account": ada_id }),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let budget = Duration::from_secs(1).saturating_sub(started.elapsed());
    let took = closed_within(&mut ada_conn, budget).await;
    assert!(
        took.is_some(),
        "the ticketed connection of the disabled account is closed within 1 s of the disable"
    );

    assert!(
        !ada.me().await["signed_in"].as_bool().unwrap(),
        "the session ended"
    );
    let mut again = cloud.browser();
    provider.script(|s| s.who = Who::new("subject-1", "ada"));
    let refused = again.signin("test").await.fragment();
    assert!(
        refused.starts_with("signin=refused&provider=test&ref="),
        "{refused}"
    );
    let row = rows(&mut admin)
        .await
        .into_iter()
        .find(|r| r["name"] == "ada")
        .unwrap();
    assert!(row["status"].to_string().contains("disabled"), "{row}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c34_disable_table_carries_only_short_ids_and_counts() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");

    let reply = admin
        .send(
            "GET",
            &format!("/api/admin/rooms?account={ada_id}"),
            &[],
            "",
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    let table = body
        .get("rooms")
        .and_then(Value::as_array)
        .cloned()
        .or_else(|| body.as_array().cloned())
        .unwrap_or_else(|| panic!("no room table: {}", reply.body));
    assert!(
        !table.is_empty(),
        "the linked room is listed: {}",
        reply.body
    );
    let short = room_hex(ADA_OWN)[..8].to_owned();
    let allowed = [
        "room",
        "bytes",
        "last_write",
        "members",
        "online",
        "also_used_by",
        "members_without_account",
    ];
    for row in &table {
        for key in row.as_object().unwrap().keys() {
            assert!(allowed.contains(&key.as_str()), "row carries {key}: {row}");
        }
    }
    assert!(
        table.iter().any(|r| r["room"] == short.as_str()),
        "the room is shown by its first 8 hex digits: {}",
        reply.body
    );
    assert!(
        !reply.body.contains("\"ada\""),
        "no name of a person in the table"
    );
    assert!(!reply.body.contains("subject-1"), "no subject in the table");
    assert!(
        !reply.body.contains("ada@example.org"),
        "no e-mail in the table"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c35_admin_delete_needs_the_typed_name_and_tombstones_only_the_owners_rooms() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "subject-2", "bob").await;
    let _a1 = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let _a2 = owned_room(&base, &mut ada, 1, ADA_SHARED, &[2]).await;
    let _b1 = owned_room(&base, &mut bob, 2, BOB_OWN, &[]).await;
    let _b2 = owned_room(&base, &mut bob, 2, BOB_SHARED, &[1]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");

    let wrong = act(
        &mut admin,
        json!({ "action": "delete", "account": ada_id, "name": "ada-typo" }),
    )
    .await;
    assert!(
        (400..500).contains(&wrong.status),
        "a wrong typed name is refused: {} {}",
        wrong.status,
        wrong.body
    );
    assert!(
        listed(&rows(&mut admin).await, "ada"),
        "nothing deleted by a wrong name"
    );

    let right = act(
        &mut admin,
        json!({ "action": "delete", "account": ada_id, "name": "ada" }),
    )
    .await;
    assert_eq!(right.status, 200, "{}", right.body);
    assert!(
        !listed(&rows(&mut admin).await, "ada"),
        "the account is gone from the list"
    );

    assert!(
        is_deleted(refusal_as(&base, 9, ADA_OWN).await),
        "the owner's room is refused as deleted"
    );
    assert!(
        is_deleted(refusal_as(&base, 9, ADA_SHARED).await),
        "the shared room the owner created is refused as deleted"
    );
    assert!(
        live_names(&cloud, ADA_OWN).is_empty(),
        "no file of the room is left outside the tombstones"
    );
    assert!(
        cloud.data().join("tombstones").exists(),
        "a tombstone is written"
    );

    assert!(
        admitted_as(&base, 2, BOB_OWN).await,
        "bob's own room is untouched"
    );
    assert!(
        admitted_as(&base, 2, BOB_SHARED).await,
        "a room of bob in which ada was a member is untouched"
    );
    assert!(
        !live_names(&cloud, BOB_OWN).is_empty(),
        "bob's room is still on disk"
    );
    assert_eq!(
        ada.me().await["signed_in"],
        json!(false),
        "ada's session ended"
    );
    assert_eq!(
        bob.me().await["signed_in"],
        json!(true),
        "bob's session stays"
    );

    let again = act(
        &mut admin,
        json!({ "action": "delete", "account": ada_id, "name": "ada" }),
    )
    .await;
    assert!(
        again.status < 500,
        "a second delete is refused cleanly: {} {}",
        again.status,
        again.body
    );
    assert!(!listed(&rows(&mut admin).await, "ada"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c35_operator_delete_needs_the_confirm_and_the_id() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");
    let data = cloud.data();

    let (code, _, _) = command(&data, &format!("delete-account {ada_id}")).await;
    assert_ne!(code, 0, "without --confirm nothing is deleted");
    assert!(
        listed(&rows(&mut admin).await, "ada"),
        "the account is still there"
    );
    assert!(admitted_as(&base, 1, ADA_OWN).await, "the room still works");

    let (code, out, err) = command(
        &data,
        &format!("delete-account {ada_id} --confirm {ada_id}"),
    )
    .await;
    assert_eq!(code, 0, "stdout: {out} stderr: {err}");
    assert!(out.contains("Deleted"), "{out}");
    assert!(
        is_deleted(refusal_as(&base, 9, ADA_OWN).await),
        "the room is refused as deleted"
    );
}

async fn stale_or_other_test(claims_auth_time: Option<u64>, other: bool) -> String {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    if other {
        provider.script(|s| s.who = Who::new("subject-9", "eve"));
    }
    if let Some(at) = claims_auth_time {
        let f: Arc<dyn Fn(&mut Value) + Send + Sync> =
            Arc::new(move |c: &mut Value| c["auth_time"] = json!(at));
        provider.script(|s| s.claims = Some(f));
    }
    let fragment = self_delete(&mut ada, "ada").await;
    // Nothing is deleted by a refused self-deletion.
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    assert!(
        listed(&rows(&mut admin).await, "ada"),
        "a refused self-deletion deletes nothing"
    );
    assert!(admitted_as(&base, 1, ADA_OWN).await, "the room still works");
    fragment
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c36_self_delete_refuses_a_stale_sign_in() {
    let stale = now_secs() - 3600;
    let fragment = stale_or_other_test(Some(stale), false).await;
    assert_eq!(fragment, "delete=not-fresh&provider=test");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c36_self_delete_refuses_another_identity() {
    let fragment = stale_or_other_test(None, true).await;
    assert_eq!(fragment, "delete=other-account&provider=test");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c36_self_delete_with_a_fresh_sign_in_deletes_rooms() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "subject-2", "bob").await;
    let _a = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let _b = owned_room(&base, &mut bob, 2, BOB_OWN, &[]).await;
    provider.script(|s| s.who = Who::new("subject-1", "ada"));
    let fragment = self_delete(&mut ada, "ada").await;
    assert_eq!(fragment, "delete=deleted&provider=test");
    assert_eq!(
        ada.me().await["signed_in"],
        json!(false),
        "the session is cleared"
    );
    assert!(
        is_deleted(refusal_as(&base, 9, ADA_OWN).await),
        "the room is refused as deleted"
    );
    assert!(
        admitted_as(&base, 2, BOB_OWN).await,
        "bob's room is untouched"
    );
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    assert!(
        !listed(&rows(&mut admin).await, "ada"),
        "the account is gone"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c24_allow_creates_exactly_the_refused_identity_once() {
    let (provider, cloud) = cloud_with(Login::Optional, false, true).await;
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let before = rows(&mut admin).await.len();

    provider.script(|s| s.who = Who::new("subject-3", "carol"));
    let mut carol = cloud.browser();
    let refused = carol.signin("test").await.fragment();
    assert!(
        refused.starts_with("signin=refused&provider=test&ref="),
        "{refused}"
    );
    let reference = refused.split("ref=").nth(1).unwrap().to_owned();
    assert_eq!(
        rows(&mut admin).await.len(),
        before,
        "a refusal creates no account"
    );

    let allowed = admin
        .post("/api/admin/allow", &json!({ "ref": reference }).to_string())
        .await;
    assert_eq!(allowed.status, 200, "{}", allowed.body);
    let after = rows(&mut admin).await;
    assert_eq!(after.len(), before + 1, "exactly one account is created");
    assert!(listed(&after, "carol"));

    let again = admin
        .post("/api/admin/allow", &json!({ "ref": reference }).to_string())
        .await;
    assert!(
        (400..500).contains(&again.status),
        "a second allow is refused: {}",
        again.status
    );
    let unknown = admin.post("/api/admin/allow", r#"{"ref":"ZZZZ"}"#).await;
    assert!(
        (400..500).contains(&unknown.status),
        "an unlisted reference is refused"
    );
    assert_eq!(
        rows(&mut admin).await.len(),
        before + 1,
        "still one new account"
    );

    let mut carol_again = cloud.browser();
    let fragment = carol_again.signin("test").await.fragment();
    assert_eq!(
        fragment, "signin=ok&provider=test",
        "the person can sign in now"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c28_c29_switch_to_required_reports_unlinked_rooms_and_keeps_them_in_grace() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _linked = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let _anon_1 = anon_room(&base, 31, ANON_1).await;
    let _anon_2 = anon_room(&base, 32, ANON_2).await;

    let overview = admin
        .send("GET", "/api/admin/overview", &[], "")
        .await
        .json();
    assert_eq!(overview["rooms"]["total"], 3, "{overview}");
    assert_eq!(overview["rooms"]["unlinked"], 2, "{overview}");

    let switch = admin
        .post(
            "/api/admin/settings",
            r#"{"key":"login","value":"required"}"#,
        )
        .await;
    assert_eq!(switch.status, 200, "{}", switch.body);
    assert!(
        admitted_as(&base, 31, ANON_1).await,
        "an unlinked room keeps syncing in the grace"
    );
    assert!(
        admitted_as(&base, 1, ADA_OWN).await,
        "a linked room keeps syncing"
    );

    let back = admin
        .post(
            "/api/admin/settings",
            r#"{"key":"login","value":"optional"}"#,
        )
        .await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert!(
        admitted_as(&base, 32, ANON_2).await,
        "switching back restores today's behaviour"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c37_admin_paths_answer_like_an_unknown_path() {
    let (provider, mut cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let _ada_id = row_id(&rows(&mut admin).await, "ada");

    let mut nobody = cloud.browser();
    for (method, path, body) in ADMIN_CALLS {
        same_as_unknown(&mut nobody, method, path, body).await;
        same_as_unknown(&mut ada, method, path, body).await;
    }
    assert!(
        !listed(&rows(&mut admin).await, "nobody"),
        "the regular user changed nothing"
    );

    // The admin's window: after a restart his sign-in is "renew" and every admin path is the 404.
    cloud.stop().await;
    cloud.boot().await;
    admin.addr = cloud.addr;
    assert_eq!(admin.me().await["admin"], "renew");
    for (method, path, body) in ADMIN_CALLS {
        same_as_unknown(&mut admin, method, path, body).await;
    }
    let fresh = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut fresh = fresh;
    assert_eq!(fresh.me().await["admin"], "active");
    let reply = fresh.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(reply.status, 200, "a new sign-in restores the view");

    // Login off: every /api path answers the 404 with no cookie.
    let (_off_provider, off) = cloud_with(Login::Off, false, true).await;
    let mut anyone = off.browser();
    for (method, path, body) in ADMIN_CALLS {
        same_as_unknown(&mut anyone, method, path, body).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c37_users_see_only_their_own_account() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "subject-2", "bob").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");

    let bob_account = bob.send("GET", "/api/account", &[], "").await;
    assert_eq!(bob_account.status, 200, "{}", bob_account.body);
    assert_eq!(
        bob_account.json()["rooms"],
        0,
        "bob has no rooms: {}",
        bob_account.body
    );
    assert!(
        !bob_account.body.contains(&ada_id),
        "bob's answer names no other account"
    );
    assert!(
        !bob_account.body.contains("ada"),
        "bob's answer names no other person"
    );
    let bob_me = bob.me().await;
    assert_eq!(bob_me["display_name"], "bob", "{bob_me}");

    let ada_account = ada.send("GET", "/api/account", &[], "").await;
    assert!(
        ada_account.json()["rooms"].as_u64().unwrap() >= 1,
        "{}",
        ada_account.body
    );

    let mut nobody = cloud.browser();
    let answer = nobody.send("GET", "/api/account", &[], "").await;
    assert_eq!(answer.status, 401, "no account without a session");
    let me = nobody.me().await;
    assert_eq!(me["signed_in"], false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_csrf_admin_routes_and_account_delete_refuse_foreign_origin() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");
    let overview_before = admin.send("GET", "/api/admin/overview", &[], "").await.body;
    let rows_before = rows(&mut admin).await;

    let bodies = [
        (
            "/api/admin/settings",
            r#"{"key":"login","value":"required"}"#.to_owned(),
        ),
        (
            "/api/admin/account",
            json!({ "action": "disable", "account": ada_id }).to_string(),
        ),
        ("/api/admin/allow", r#"{"ref":"ZZZZ"}"#.to_owned()),
        ("/api/account/delete", r#"{"name":"ada"}"#.to_owned()),
    ];
    for origin in [Some(EVIL), None] {
        for (path, body) in &bodies {
            let headers: Vec<(&str, &str)> = match origin {
                Some(o) => vec![("Content-Type", "application/json"), ("Origin", o)],
                None => vec![("Content-Type", "application/json")],
            };
            let reply = ada.send("POST", path, &headers, body).await;
            assert!(
                reply.status >= 400,
                "{path} with {origin:?} answered {}",
                reply.status
            );
            assert!(
                reply
                    .header("location")
                    .is_none_or(|l| !l.contains("#delete=")),
                "no redirect with a result for {path}"
            );
        }
        let admin_reply = admin
            .send(
                "POST",
                "/api/admin/settings",
                &[
                    ("Content-Type", "application/json"),
                    ("Origin", origin.unwrap_or(EVIL)),
                ],
                r#"{"key":"login","value":"required"}"#,
            )
            .await;
        assert!(
            admin_reply.status >= 400,
            "an admin with a foreign origin answered {}",
            admin_reply.status
        );
    }
    assert_eq!(
        admin.send("GET", "/api/admin/overview", &[], "").await.body,
        overview_before,
        "the settings did not change"
    );
    assert_eq!(
        rows(&mut admin).await,
        rows_before,
        "the accounts did not change"
    );
    assert_eq!(
        ada.me().await["signed_in"],
        json!(true),
        "ada's session is not ended by the forgery"
    );
    assert!(
        admitted_as(&base, 1, ADA_OWN).await,
        "ada's room is not deleted by the forgery"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c22_admin_cannot_add_provider_admin_or_login_off() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");
    let overview_before = admin.send("GET", "/api/admin/overview", &[], "").await.body;

    for body in [
        r#"{"key":"login","value":"off"}"#,
        r#"{"provider":{"id":"evil","issuer":"https://evil.example","client_id":"x"}}"#,
        r#"{"admin":"subject-1"}"#,
    ] {
        let reply = admin.post("/api/admin/settings", body).await;
        assert!(
            reply.status >= 400,
            "settings {body} answered {}",
            reply.status
        );
    }
    for body in [
        json!({ "action": "admin", "account": ada_id }),
        json!({ "action": "promote", "account": ada_id }),
        json!({ "action": "add-provider", "account": ada_id }),
    ] {
        let reply = act(&mut admin, body.clone()).await;
        assert!(reply.status >= 400, "{body} answered {}", reply.status);
    }
    assert_eq!(
        admin.send("GET", "/api/admin/overview", &[], "").await.body,
        overview_before,
        "nothing changed"
    );
    assert_eq!(ada.me().await["admin"], "none", "ada did not become admin");
    assert_ne!(ada.me().await["admin"], json!("active"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c111_nobody_named_means_nobody_admin() {
    let (provider, cloud) = cloud_with(Login::Optional, true, false).await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    assert_eq!(ada.me().await["admin"], "none");
    let reply = ada.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(
        reply.status, 404,
        "an admin function is not there for a user"
    );
    assert!(
        cloud.log_text().contains("no admin named"),
        "the console says so"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c111_removed_name_loses_admin_at_restart() {
    let (provider, mut cloud) = cloud_with(Login::Optional, true, true).await;
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    assert_eq!(rows(&mut admin).await.len(), 1, "the admin sees the list");

    let path = cloud.dir.path().join("cloud.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("root-sub"), "{text}");
    std::fs::write(&path, text.replace(ADMIN, "")).unwrap();
    cloud.stop().await;
    cloud.boot().await;
    admin.addr = cloud.addr;
    let reply = admin.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(
        reply.status, 404,
        "a name removed from the file loses admin at the restart"
    );
    assert_ne!(admin.me().await["admin"], json!("active"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_c110_operator_refuses_login_without_a_provider() {
    let cloud = Cloud::start_with(&[], "", settings(Login::Optional, false)).await;
    let data = cloud.data();
    for words in ["settings set login required", "settings set login optional"] {
        let (code, out, err) = command(&data, words).await;
        assert_ne!(code, 0, "{words} is refused");
        assert!(
            format!("{out}{err}").contains("configure an OpenID provider first"),
            "{words}: {out} {err}"
        );
    }
    let (_, settings_text, _) = command(&data, "settings").await;
    assert!(
        settings_text.contains("off"),
        "login stays off: {settings_text}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_crash_resume_finishes_a_deletion_the_read_only_tombstones_stopped() {
    let (provider, mut cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");
    // A room deletion commits with its tombstone: a read-only tombstones directory stops it.
    let tombstones = cloud.data().join("tombstones");
    std::fs::create_dir_all(&tombstones).unwrap();
    std::fs::set_permissions(&tombstones, std::fs::Permissions::from_mode(0o500)).unwrap();
    let (code, out, err) = command(
        &cloud.data(),
        &format!("delete-account {ada_id} --confirm {ada_id}"),
    )
    .await;
    std::fs::set_permissions(&tombstones, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_ne!(
        code, 0,
        "a failed room deletion is not reported as done: {out} {err}"
    );
    let (_, listing, _) = command(&cloud.data(), "accounts").await;
    assert!(
        listing.contains("deleting"),
        "the account stays in state deleting: {listing}"
    );
    assert!(
        !cloud
            .data()
            .join("tombstones")
            .join(room_hex(ADA_OWN))
            .exists(),
        "the room has no tombstone yet"
    );

    cloud.stop().await;
    cloud.boot().await;
    admin.addr = cloud.addr;
    let base = url(&cloud);
    let line = format!("account {ada_id}: deletion finished");
    let mut finished = false;
    for _ in 0..100 {
        if cloud.log_text().contains(&line) {
            finished = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(finished, "the start prints `{line}`");
    let (_, listing, _) = command(&cloud.data(), "accounts").await;
    assert!(!listing.contains("ada"), "the account is gone: {listing}");
    assert!(
        is_deleted(refusal_as(&base, 9, ADA_OWN).await),
        "the room is refused as deleted"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_nothing_secret_in_data_log_or_audit_and_no_mail_or_password() {
    let (provider, cloud) = cloud_with(Login::Optional, true, true).await;
    let base = url(&cloud);
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let _room = owned_room(&base, &mut ada, 1, ADA_OWN, &[]).await;
    let ada_id = row_id(&rows(&mut admin).await, "ada");
    act(
        &mut admin,
        json!({ "action": "disable", "account": ada_id }),
    )
    .await;
    act(&mut admin, json!({ "action": "enable", "account": ada_id })).await;
    ada.post("/api/signout", "{}").await;
    let admin_cookie = admin
        .jar
        .get("__Host-curvyo-session")
        .cloned()
        .unwrap_or_default();
    assert!(admin_cookie.len() >= 40, "the admin holds a session cookie");

    let everything = cloud.everything();
    for secret in provider.secrets() {
        if secret.len() >= 8 {
            assert!(
                !everything.contains(&secret),
                "a provider secret is stored or logged: {}...",
                &secret[..8]
            );
        }
    }
    assert!(
        !everything.contains(CLIENT_SECRET),
        "the client secret is stored or logged"
    );
    assert!(
        !everything.contains(&admin_cookie),
        "a session token is stored or logged"
    );
    assert!(
        !everything.contains("ada@example.org"),
        "an e-mail address is stored or logged"
    );
    assert!(
        !everything.to_ascii_lowercase().contains("password"),
        "no password is stored"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2b_audit_names_each_admin_action() {
    let (provider, cloud) = cloud_with(Login::Optional, false, true).await;
    let mut admin = signin_as(&cloud, &provider, "root-sub", "root").await;
    let admin_id = row_id(&rows(&mut admin).await, "root");

    provider.script(|s| s.who = Who::new("subject-3", "carol"));
    let mut carol = cloud.browser();
    let refused = carol.signin("test").await.fragment();
    let reference = refused.split("ref=").nth(1).unwrap().to_owned();
    admin
        .post(
            "/api/admin/settings",
            r#"{"key":"login","value":"required"}"#,
        )
        .await;
    admin
        .post(
            "/api/admin/settings",
            r#"{"key":"login","value":"optional"}"#,
        )
        .await;
    admin
        .post("/api/admin/allow", &json!({ "ref": reference }).to_string())
        .await;
    let carol_id = row_id(&rows(&mut admin).await, "carol");
    act(
        &mut admin,
        json!({ "action": "disable", "account": carol_id }),
    )
    .await;
    act(
        &mut admin,
        json!({ "action": "enable", "account": carol_id }),
    )
    .await;
    command(&cloud.data(), &format!("quota {carol_id} 5GB")).await;
    let (code, _, _) = command(
        &cloud.data(),
        &format!("delete-account {carol_id} --confirm {carol_id}"),
    )
    .await;
    assert_eq!(code, 0, "the operator's delete");

    let audit = cloud.audit();
    let mut faults = Vec::new();
    for event in [
        "settings-set",
        "account-allowed",
        "account-disable",
        "account-enable",
        "account-quota",
        "account-deleted",
    ] {
        match audit.lines().find(|l| l.contains(event)) {
            None => faults.push(format!("no line names {event}")),
            Some(line) => {
                if !(line.contains(&admin_id) || line.contains(&carol_id)) {
                    faults.push(format!("no acting account on the {event} line: {line}"));
                }
                if !line.contains("20") {
                    faults.push(format!("no time on the {event} line: {line}"));
                }
            }
        }
    }
    assert!(
        faults.is_empty(),
        "audit faults:\n{}\n--- audit:\n{audit}",
        faults.join("\n")
    );
}
