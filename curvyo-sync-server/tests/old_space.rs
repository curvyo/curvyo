//! Plan tasks B4b.3 and B4b.4, criteria 30, 32c, 32d, 36, 38 and 39: Start over and Delete old
//! cloud space over real sockets, a real data directory and a scripted provider, on a cloud that
//! requires a login past its grace.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::sync::Arc;

use curvyo_account_core::links_file::{LinksFile, decode_file};
use curvyo_account_core::{InstanceSettings, Login, UnixTime};
use curvyo_crypto_core::{BackupContent, BackupKeys, DocumentId};
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, ClientFrame, LinkKind, LinkOutcome, RefusalReason, RelayFrame,
    RoomId,
};
use curvyo_sync_server::room_hex;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};
use tokio_tungstenite::tungstenite::Message;

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";
const A_GROUP: RoomId = RoomId([0x81; 16]);
const A_OWN: RoomId = RoomId([0x82; 16]);
const A_LATE: RoomId = RoomId([0x83; 16]);
const NEW_GROUP: RoomId = RoomId([0x84; 16]);
const B_GROUP: RoomId = RoomId([0x85; 16]);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A cloud that requires a login and whose grace ended long ago.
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

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

/// A fresh act: the start, the provider, the callback's fragment.
async fn act(browser: &mut Browser, path: &str, name: &str) -> String {
    let start = browser
        .post(path, &json!({ "name": name }).to_string())
        .await;
    assert_eq!(start.status, 200, "{}", start.body);
    let target = Browser::authorize(&start).await;
    let reply = browser.callback(&target).await;
    assert!(
        !reply
            .all("set-cookie")
            .iter()
            .any(|c| c.starts_with("__Host-curvyo-session=")),
        "no fresh act touches the session: {:?}",
        reply.headers
    );
    reply.fragment()
}

async fn account(browser: &mut Browser) -> Value {
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()
}

fn links(cloud: &Cloud) -> LinksFile {
    decode_file(&std::fs::read_to_string(cloud.data().join("accounts/links.json")).unwrap())
        .unwrap()
}

/// The `old` mark of `room`'s link; `None` when it has none.
fn old_of(cloud: &Cloud, room: RoomId) -> Option<bool> {
    links(cloud)
        .rooms
        .iter()
        .find(|l| l.room.0 == room.0)
        .map(|l| l.old)
}

fn tombstoned(cloud: &Cloud, room: RoomId) -> bool {
    cloud
        .data()
        .join("tombstones")
        .join(room_hex(room))
        .exists()
}

fn named(room: RoomId) -> ClientFrame {
    ClientFrame::DeviceGroup { room }
}

/// A group room made with a ticket and linked as the account's group.
async fn group(url: &str, browser: &mut Browser, who: u8, room: RoomId) -> Raw {
    let (t, account) = ticket(browser).await;
    let mut raw = Raw::create(url, Some(t), &identity(who), &[], room).await;
    assert!(raw.admitted().await);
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

/// A backup record of `n` put without a login and linked to the browser's account.
async fn backup(cloud: &Cloud, browser: &mut Browser, n: u8) {
    let content = BackupContent {
        identity: identity(9).to_entropy(),
        group_room: DocumentId([0x7c; 16]),
        server: "wss://cloud.example.org".to_owned(),
        label: "Firefox".to_owned(),
    };
    let (frame, _) = ticket(browser).await;
    let write = BackupExchange::write(&[n; 32], &content, &[n; 24]).unwrap();
    assert_eq!(
        exchange(cloud, Some(frame), write).await,
        BackupOutcome::Done
    );
    let (frame, account) = ticket(browser).await;
    let writer = BackupKeys::derive(&[n; 32]).writer().clone();
    let link = BackupExchange::link(writer, account);
    assert_eq!(
        exchange(cloud, Some(frame), link).await,
        BackupOutcome::Done
    );
}

async fn exchange(
    cloud: &Cloud,
    first: Option<ClientFrame>,
    mut exchange: BackupExchange,
) -> BackupOutcome {
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{}/", cloud.addr))
        .await
        .unwrap();
    if let Some(frame) = first {
        socket
            .send(Message::Binary(frame.encode().into()))
            .await
            .unwrap();
    }
    socket
        .send(Message::Binary(exchange.first_frame().into()))
        .await
        .unwrap();
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message
            && let Some(answer) = exchange.receive(&bytes)
        {
            socket.send(Message::Binary(answer.into())).await.unwrap();
        }
        if exchange.finished() {
            break;
        }
    }
    exchange.closed();
    exchange.take_outcome().unwrap()
}

/// Criteria 30, 32d (points 1 to 4), 38, 39: Start over sets everything linked aside, the old
/// desktop keeps syncing and acting for the account past the grace, the browser's new group
/// becomes the account's one current group; Delete old cloud space deletes every old room for
/// every member and the old backups, nothing else, and the session stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn start_over_sets_the_space_aside_and_delete_old_removes_it_for_everyone() {
    let (provider, mut cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    let (desktop, bob_device) = (identity(21), identity(22));
    let _ada_group = group(&url, &mut ada, 21, A_GROUP).await;
    let _bob_group = group(&url, &mut bob, 22, B_GROUP).await;
    let (t, _) = ticket(&mut ada).await;
    let mut shared = Raw::create(&url, Some(t), &desktop, &[&bob_device], A_OWN).await;
    assert!(shared.admitted().await);
    drop(shared);
    backup(&cloud, &mut ada, 1).await;
    let before = account(&mut ada).await;
    assert_eq!(before["linked_group"], room_hex(A_GROUP));
    assert_eq!(before["old"], Value::Null);
    let ada_id = ticket(&mut ada).await.1;
    let ada_id = curvyo_account_core::AccountId(ada_id).to_string();

    // Start over: one line, the marks, no room-linked or backup-linked line for them.
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    let linked_lines = cloud.audit().matches("event=room-linked").count();
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert!(cloud.audit().contains(&format!(
        "event=start-over account={ada_id} rooms=2 backups=1\n"
    )));
    assert_eq!(
        cloud.audit().matches("event=room-linked").count(),
        linked_lines
    );
    assert_eq!(old_of(&cloud, A_GROUP), Some(true));
    assert_eq!(old_of(&cloud, A_OWN), Some(true));
    assert_eq!(old_of(&cloud, B_GROUP), Some(false));
    assert!(links(&cloud).backups.iter().all(|b| b.old));
    let after = account(&mut ada).await;
    assert_eq!(after["linked_group"], Value::Null);
    assert_eq!(after["rooms"], 2, "the old rooms are still the account's");
    assert_eq!(after["backups"], json!([]));
    assert_eq!(after["old"]["rooms"], 2);
    assert_eq!(after["old"]["backups"], 1);
    assert_eq!(after["old"]["bytes"], after["bytes"]);
    assert!(after["old"]["last_write"].as_u64().unwrap() > now() - 600);
    assert_eq!(
        after["old"].as_object().unwrap().len(),
        5,
        "numbers and the old groups' ids only: {after}"
    );
    assert_eq!(
        after["old"]["groups"],
        json!([room_hex(A_GROUP)]),
        "the old device group, no other room: {after}"
    );
    // A second press marks nothing and writes no line.
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(cloud.audit().matches("event=start-over ").count(), 1);

    // The old desktop past the grace: it names its old group and acts for the account; its new
    // room belongs to the old space; asking to link its group again is `linked-account`.
    let mut old_desktop = Raw::open(&url, Some(named(A_GROUP)), &desktop, A_OWN).await;
    assert!(old_desktop.admitted().await);
    let mut late = Raw::create(&url, Some(named(A_GROUP)), &desktop, &[], A_LATE).await;
    assert!(late.admitted().await);
    assert!(late.alive().await);
    assert_eq!(old_of(&cloud, A_LATE), Some(true));
    let (t, ada_bytes) = ticket(&mut ada).await;
    let mut relink = Raw::open(&url, Some(t), &desktop, A_GROUP).await;
    assert!(relink.admitted().await);
    relink
        .link(&desktop, A_GROUP, ada_bytes, LinkKind::Group)
        .await;
    assert_eq!(
        relink
            .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::LinkedAccount
        })
    );

    // The browser founds its new group with the session's ticket and links it.
    let _new_group = group(&url, &mut ada, 23, NEW_GROUP).await;
    let current = account(&mut ada).await;
    assert_eq!(current["linked_group"], room_hex(NEW_GROUP));
    assert_eq!(current["old"]["rooms"], 3);

    // A restart keeps the marks.
    drop((old_desktop, late, relink));
    cloud.stop().await;
    cloud.boot().await;
    let url = format!("ws://{}/", cloud.addr);
    ada.addr = cloud.addr;
    assert_eq!(account(&mut ada).await["old"]["rooms"], 3);
    let mut old_desktop = Raw::open(&url, Some(named(A_GROUP)), &desktop, A_OWN).await;
    assert!(old_desktop.admitted().await);
    let mut bob_member = Raw::open(&url, Some(named(B_GROUP)), &bob_device, A_OWN).await;
    assert!(bob_member.admitted().await);

    // Delete old cloud space: every old room, for every member, and the old backup.
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=deleted&provider=test"
    );
    assert!(cloud.audit().contains(&format!(
        "event=old-space-deleted account={ada_id} rooms=3 backups=1\n"
    )));
    assert_eq!(old_desktop.ends_with().await, Some(RefusalReason::Deleted));
    assert_eq!(bob_member.ends_with().await, Some(RefusalReason::Deleted));
    for room in [A_GROUP, A_OWN, A_LATE] {
        assert!(tombstoned(&cloud, room), "{}", room_hex(room));
    }
    for room in [NEW_GROUP, B_GROUP] {
        assert!(!tombstoned(&cloud, room));
    }
    assert_eq!(links(&cloud).backups, []);
    let id = curvyo_account_core::links_file::BackupRef(BackupKeys::derive(&[1; 32]).id().0);
    assert!(!cloud.data().join("backups").join(id.to_string()).exists());
    let done = account(&mut ada).await;
    assert_eq!(done["old"], Value::Null);
    assert_eq!(done["linked_group"], room_hex(NEW_GROUP));
    assert_eq!(done["rooms"], 1);
    assert_eq!(ada.me().await["signed_in"], true);
    let again = ada
        .post("/api/account/delete-old", r#"{"name":"ada"}"#)
        .await;
    assert_eq!(
        (again.status, again.json()),
        (409, json!({"error": "none"}))
    );
    // Nothing secret or named went into the files the server writes.
    let everything = cloud.everything();
    assert!(!everything.contains("Firefox"));
}

/// Criteria 32c (4), 32d (7), 37: browser session only, the CSRF rule, the typed name, a body of
/// one key; a stale sign-in or another identity changes nothing and is audited.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_fresh_acts_need_a_browser_session_the_name_and_the_accounts_own_fresh_sign_in() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    for path in ["/api/account/start-over", "/api/account/delete-old"] {
        let reply = cloud.browser().post(path, r#"{"name":"ada"}"#).await;
        assert_eq!(
            (reply.status, reply.json()),
            (401, json!({"error": "signed-out"}))
        );
        let reply = ada
            .send("POST", path, &[("authorization", "Bearer x")], "{}")
            .await;
        assert_eq!(
            (reply.status, reply.json()),
            (404, json!({"error": "not-found"})),
            "a bearer gets the unknown path's answer"
        );
        assert_eq!(
            ada.send("POST", path, &[], r#"{"name":"ada"}"#)
                .await
                .status,
            403
        );
        for body in ["{}", r#"{"name":"ada","more":1}"#, "[]"] {
            let reply = ada.post(path, body).await;
            assert_eq!(
                (reply.status, reply.json()),
                (400, json!({"error": "invalid"}))
            );
        }
        let reply = ada.post(path, r#"{"name":"Ada"}"#).await;
        assert_eq!(
            (reply.status, reply.json()),
            (400, json!({"error": "name"}))
        );
        let reply = ada.post(path, r#"{"name":"ada"}"#).await;
        assert_eq!(
            (reply.status, reply.json()),
            (409, json!({"error": "none"})),
            "{path}: nothing linked"
        );
    }
    let _group = group(&url, &mut ada, 31, A_GROUP).await;
    let ada_id = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();

    // The provider is asked for a new login; a stale one changes nothing.
    provider.script(|s| {
        s.claims = Some(Arc::new(|c: &mut Value| {
            c["auth_time"] = json!(i64::try_from(now()).unwrap() - 301);
        }));
    });
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=not-fresh&provider=test"
    );
    let asked = provider.authorizations().pop().unwrap();
    assert_eq!(asked.get("prompt").map(String::as_str), Some("login"));
    assert_eq!(asked.get("max_age").map(String::as_str), Some("0"));
    assert!(cloud.audit().contains(&format!(
        "event=fresh-signin-refused act=start-over account={ada_id} provider=test source="
    )));
    // Another identity at the provider changes nothing.
    provider.script(|s| {
        s.claims = None;
        s.who = Who::new("cy-sub", "cy");
    });
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=other-account&provider=test"
    );
    assert!(cloud.audit().contains("act=start-over account="));
    assert!(cloud.audit().contains("reason=other-account"));
    assert_eq!(old_of(&cloud, A_GROUP), Some(false));
    assert_eq!(cloud.audit().matches("event=start-over ").count(), 0);
    assert_eq!(ada.me().await["signed_in"], true);

    // A desktop's app session: the routes do not exist for it, also with the CSRF rule kept.
    let app = support::oidc_cloud::http(
        cloud.addr,
        "POST",
        "/api/account/start-over",
        &[
            (
                "authorization",
                "Bearer AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            ),
            ("content-type", "application/json"),
        ],
        r#"{"name":"ada"}"#,
    )
    .await;
    assert_eq!(app.status, 404);
}

/// Criterion 37 (architect b4b S6): Delete old cloud space with a sign-in that is not fresh, or of
/// another identity, deletes nothing and is audited with its own act.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn delete_old_with_a_stale_or_foreign_sign_in_deletes_nothing() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _group = group(&url, &mut ada, 51, A_GROUP).await;
    let ada_id = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(old_of(&cloud, A_GROUP), Some(true));

    provider.script(|s| {
        s.claims = Some(Arc::new(|c: &mut Value| {
            c["auth_time"] = json!(i64::try_from(now()).unwrap() - 301);
        }));
    });
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=not-fresh&provider=test"
    );
    assert!(cloud.audit().contains(&format!(
        "event=fresh-signin-refused act=delete-old account={ada_id} provider=test source="
    )));
    provider.script(|s| {
        s.claims = None;
        s.who = Who::new("cy-sub", "cy");
    });
    assert_eq!(
        act(&mut ada, "/api/account/delete-old", "ada").await,
        "delete-old=other-account&provider=test"
    );
    assert!(cloud.audit().contains("act=delete-old account="));
    assert!(!tombstoned(&cloud, A_GROUP));
    assert_eq!(old_of(&cloud, A_GROUP), Some(true));
    assert_eq!(cloud.audit().matches("event=old-space-deleted").count(), 0);
}

/// Criterion 32d point 6 (Proposal): a quota that leaves less than 1 MiB refuses Start over at
/// the start, with nothing changed; a links write that fails changes nothing either.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_full_quota_or_a_failed_links_write_changes_nothing() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _group = group(&url, &mut ada, 41, A_GROUP).await;
    let ada_id = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();
    let quota =
        |value: Value| json!({"account": ada_id, "action": "quota", "quota": value}).to_string();
    let reply = root
        .post("/api/admin/account", &quota(json!(1_000_000)))
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = ada
        .post("/api/account/start-over", r#"{"name":"ada"}"#)
        .await;
    assert_eq!(
        (reply.status, reply.json()),
        (409, json!({"error": "full"}))
    );
    assert_eq!(old_of(&cloud, A_GROUP), Some(false));
    let reply = root.post("/api/admin/account", &quota(Value::Null)).await;
    assert_eq!(reply.status, 200);

    // `links.json` cannot be replaced: `failed`, the marks go back.
    let blocker = cloud.data().join("accounts/links.json.tmp");
    std::fs::create_dir(&blocker).unwrap();
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=failed&provider=test"
    );
    std::fs::remove_dir(&blocker).unwrap();
    assert_eq!(old_of(&cloud, A_GROUP), Some(false));
    assert_eq!(account(&mut ada).await["linked_group"], room_hex(A_GROUP));
    assert_eq!(account(&mut ada).await["old"], Value::Null);
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    assert_eq!(old_of(&cloud, A_GROUP), Some(true));
}

/// Criteria 32d point 2 and 36: a repeated Start over adds to the one old space, and Delete my
/// account afterwards deletes old and current rooms alike.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_repeated_start_over_adds_to_one_old_space_and_account_deletion_takes_everything() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let _first = group(&url, &mut ada, 51, A_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let _second = group(&url, &mut ada, 52, NEW_GROUP).await;
    assert_eq!(
        act(&mut ada, "/api/account/start-over", "ada").await,
        "start-over=done&provider=test"
    );
    let summary = account(&mut ada).await;
    assert_eq!(summary["old"]["rooms"], 2, "one old space, summed");
    assert_eq!(summary["linked_group"], Value::Null);
    let _third = group(&url, &mut ada, 53, A_LATE).await;
    assert_eq!(
        links(&cloud)
            .rooms
            .iter()
            .filter(|l| !l.old && l.kind == curvyo_account_core::links_file::LinkKind::Group)
            .count(),
        1
    );
    let start = ada.post("/api/account/delete", r#"{"name":"ada"}"#).await;
    let target = Browser::authorize(&start).await;
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "delete=deleted&provider=test"
    );
    for room in [A_GROUP, NEW_GROUP, A_LATE] {
        assert!(tombstoned(&cloud, room), "{}", room_hex(room));
    }
    assert_eq!(links(&cloud).rooms, []);
}
