//! Acceptance tests of yccg PR c1b "Start in this browser": `specs/yccg-cloud/specification.md`
//! criterion 133 a to e as the server shows it (`POST /api/account/found`, the callback fragment
//! `#found=<outcome>`, `POST /api/account/confirmed` with body `{"act":"found"}` or
//! `{"act":"start-over"}`, answering `200 {"ok":true}` once and `409 {"error":"none"}` otherwise),
//! and the server parts of 32 d 7 and 44a. Written from the specification and ADR k68q's note of
//! 2026-12-22 before the production code was read. Every refusal asserts its exact status and error.
//!
//! Not reached here: the 300 s expiry of the confirmation (no clock seam on the route); the browser's
//! own deletion of its empty group room after a lost race (a page step, Proposal).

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
use std::time::{SystemTime, UNIX_EPOCH};

use curvyo_account_core::{InstanceSettings, Login, UnixTime};
use curvyo_sync_core::{LinkKind, LinkOutcome, RelayFrame, RoomId};
use curvyo_sync_server::room_hex;
use serde_json::{Value, json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry, JSON, PUBLIC, Reply};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};

const OLD_GROUP: RoomId = RoomId([0xc1; 16]);
const GROUP_A: RoomId = RoomId([0xc2; 16]);
const GROUP_B: RoomId = RoomId([0xc3; 16]);

/// A root account whose sign-in is the admin window.
const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn login_required() -> InstanceSettings {
    InstanceSettings {
        login: Login::Required,
        grace_end: Some(UnixTime(1_000)),
        create_on_first_login: true,
        ..InstanceSettings::default()
    }
}

async fn new_cloud() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], "", login_required()).await;
    (provider, cloud)
}

async fn new_cloud_with_admin() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, login_required()).await;
    (provider, cloud)
}

/// Signs `sub` in from a fresh browser; the provider then plays `sub` until it is changed.
async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

async fn account(browser: &mut Browser) -> Value {
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()
}

fn links_bytes(cloud: &Cloud) -> Vec<u8> {
    std::fs::read(cloud.data().join("accounts").join("links.json")).unwrap_or_default()
}

/// `POST /api/account/found`; asserts the 200 of a valid start and returns it.
async fn found_begin(browser: &mut Browser) -> Reply {
    let start = browser.post("/api/account/found", "{}").await;
    assert_eq!(start.status, 200, "{}", start.body);
    start
}

/// The provider's step and the callback of an act started by `start`; the fragment.
async fn finish(browser: &mut Browser, start: &Reply) -> String {
    let target = Browser::authorize(start).await;
    browser.callback(&target).await.fragment()
}

/// A whole valid `found` act; the fragment.
async fn found_act(browser: &mut Browser) -> String {
    let start = found_begin(browser).await;
    finish(browser, &start).await
}

/// `POST /api/account/start-over` with a typed name; asserts the 200 and returns it.
async fn start_over_begin(browser: &mut Browser) -> Reply {
    let start = browser
        .post(
            "/api/account/start-over",
            &json!({ "name": "ada" }).to_string(),
        )
        .await;
    assert_eq!(start.status, 200, "{}", start.body);
    start
}

/// `POST /api/account/confirmed` with body `{"act": act}`, the page's headers.
async fn confirm(browser: &mut Browser, act: &str) -> Reply {
    browser
        .post("/api/account/confirmed", &json!({ "act": act }).to_string())
        .await
}

/// The exact refusal of the confirmation: `409 {"error":"none"}`.
fn assert_none(reply: &Reply, what: &str) {
    assert_eq!(reply.status, 409, "{what}: {}", reply.body);
    assert_eq!(reply.json(), json!({ "error": "none" }), "{what}");
}

/// The exact success of the confirmation: `200 {"ok":true}`.
fn assert_confirmed(reply: &Reply, what: &str) {
    assert_eq!(reply.status, 200, "{what}: {}", reply.body);
    assert_eq!(reply.json(), json!({ "ok": true }), "{what}");
}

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

async fn account_id(admin: &mut Browser, name: &str) -> Value {
    let list = admin.send("GET", "/api/admin/accounts", &[], "").await;
    assert_eq!(list.status, 200, "{}", list.body);
    list.json()["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .unwrap_or_else(|| panic!("no account {name}"))["account"]
        .clone()
}

async fn set_quota(root: &mut Browser, name: &str, quota: Value) {
    let id = account_id(root, name).await;
    let reply = root
        .post(
            "/api/admin/account",
            &json!({ "account": id, "action": "quota", "quota": quota }).to_string(),
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// 133 b: the first confirmation of a valid act answers `200 {"ok":true}`, the next one `409 none`;
/// neither route writes a link or changes the account.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133b_confirmed_answers_200_once_and_the_routes_write_no_link() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    assert_eq!(found_act(&mut ada).await, "found=done&provider=test");
    assert_confirmed(&confirm(&mut ada, "found").await, "first confirmation");
    assert_eq!(account(&mut ada).await, before, "the account changed");
    assert_eq!(links_bytes(&cloud), links_before, "a route wrote a link");

    assert_none(&confirm(&mut ada, "found").await, "second confirmation");
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 b and c: a confirmation with no act of this session (no `found` at all, or a `found` whose
/// sign-in never came back) is `409 none`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133bc_confirm_without_an_act_is_409_none_and_changes_nothing() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    assert_none(&confirm(&mut ada, "found").await, "no act");
    let _abandoned = found_begin(&mut ada).await;
    assert_none(
        &confirm(&mut ada, "found").await,
        "an act never called back",
    );
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 b and c: a cancelled provider step is never confirmed.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133c_cancelled_sign_in_is_409_none() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    provider.script(|s| s.approve = false);
    let start = found_begin(&mut ada).await;
    let fragment = finish(&mut ada, &start).await;
    provider.script(|s| s.approve = true);
    assert!(
        !fragment.contains("found=done"),
        "a cancel said done: {fragment}"
    );
    assert_none(&confirm(&mut ada, "found").await, "cancelled");
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 b and 32 d 7: a login older than 300 s is `found=not-fresh`; nothing is confirmed.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133b_stale_sign_in_is_not_fresh_and_409_none() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    let stale: Arc<dyn Fn(&mut Value) + Send + Sync> =
        Arc::new(|v: &mut Value| v["auth_time"] = json!(now() - 400));
    provider.script(|s| s.claims = Some(stale));
    let fragment = found_act(&mut ada).await;
    provider.script(|s| s.claims = None);
    assert_eq!(fragment, "found=not-fresh&provider=test");
    assert_none(&confirm(&mut ada, "found").await, "stale");
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 e and 32 d 7: a provider identity other than the account's own is `found=other-account`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_foreign_identity_is_other_account_and_409_none() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    let start = found_begin(&mut ada).await;
    provider.script(|s| s.who = Who::new("bob-sub", "bob"));
    let fragment = finish(&mut ada, &start).await;
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    assert_eq!(fragment, "found=other-account&provider=test");
    assert_none(&confirm(&mut ada, "found").await, "foreign identity");
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 b, mismatch, both directions. With a group (start-over is valid), a confirmed `found` is
/// `409 none` and the `start-over` act still confirms. With no group, a `start-over` confirmation
/// after a `found` act is `409 none` and the `found` act still confirms.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133b_mismatched_acts_are_409_none_and_each_act_confirms_only_itself() {
    // Direction 1: start-over was begun.
    let (provider, cloud) = new_cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    let start = start_over_begin(&mut ada).await;
    assert_eq!(
        finish(&mut ada, &start).await,
        "start-over=done&provider=test"
    );
    let links_before = links_bytes(&cloud);
    assert_none(&confirm(&mut ada, "found").await, "found after start-over");
    assert_eq!(links_bytes(&cloud), links_before);
    assert_confirmed(&confirm(&mut ada, "start-over").await, "start-over itself");

    // Direction 2: found was begun.
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    assert_eq!(found_act(&mut ada).await, "found=done&provider=test");
    let links_before = links_bytes(&cloud);
    assert_none(
        &confirm(&mut ada, "start-over").await,
        "start-over after found",
    );
    assert_eq!(links_bytes(&cloud), links_before);
    assert_confirmed(&confirm(&mut ada, "found").await, "found itself");
}

/// 133 a and e: an account with a group is refused at the start with `409 linked`; nothing written.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133a_found_is_409_linked_when_the_account_has_a_group() {
    let (provider, cloud) = new_cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    let links_before = links_bytes(&cloud);

    let reply = ada.post("/api/account/found", "{}").await;
    assert_eq!(reply.status, 409, "{}", reply.body);
    assert_eq!(reply.json(), json!({ "error": "linked" }));
    assert!(
        reply.header("location").is_none(),
        "a provider step was offered"
    );
    assert_eq!(links_bytes(&cloud), links_before);
    assert_eq!(
        account(&mut ada).await["linked_group"],
        json!(room_hex(OLD_GROUP))
    );
}

/// 133 a and 32 d 5: an account with an old space is `409 linked` at the start; nothing changes.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133a_found_is_409_linked_while_an_old_space_exists() {
    let (provider, cloud) = new_cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _old = group(&url, &mut ada, 1, OLD_GROUP).await;
    let start = start_over_begin(&mut ada).await;
    assert_eq!(
        finish(&mut ada, &start).await,
        "start-over=done&provider=test"
    );
    let links_before = links_bytes(&cloud);

    let reply = ada.post("/api/account/found", "{}").await;
    assert_eq!(reply.status, 409, "{}", reply.body);
    assert_eq!(reply.json(), json!({ "error": "linked" }));
    assert!(reply.header("location").is_none());
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 e: a group linked elsewhere while this browser is at the provider: `found=linked`, then
/// `409 none`; the link stays the other browser's.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_linked_at_the_callback_is_found_linked_and_409_none() {
    let (provider, cloud) = new_cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut first = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let start = found_begin(&mut first).await;

    let mut second = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _other = group(&url, &mut second, 1, OLD_GROUP).await;
    let links_before = links_bytes(&cloud);

    assert_eq!(
        finish(&mut first, &start).await,
        "found=linked&provider=test"
    );
    assert_none(&confirm(&mut first, "found").await, "linked at callback");
    assert_eq!(links_bytes(&cloud), links_before);
    assert_eq!(
        account(&mut second).await["linked_group"],
        json!(room_hex(OLD_GROUP))
    );
}

/// 133 e (quota at the start): an account with a quota and less than 1 MiB left is `409 full`.
/// 1,000,000 bytes, the smallest quota, always leaves less than 1 MiB.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_found_is_409_full_at_the_start_under_a_quota() {
    let (provider, cloud) = new_cloud_with_admin().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    set_quota(&mut root, "ada", json!(1_000_000)).await;
    let links_before = links_bytes(&cloud);

    let reply = ada.post("/api/account/found", "{}").await;
    assert_eq!(reply.status, 409, "{}", reply.body);
    assert_eq!(reply.json(), json!({ "error": "full" }));
    assert!(reply.header("location").is_none());
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 e (quota at the callback): set after the start; `found=full`, then `409 none`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_full_at_the_callback_is_found_full_and_409_none() {
    let (provider, cloud) = new_cloud_with_admin().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let start = found_begin(&mut ada).await;
    set_quota(&mut root, "ada", json!(1_000_000)).await;
    let links_before = links_bytes(&cloud);

    assert_eq!(finish(&mut ada, &start).await, "found=full&provider=test");
    assert_none(&confirm(&mut ada, "found").await, "full at callback");
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 c and e: another session of the same account, and another account, are `409 none`; the
/// starting session still gets its 200 afterwards.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_only_the_session_that_started_the_act_is_confirmed() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut ada_other = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    // The provider plays ada again for the fresh sign-in of ada's own act.
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    let before = account(&mut ada).await;
    let links_before = links_bytes(&cloud);

    assert_eq!(found_act(&mut ada).await, "found=done&provider=test");
    assert_none(&confirm(&mut ada_other, "found").await, "another session");
    assert_none(&confirm(&mut bob, "found").await, "another account");
    assert_confirmed(&confirm(&mut ada, "found").await, "the starting session");
    assert_eq!(account(&mut ada).await, before);
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 e: a wrong Origin is `403`; a text/plain body is refused as the neighbouring act route
/// refuses it; neither uses up the 200 of a valid act.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133_wrong_origin_or_content_type_is_refused_and_keeps_the_200() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let links_before = links_bytes(&cloud);
    let body = json!({ "act": "found" }).to_string();

    let neighbour = ada
        .send(
            "POST",
            "/api/account/start-over",
            &[("Content-Type", "text/plain"), ("Origin", PUBLIC)],
            &json!({ "name": "ada" }).to_string(),
        )
        .await
        .status;
    for path in ["/api/account/found", "/api/account/confirmed"] {
        let foreign = ada
            .send(
                "POST",
                path,
                &[("Content-Type", JSON), ("Origin", "https://evil.test")],
                "{}",
            )
            .await;
        assert_eq!(foreign.status, 403, "{path}: {}", foreign.body);
        let plain = ada
            .send(
                "POST",
                path,
                &[("Content-Type", "text/plain"), ("Origin", PUBLIC)],
                "{}",
            )
            .await;
        assert_eq!(
            plain.status, neighbour,
            "{path} text/plain differs from the neighbour"
        );
        assert_ne!(plain.status, 200, "{path}");
        assert!(
            plain.header("location").is_none(),
            "{path}: a provider step"
        );
    }
    assert_eq!(links_bytes(&cloud), links_before);

    let start = found_begin(&mut ada).await;
    assert_eq!(finish(&mut ada, &start).await, "found=done&provider=test");
    let foreign = ada
        .send(
            "POST",
            "/api/account/confirmed",
            &[("Content-Type", JSON), ("Origin", "https://evil.test")],
            &body,
        )
        .await;
    assert_eq!(foreign.status, 403, "{}", foreign.body);
    let plain = ada
        .send(
            "POST",
            "/api/account/confirmed",
            &[("Content-Type", "text/plain"), ("Origin", PUBLIC)],
            &body,
        )
        .await;
    assert_eq!(plain.status, neighbour);
    assert_confirmed(&confirm(&mut ada, "found").await, "after the refusals");
}

/// 133 e: an `Authorization` header is `404`, the unknown path's bytes, on both routes; a refused
/// bearer confirmation does not use up the 200.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133_authorization_header_is_404_as_the_unknown_path_and_keeps_the_200() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let headers = [
        ("Content-Type", JSON),
        ("Origin", PUBLIC),
        ("Authorization", "Bearer abc"),
    ];
    let body = json!({ "act": "found" }).to_string();
    let unknown = ada
        .send("POST", "/api/account/no-such-act", &headers, &body)
        .await;
    assert_eq!(unknown.status, 404);
    for path in ["/api/account/found", "/api/account/confirmed"] {
        let with_bearer = ada.send("POST", path, &headers, &body).await;
        assert_eq!(with_bearer.status, 404, "{path}");
        assert_eq!(
            with_bearer.body, unknown.body,
            "{path} differs from unknown"
        );
        assert!(with_bearer.header("location").is_none(), "{path}");
    }

    let start = found_begin(&mut ada).await;
    assert_eq!(finish(&mut ada, &start).await, "found=done&provider=test");
    let with_bearer = ada
        .send("POST", "/api/account/confirmed", &headers, &body)
        .await;
    assert_eq!(with_bearer.status, 404);
    assert_eq!(with_bearer.body, unknown.body);
    assert_confirmed(
        &confirm(&mut ada, "found").await,
        "after the bearer refusal",
    );
}

/// 133 a: with login off there is no account route; both routes answer as an unknown path (404).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133a_login_off_both_routes_are_404_as_the_unknown_path() {
    let provider = Provider::start().await;
    let cloud = Cloud::start_with(
        &[Entry::new("test", &provider)],
        "",
        InstanceSettings::default(),
    )
    .await;
    let mut browser = cloud.browser();
    let headers = [("Content-Type", JSON), ("Origin", PUBLIC)];
    let unknown = browser
        .send("POST", "/api/account/no-such-act", &headers, "{}")
        .await;
    assert_eq!(unknown.status, 404);
    for path in ["/api/account/found", "/api/account/confirmed"] {
        let answer = browser.send("POST", path, &headers, "{}").await;
        assert_eq!(answer.status, 404, "{path}");
        assert_eq!(answer.body, unknown.body, "{path} differs from unknown");
    }
}

/// 133 e: two browsers of one account both confirmed; one group wins the one-link rule, the loser
/// is `linked-account`, the account keeps exactly one group.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133e_two_browsers_at_once_end_with_exactly_one_linked_group() {
    let (provider, cloud) = new_cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut first = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut second = signin_as(&cloud, &provider, "ada-sub", "ada").await;

    let start_first = found_begin(&mut first).await;
    let start_second = found_begin(&mut second).await;
    assert_eq!(
        finish(&mut first, &start_first).await,
        "found=done&provider=test"
    );
    assert_eq!(
        finish(&mut second, &start_second).await,
        "found=done&provider=test"
    );
    assert_confirmed(&confirm(&mut first, "found").await, "first browser");
    assert_confirmed(&confirm(&mut second, "found").await, "second browser");

    let _winner = group(&url, &mut first, 1, GROUP_A).await;

    let (t, account_id) = ticket(&mut second).await;
    let mut loser = Raw::create(&url, Some(t), &identity(2), &[], GROUP_B).await;
    assert!(loser.admitted().await, "the loser's room was not admitted");
    loser
        .link(&identity(2), GROUP_B, account_id, LinkKind::Group)
        .await;
    assert_eq!(
        loser
            .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::LinkedAccount
        }),
        "the second group was linked"
    );

    assert_eq!(
        account(&mut second).await["linked_group"],
        json!(room_hex(GROUP_A))
    );
    // Exactly one `group` link of the account (ADR k68q decision 1). The loser's own room is
    // charged to the account as a `room` link (ADR 0040 19.9 item 4, a debt entry), never a group.
    let file: Value = serde_json::from_slice(&links_bytes(&cloud)).unwrap();
    let groups: Vec<&Value> = file["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "group")
        .collect();
    assert_eq!(groups.len(), 1, "groups in links.json: {file}");
    assert_eq!(groups[0]["room"], json!(room_hex(GROUP_A)), "{file}");
}

/// 133 c: a crafted `#found=done` in a second browser that never started an act is `409 none`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133c_a_crafted_done_in_a_browser_that_did_not_start_is_409_none() {
    let (provider, cloud) = new_cloud().await;
    let mut starter = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut crafted = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _start = found_begin(&mut starter).await;
    let links_before = links_bytes(&cloud);

    assert_none(&confirm(&mut crafted, "found").await, "crafted done");
    assert_eq!(links_bytes(&cloud), links_before);
}

/// 133 b and 32 d 7: a confirmed act whose session then signs out: the old cookie is `401`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133b_confirm_with_the_old_cookie_after_sign_out_is_401() {
    let (provider, cloud) = new_cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    assert_eq!(found_act(&mut ada).await, "found=done&provider=test");
    let old_cookies = ada.jar.clone();
    let signout = ada.post("/api/signout", "{}").await;
    assert_eq!(signout.status, 200, "{}", signout.body);

    let mut stale = Browser {
        addr: cloud.addr,
        jar: old_cookies,
    };
    let reply = confirm(&mut stale, "found").await;
    assert_eq!(reply.status, 401, "{}", reply.body);
}

/// 133 b and 32 d 7: a confirmed act whose account is disabled by the admin: the session's
/// confirmation is `401`, and nothing is linked.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c133b_confirm_after_the_admin_disabled_the_account_is_401() {
    let (provider, cloud) = new_cloud_with_admin().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    assert_eq!(found_act(&mut ada).await, "found=done&provider=test");
    let links_before = links_bytes(&cloud);

    let id = account_id(&mut root, "ada").await;
    let disable = root
        .post(
            "/api/admin/account",
            &json!({ "account": id, "action": "disable" }).to_string(),
        )
        .await;
    assert_eq!(disable.status, 200, "{}", disable.body);

    let reply = confirm(&mut ada, "found").await;
    assert_eq!(reply.status, 401, "{}", reply.body);
    assert_eq!(links_bytes(&cloud), links_before);
}
