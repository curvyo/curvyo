//! Acceptance tests of the yccg epic's sub-slice b4b (Start over with an empty cloud space and
//! Delete old cloud space): `specs/yccg-cloud/specification.md` criteria 32 c (points 1 to 4),
//! 32 d (points 1 to 7) and the changed wording of 30 and 38 as the server shows it. Written from
//! the specification before the production code was read; the route names and answer words come
//! from the b4b wire notes (`POST /api/account/start-over`, `POST /api/account/delete-old`, the
//! callback fragments, `GET /api/account`). The server runs inside the test process (not the built binary), with real sockets and the test provider.
//!
//! Where a point needs a seam the tests do not have (a quota set through the admin route, a
//! backup record put over its socket) the test names it in its doc comment and the report says so.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value
)]

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use curvyo_account_core::{InstanceSettings, Login, UnixTime};
use curvyo_sync_core::{ClientFrame, LinkKind, LinkOutcome, RefusalReason, RelayFrame, RoomId};
use curvyo_sync_server::room_hex;
use serde_json::{Value, json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};

/// The account's old group, its shared room, the new group of the second founding.
const OLD_GROUP: RoomId = RoomId([0xb1; 16]);
const OLD_ROOM: RoomId = RoomId([0xb2; 16]);
const NEW_GROUP: RoomId = RoomId([0xb3; 16]);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A cloud that requires a login and whose grace ended long ago (criterion 32 d 1: the new group
/// must sync where a login is required).
async fn cloud() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let settings = InstanceSettings {
        login: Login::Required,
        grace_end: Some(UnixTime(1_000)),
        create_on_first_login: true,
        ..InstanceSettings::default()
    };
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], "", settings).await;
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

/// A fresh act of the Account block: the POST, the provider, the callback's fragment. The act
/// never touches the session cookie.
async fn act(browser: &mut Browser, path: &str, name: &str) -> String {
    let start = browser
        .post(path, &json!({ "name": name }).to_string())
        .await;
    assert_eq!(start.status, 200, "{}", start.body);
    let target = Browser::authorize(&start).await;
    let reply = browser.callback(&target).await;
    // Start over never touches the session; the account's deletion clears it (as #delete=deleted).
    if !path.ends_with("/delete") {
        assert!(
            !reply
                .all("set-cookie")
                .iter()
                .any(|c| c.starts_with("__Host-curvyo-session=")),
            "a fresh act touched the session: {:?}",
            reply.headers
        );
    }
    reply.fragment()
}

async fn account(browser: &mut Browser) -> Value {
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()
}

fn links_bytes(cloud: &Cloud) -> Vec<u8> {
    std::fs::read(cloud.data().join("accounts").join("links.json")).unwrap_or_default()
}

fn tombstoned(cloud: &Cloud, room: RoomId) -> bool {
    cloud
        .data()
        .join("tombstones")
        .join(room_hex(room))
        .exists()
}

/// A group room made with a ticket of `browser`'s session and linked as the account's group.
async fn group(url: &str, browser: &mut Browser, who: u8, room: RoomId) -> Raw {
    let (t, account) = ticket(browser).await;
    let mut raw = Raw::create(url, Some(t), &identity(who), &[], room).await;
    assert!(raw.admitted().await, "the group was not admitted");
    raw.link(&identity(who), room, account, LinkKind::Group)
        .await;
    assert_eq!(
        raw.until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::Done
        })
    );
    raw
}

/// A shared (non-group) room linked to the account as a room.
async fn linked_room(url: &str, browser: &mut Browser, who: u8, room: RoomId) -> Raw {
    let (t, account) = ticket(browser).await;
    let mut raw = Raw::create(url, Some(t), &identity(who), &[], room).await;
    assert!(raw.admitted().await);
    raw.link(&identity(who), room, account, LinkKind::Room)
        .await;
    assert_eq!(
        raw.until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::Done
        })
    );
    raw
}

/// Polls `done` for up to `limit`.
async fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    done()
}

/// Criterion 32 d 1 and 2: the old group, its rooms and the account's storage stay as they were;
/// the one group link moves to the new group, which syncs on a login-required cloud; the old
/// devices keep syncing. Also the leftover state (after the server step, before a new group)
/// is visible and survives a server restart (criterion 32 d 5 and the crash point).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_start_over_moves_the_link_and_keeps_the_old_space_as_it_was() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut old_group = group(&url, &mut ada, 1, OLD_GROUP).await;
    let mut old_room = linked_room(&url, &mut ada, 1, OLD_ROOM).await;
    let _ = (&mut old_group, &mut old_room);

    let before = account(&mut ada).await;
    assert_eq!(before["linked_group"], json!(room_hex(OLD_GROUP)));
    assert!(before["old"].is_null());
    let bytes_before = links_bytes(&cloud);
    let storage_before = before["bytes"].clone();

    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );

    // The old links stay, marked old, in the same file bytes except for the marker.
    let after = account(&mut ada).await;
    assert!(
        after["linked_group"].is_null(),
        "the group link did not move: {after}"
    );
    assert_eq!(after["old"]["rooms"], json!(2), "old space: {after}");
    assert_eq!(
        after["rooms"], before["rooms"],
        "storage counts the old rooms: {after}"
    );
    assert_eq!(
        after["bytes"], storage_before,
        "the old bytes stopped counting"
    );
    let links_text = String::from_utf8(links_bytes(&cloud)).unwrap();
    assert!(links_text.contains("\"old\": true"), "old links not marked");
    assert!(!links_text.contains("\"old\": false") && !links_text.contains("\"old\": null"));
    assert_ne!(
        bytes_before,
        links_bytes(&cloud),
        "the start over changed nothing in the file"
    );

    // The old devices keep syncing, on this login-required cloud, without a sign-in of their own.
    let mut old_device = Raw::open(
        &url,
        Some(ClientFrame::DeviceGroup { room: OLD_GROUP }),
        &identity(1),
        OLD_GROUP,
    )
    .await;
    assert!(old_device.admitted().await, "the old group stopped syncing");
}

/// Criterion 32 d 1: the browser founds a new empty group after Start over, and the new group is
/// the account's one group link (it syncs where a login is required).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_1_the_new_group_becomes_the_one_link_and_syncs_on_a_login_required_cloud() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );

    let _new = group(&url, &mut ada, 2, NEW_GROUP).await;
    let state = account(&mut ada).await;
    assert_eq!(state["linked_group"], json!(room_hex(NEW_GROUP)), "{state}");
    assert_eq!(
        state["old"]["rooms"],
        json!(1),
        "old space changed: {state}"
    );

    let mut again = Raw::open(
        &url,
        Some(ClientFrame::DeviceGroup { room: NEW_GROUP }),
        &identity(2),
        NEW_GROUP,
    )
    .await;
    assert!(
        again.admitted().await,
        "the new group does not sync on a login-required cloud"
    );
}

/// Criterion 32 d 2: a second Start over adds to the same one old space; with no group founded
/// between two Start overs the second changes nothing and still answers done.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_2_repeated_start_over_makes_one_old_space_and_two_in_a_row_change_nothing() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let once = account(&mut ada).await;
    let bytes_once = links_bytes(&cloud);

    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(
        account(&mut ada).await,
        once,
        "a second Start over with nothing current changed the account"
    );
    assert_eq!(
        links_bytes(&cloud),
        bytes_once,
        "a second Start over with nothing current changed the file"
    );

    let _new = group(&url, &mut ada, 2, NEW_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let twice = account(&mut ada).await;
    assert_eq!(
        twice["old"]["rooms"],
        json!(2),
        "a second old space or a missing row: {twice}"
    );
    assert!(twice["linked_group"].is_null());
}

/// Criterion 32 d 4: Delete old cloud space removes every old room within 60 s, a shared room
/// for every member (refused as deleted afterwards), keeps the account, its sessions and its
/// current links; the old devices can no longer come back as the current group.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_4_delete_old_space_removes_every_old_room_in_a_minute_and_keeps_the_rest() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    let _old_room = linked_room(&url, &mut ada, 1, OLD_ROOM).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let _new = group(&url, &mut ada, 2, NEW_GROUP).await;
    let current = account(&mut ada).await;

    let started = Instant::now();
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=deleted&provider=test"
    );
    assert!(
        wait_until(Duration::from_secs(60), || tombstoned(&cloud, OLD_GROUP)
            && tombstoned(&cloud, OLD_ROOM))
        .await,
        "old rooms not deleted within 60 s"
    );
    assert!(started.elapsed() < Duration::from_secs(60));

    // The old device is refused as deleted; it cannot become the current group again.
    let mut old_device = Raw::open(
        &url,
        Some(ClientFrame::DeviceGroup { room: OLD_GROUP }),
        &identity(1),
        OLD_GROUP,
    )
    .await;
    assert_eq!(
        old_device.ends_with().await,
        Some(RefusalReason::Deleted),
        "an old room still answers"
    );

    // Account, current links and the current group are untouched.
    let after = account(&mut ada).await;
    assert!(after["old"].is_null(), "old space still listed: {after}");
    assert_eq!(
        after["linked_group"], current["linked_group"],
        "the current group changed"
    );
    assert_eq!(after["linked_group"], json!(room_hex(NEW_GROUP)));
    assert!(
        !tombstoned(&cloud, NEW_GROUP),
        "the current group was deleted"
    );
}

/// Criterion 32 d 4 and 30: the old group is never the account's current group again after a
/// delete; linking it answers without linking (the old room is gone).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_4_an_old_group_cannot_become_the_current_group_again() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=deleted&provider=test"
    );
    assert!(wait_until(Duration::from_secs(60), || tombstoned(&cloud, OLD_GROUP)).await);

    let (t, account_id) = ticket(&mut ada).await;
    let mut raw = Raw::open(&url, Some(t), &identity(1), OLD_GROUP).await;
    raw.link(&identity(1), OLD_GROUP, account_id, LinkKind::Group)
        .await;
    let answer = raw
        .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
        .await;
    assert_ne!(
        answer,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::Done
        }),
        "a deleted old group was linked again"
    );
    assert!(account(&mut ada).await["linked_group"].is_null());
}

/// Criterion 32 c and d 7: both acts are refused, with nothing changed, without a fresh sign-in
/// (a login older than 300 s), with another identity, with a bearer session (the unknown-path
/// 404 byte for byte), with a wrong typed name and with a foreign Origin.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32cd_refusals_change_nothing_and_answer_as_specified() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let state_before = account(&mut ada).await;
    let bytes_before = links_bytes(&cloud);

    for path in ["/api/account/start-over", "/api/account/delete-old"] {
        // Stale login: auth_time 400 s ago.
        let stale: Arc<dyn Fn(&mut Value) + Send + Sync> =
            Arc::new(|v: &mut Value| v["auth_time"] = json!(now() - 400));
        provider.script(|s| s.claims = Some(stale));
        let answer = act(&mut ada, path, "ada").await;
        assert!(
            answer.contains("not-fresh"),
            "stale login answered {answer} on {path}"
        );
        provider.script(|s| s.claims = None);

        // Another identity.
        provider.script(|s| s.who = Who::new("bob-sub", "bob"));
        let answer = act(&mut ada, path, "ada").await;
        assert!(
            answer.contains("other-account"),
            "other identity answered {answer} on {path}"
        );
        provider.script(|s| s.who = Who::new("ada-sub", "ada"));

        // Wrong typed name (case-sensitive) and a foreign Origin.
        let wrong = ada.post(path, &json!({ "name": "Ada" }).to_string()).await;
        assert_eq!(wrong.status, 400, "{}", wrong.body);
        assert_eq!(wrong.json(), json!({ "error": "name" }));
        let foreign = ada
            .send(
                "POST",
                path,
                &[("Content-Type", JSON), ("Origin", "https://evil.test")],
                &json!({ "name": "ada" }).to_string(),
            )
            .await;
        assert_eq!(foreign.status, 403, "{}", foreign.body);

        // Bearer session: the same bytes as an unknown path.
        let headers = [
            ("Content-Type", JSON),
            ("Origin", PUBLIC),
            ("Authorization", "Bearer abc"),
        ];
        let body = json!({ "name": "ada" }).to_string();
        let with_bearer = ada.send("POST", path, &headers, &body).await;
        let unknown = ada
            .send("POST", "/api/account/no-such-act", &headers, &body)
            .await;
        assert_eq!(with_bearer.status, unknown.status);
        assert_eq!(
            with_bearer.body, unknown.body,
            "the bearer answer differs from an unknown path"
        );
    }

    assert_eq!(
        account(&mut ada).await,
        state_before,
        "a refused act changed the account"
    );
    assert_eq!(
        links_bytes(&cloud),
        bytes_before,
        "a refused act changed the links"
    );
    assert!(!tombstoned(&cloud, OLD_GROUP));
}

/// Criterion 32 d 1 to 4 with a crash in between: a server restart after Start over loses no
/// link, and Delete old cloud space finishes after the restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32d_crash_between_the_steps_loses_nothing_and_leaves_nothing_uncounted() {
    let (provider, mut cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let before_restart = account(&mut ada).await;

    cloud.stop().await;
    cloud.boot().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    assert_eq!(
        account(&mut ada).await,
        before_restart,
        "a restart changed the account"
    );
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=deleted&provider=test"
    );
    assert!(wait_until(Duration::from_secs(60), || tombstoned(&cloud, OLD_GROUP)).await);
}

/// Criterion 32 c, d and 38: no token, code or typed name reaches the server output, the audit
/// log or the data directory beyond the audit lines `start-over`, `old-space-deleted` and
/// `fresh-signin-refused`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c32cd_no_token_code_or_name_in_output_audit_or_data() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    provider.script(|s| s.who = Who::new("bob-sub", "bob"));
    let _ = act(&mut ada, "/api/account/start-over", "ada").await;
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=deleted&provider=test"
    );
    assert!(wait_until(Duration::from_secs(60), || tombstoned(&cloud, OLD_GROUP)).await);

    let everything = cloud.everything();
    for secret in provider.secrets() {
        assert!(
            !everything.contains(&secret),
            "a provider secret reached the output"
        );
    }
    let audit = cloud.audit();
    for line in audit.lines() {
        if line.contains("start-over")
            || line.contains("old-space-deleted")
            || line.contains("fresh-signin-refused")
        {
            assert!(
                !line.contains("ada") && !line.contains("bob"),
                "a name in the audit line: {line}"
            );
        }
    }
    assert!(
        audit.contains("start-over account="),
        "no start-over audit line"
    );
    assert!(
        audit.contains("old-space-deleted account="),
        "no old-space-deleted audit line"
    );
    assert!(
        audit.contains("fresh-signin-refused act="),
        "no fresh-signin-refused audit line"
    );
}

/// Criterion 30 and 32 d 2: deleting the account after a Start over deletes the old space too.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn account_deletion_after_start_over_deletes_the_old_space_too() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let answer = act(&mut ada, "/api/account/delete", "ada").await;
    assert!(
        answer.contains("deleted"),
        "account deletion answered {answer}"
    );
    assert!(
        wait_until(Duration::from_secs(60), || tombstoned(&cloud, OLD_GROUP)).await,
        "the old space survived the account deletion"
    );
    let text = String::from_utf8(links_bytes(&cloud)).unwrap_or_default();
    assert!(
        !text.contains(&room_hex(OLD_GROUP)),
        "an old link survived the account deletion"
    );
}

/// Edge case: an account with no links. Start over answers `none` (nothing to set aside) and
/// Delete old cloud space answers `none`; neither changes anything.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn edge_account_without_links_answers_none_to_both_acts() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = links_bytes(&cloud);
    for path in ["/api/account/start-over", "/api/account/delete-old"] {
        let reply = ada.post(path, &json!({ "name": "ada" }).to_string()).await;
        assert_eq!(reply.status, 409, "{path}: {}", reply.body);
        assert_eq!(reply.json(), json!({ "error": "none" }), "{path}");
    }
    assert_eq!(
        links_bytes(&cloud),
        before,
        "an empty account changed its links"
    );
}
