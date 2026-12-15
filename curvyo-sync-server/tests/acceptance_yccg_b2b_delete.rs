//! Plan task B2.5 (b2b), criteria 21, 34, 35, 36: deleting an account over real sockets and a real
//! data directory, by the admin in the browser, by the operator and by the person themself after a
//! fresh sign-in; the order of the steps and a start that finishes what a failure left.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::sync::Arc;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_sync_core::{LinkKind, RefusalReason, RoomId};
use curvyo_sync_server::room_hex;
use serde_json::{Value, json};
use support::admin_cli::{command, json as admin_json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry, PUBLIC};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";
const A_GROUP: RoomId = RoomId([0x71; 16]);
const A_OWN: RoomId = RoomId([0x72; 16]);
const B_GROUP: RoomId = RoomId([0x73; 16]);
const B_OWN: RoomId = RoomId([0x74; 16]);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

async fn cloud() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(now()),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(now()),
        )
        .unwrap();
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

async fn id_of(admin: &mut Browser, name: &str) -> String {
    let reply = admin
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    reply["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .map_or_else(String::new, |a| a["account"].as_str().unwrap().to_owned())
}

async fn row_of(admin: &mut Browser, name: &str) -> Value {
    let reply = admin
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    reply["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name)
        .cloned()
        .unwrap_or(Value::Null)
}

fn account_bytes(id: &str) -> [u8; 16] {
    curvyo_account_core::AccountId::parse(id).unwrap().0
}

/// The places a deleted room leaves its mark on disk.
fn tombstoned(cloud: &Cloud, room: RoomId) -> bool {
    cloud
        .data()
        .join("tombstones")
        .join(room_hex(room))
        .exists()
}

fn room_dir_exists(cloud: &Cloud, room: RoomId) -> bool {
    cloud.data().join(room_hex(room)).exists()
}

fn links(cloud: &Cloud) -> Vec<String> {
    let text = std::fs::read_to_string(cloud.data().join("accounts/links.json")).unwrap();
    curvyo_account_core::links_file::decode(&text)
        .unwrap()
        .iter()
        .map(|l| curvyo_sync_server::room_hex(RoomId(l.room.0)))
        .collect()
}

/// Waits for the start line that says a deletion a crash interrupted is finished.
async fn finished(cloud: &Cloud, account: &str) {
    let line = format!("account {account}: deletion finished");
    for _ in 0..200 {
        if cloud.log_text().contains(&line) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("no `{line}` in the log:\n{}", cloud.log_text());
}

/// Two accounts' rooms: ada's device group and her room that bob's device shares, bob's device
/// group and his room that ada's device shares. Connections stay open and are returned.
struct Rooms {
    ada_group: Raw,
    ada_own: Raw,
    bob_on_ada_own: Raw,
    bob_group: Raw,
    ada_on_bob_own: Raw,
}

async fn make_rooms(url: &str, ada: &mut Browser, bob: &mut Browser) -> Rooms {
    let (dev_ada, dev_bob, dev_x) = (identity(11), identity(12), identity(13));
    let (t, ada_acc) = ticket(ada).await;
    let mut ada_group = Raw::create(url, Some(t), &dev_ada, &[], A_GROUP).await;
    assert!(ada_group.admitted().await);
    ada_group
        .link(&dev_ada, A_GROUP, ada_acc, LinkKind::Group)
        .await;
    assert!(
        ada_group
            .until(|f| matches!(f, curvyo_sync_core::RelayFrame::LinkDone { .. }))
            .await
            .is_some()
    );
    let (t, _) = ticket(ada).await;
    let mut ada_own = Raw::create(url, Some(t), &dev_ada, &[&dev_bob, &dev_x], A_OWN).await;
    assert!(ada_own.admitted().await);
    let (t, bob_acc) = ticket(bob).await;
    let mut bob_group = Raw::create(url, Some(t), &dev_bob, &[], B_GROUP).await;
    assert!(bob_group.admitted().await);
    bob_group
        .link(&dev_bob, B_GROUP, bob_acc, LinkKind::Group)
        .await;
    assert!(
        bob_group
            .until(|f| matches!(f, curvyo_sync_core::RelayFrame::LinkDone { .. }))
            .await
            .is_some()
    );
    let (t, _) = ticket(bob).await;
    let mut ada_on_bob_own = Raw::create(url, Some(t), &dev_bob, &[&dev_ada], B_OWN).await;
    assert!(ada_on_bob_own.admitted().await);
    // The members' own devices come online too.
    let mut bob_on_ada_own = Raw::open(url, None, &dev_bob, A_OWN).await;
    assert!(bob_on_ada_own.admitted().await);
    let mut ada_member = Raw::open(url, None, &dev_ada, B_OWN).await;
    assert!(ada_member.admitted().await);
    drop(ada_member);
    assert!(ada_group.alive().await && ada_own.alive().await);
    Rooms {
        ada_group,
        ada_own,
        bob_on_ada_own,
        bob_group,
        ada_on_bob_own,
    }
}

/// Criteria 21, 34, 35: the admin sees the rooms, a wrong name deletes nothing, the right name
/// deletes the account's rooms (also the shared one it created) and leaves the rooms of others it
/// is only a member of; its devices end at once; nothing secret is kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_admin_deletes_an_account_with_its_rooms_and_nothing_of_anybody_else() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    let mut rooms = make_rooms(&url, &mut ada, &mut bob).await;
    let (ada_id, bob_id, root_id) = (
        id_of(&mut root, "ada").await,
        id_of(&mut root, "bob").await,
        id_of(&mut root, "root").await,
    );
    let ada_cookie = ada.jar.get("__Host-curvyo-session").cloned().unwrap();

    // The warning table: ids cut to 8 digits, members, who is online, who else uses the room.
    let table = root
        .send(
            "GET",
            &format!("/api/admin/rooms?account={ada_id}"),
            &[],
            "",
        )
        .await;
    assert_eq!(table.status, 200, "{}", table.body);
    let table = table.json();
    let list = table["rooms"].as_array().unwrap();
    assert_eq!(list.len(), 2, "{table}");
    let short = |room: RoomId| room_hex(room)[..8].to_owned();
    let own = list
        .iter()
        .find(|r| r["room"] == short(A_OWN).as_str())
        .unwrap();
    assert_eq!(own["members"], 3);
    assert_eq!(own["online"], 2, "ada's and bob's devices");
    assert_eq!(own["also_used_by"], json!(["bob"]));
    assert_eq!(
        own["members_without_account"], 1,
        "a third key that no linked group lists"
    );
    let today = UnixTime(now()).day().to_string();
    assert_eq!(own["last_write"], today.as_str());
    assert!(own["bytes"].as_u64().unwrap() > 0);
    let group = list
        .iter()
        .find(|r| r["room"] == short(A_GROUP).as_str())
        .unwrap();
    assert_eq!(
        (group["members"].clone(), group["online"].clone()),
        (json!(1), json!(1))
    );
    assert_eq!(group["also_used_by"], json!([]));
    let row = row_of(&mut root, "ada").await;
    assert_eq!(row["rooms"], 2);
    let ada_bytes = row["bytes"].as_u64().unwrap();
    assert_eq!(row_of(&mut root, "bob").await["rooms"], 2);

    // A name that is not the display name byte for byte deletes nothing.
    for name in ["Ada", "ada ", "", "bob"] {
        let reply = root
            .post(
                "/api/admin/account",
                &json!({"account": ada_id, "action": "delete", "name": name}).to_string(),
            )
            .await;
        assert_eq!(
            (reply.status, reply.json()),
            (400, json!({"error": "name"})),
            "{name:?}"
        );
    }
    assert!(rooms.ada_own.alive().await && rooms.ada_group.alive().await);
    assert_eq!(row_of(&mut root, "ada").await["status"], "enabled");

    // Delete.
    let reply = root
        .post(
            "/api/admin/account",
            &json!({"account": ada_id, "action": "delete", "name": "ada"}).to_string(),
        )
        .await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.json(),
        json!({"ok": true, "rooms": 2, "bytes": ada_bytes})
    );

    // Her devices end; the rooms are tombstoned, gone from disk and unreachable.
    // (the gate without the account closes them first, and says `deleted`, not the word of a
    // disable: the devices are told what is happening to them, b2b UX fix M1)
    assert_eq!(
        rooms.ada_group.ends_with().await,
        Some(RefusalReason::Deleted)
    );
    assert_eq!(
        rooms.ada_own.ends_with().await,
        Some(RefusalReason::Deleted)
    );
    assert_eq!(
        rooms.bob_on_ada_own.ends_with().await,
        Some(RefusalReason::Deleted),
        "the other member of the shared room she created"
    );
    for room in [A_GROUP, A_OWN] {
        assert!(tombstoned(&cloud, room) && !room_dir_exists(&cloud, room));
        for who in [identity(11), identity(12)] {
            let mut again = Raw::open(&url, None, &who, room).await;
            assert_eq!(again.refusal().await, Some(RefusalReason::Deleted));
        }
    }
    // Bob's rooms are untouched, also the one that ada's device is only a member of.
    assert!(rooms.bob_group.alive().await && rooms.ada_on_bob_own.alive().await);
    for who in [identity(11), identity(12)] {
        let mut connection = Raw::open(&url, None, &who, B_OWN).await;
        assert!(connection.admitted().await);
    }
    assert!(!tombstoned(&cloud, B_OWN) && room_dir_exists(&cloud, B_OWN));
    assert_eq!(links(&cloud), {
        let mut both = vec![room_hex(B_GROUP), room_hex(B_OWN)];
        both.sort();
        both
    });
    let bob_row = row_of(&mut root, "bob").await;
    assert_eq!(
        (bob_row["rooms"].clone(), bob_row["status"].clone()),
        (json!(2), json!("enabled"))
    );

    // The account, its sessions and its tickets are gone.
    assert_eq!(row_of(&mut root, "ada").await, Value::Null);
    assert_eq!(ada.me().await["signed_in"], false);
    assert_eq!(ada.post("/api/ticket", "{}").await.status, 401);
    assert!(!cloud.accounts_file().contains(&ada_id));
    let sessions = std::fs::read_to_string(cloud.data().join("accounts/sessions.json")).unwrap();
    assert!(!sessions.contains(&ada_id));
    let audit = cloud.audit();
    assert!(
        audit.contains(&format!(
            "event=account-deleted account={ada_id} by={root_id}"
        )),
        "{audit}"
    );
    assert!(!audit.contains(&format!("account-deleted account={bob_id}")));

    // Her next sign-in makes a new, empty account (nothing ties it to the deleted one).
    let mut again = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let fresh = row_of(&mut root, "ada").await;
    assert_ne!(fresh["account"], ada_id.as_str());
    assert_eq!(
        (fresh["rooms"].clone(), fresh["bytes"].clone()),
        (json!(0), json!(0))
    );
    assert_eq!(again.me().await["signed_in"], true);

    // Nothing secret remains in the data directory, the log or the audit log.
    let everything = cloud.everything();
    assert!(
        !everything.contains(&ada_cookie),
        "the deleted session's cookie"
    );
    for secret in provider.secrets() {
        assert!(
            !everything.contains(&secret),
            "a provider secret is on disk"
        );
    }
    assert!(!everything.contains(support::oidc_provider::CLIENT_SECRET));
}

/// The failure cases of the order: each failure leaves what the security document says, and
/// Delete again, or a start, finishes the job.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_failing_store_leaves_what_the_order_says_and_a_second_delete_or_a_start_finishes() {
    let (provider, mut cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    let mut rooms = make_rooms(&url, &mut ada, &mut bob).await;
    let ada_id = id_of(&mut root, "ada").await;
    let delete = json!({"account": ada_id, "action": "delete", "name": "ada"}).to_string();
    let data = cloud.data();

    // Step 1 fails (the audit log cannot be appended): nothing at all changed.
    let audit = data.join("accounts/audit.log");
    let kept = std::fs::read(&audit).unwrap();
    std::fs::remove_file(&audit).unwrap();
    std::fs::create_dir(&audit).unwrap();
    let reply = root.post("/api/admin/account", &delete).await;
    assert_eq!(
        (reply.status, reply.json()),
        (500, json!({"error": "store"}))
    );
    std::fs::remove_dir(&audit).unwrap();
    std::fs::write(&audit, kept).unwrap();
    assert_eq!(row_of(&mut root, "ada").await["status"], "enabled");
    assert!(rooms.ada_own.alive().await, "no connection was closed");

    // Step 2 fails (accounts.json cannot be replaced): the status stays, the audit line is there.
    let blocked = data.join("accounts/accounts.json.tmp");
    std::fs::create_dir(&blocked).unwrap();
    let reply = root.post("/api/admin/account", &delete).await;
    assert_eq!(
        (reply.status, reply.json()),
        (500, json!({"error": "store"}))
    );
    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(row_of(&mut root, "ada").await["status"], "enabled");
    assert!(rooms.ada_own.alive().await);
    assert_eq!(cloud.audit().matches("event=account-deleted").count(), 1);

    // Step 4 fails for every room (no tombstone can be written): the account stays `deleting`
    // and listed, its sessions and connections are gone, its rooms are still there.
    let tombstones = data.join("tombstones");
    assert!(!tombstones.exists());
    std::fs::write(&tombstones, "in the way").unwrap();
    let reply = root.post("/api/admin/account", &delete).await;
    assert_eq!(reply.status, 500, "{}", reply.body);
    assert_eq!(reply.json(), json!({"error": "store", "failed": 2}));
    let row = row_of(&mut root, "ada").await;
    assert_eq!(
        (row["status"].clone(), row["rooms"].clone()),
        (json!("deleting"), json!(2))
    );
    assert!(cloud.accounts_file().contains("\"deleting\""));
    assert_eq!(ada.me().await["signed_in"], false);
    assert_eq!(
        rooms.ada_own.ends_with().await,
        Some(RefusalReason::Deleted),
        "its connections ended with the gate"
    );
    let mut device = Raw::open(&url, None, &identity(11), A_OWN).await;
    assert_eq!(
        device.refusal().await,
        Some(RefusalReason::Deleted),
        "a room of an account being deleted is refused `deleted`, also before its tombstone"
    );
    drop(device);
    // One line for each attempt that got past the audit log.
    assert_eq!(cloud.audit().matches("event=account-deleted").count(), 2);

    // A start finishes it: the line says so, the rooms are tombstoned, the account is gone.
    cloud.stop().await;
    std::fs::remove_file(&tombstones).unwrap();
    cloud.boot().await;
    finished(&cloud, &ada_id).await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    assert_eq!(row_of(&mut root, "ada").await, Value::Null);
    for room in [A_GROUP, A_OWN] {
        assert!(tombstoned(&cloud, room) && !room_dir_exists(&cloud, room));
    }
    assert!(!tombstoned(&cloud, B_OWN) && room_dir_exists(&cloud, B_OWN));
    assert_eq!(links(&cloud).len(), 2, "bob's two links remain");
    drop(rooms);
}

/// A crash after step 2 (the status is `deleting` on disk, the rooms and links are still there) and
/// after the first room's tombstone: the start finishes the rest, and the gate never counts the
/// account as enabled meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_start_finishes_the_deletion_a_crash_interrupted_at_each_later_step() {
    for tombstone_first in [false, true] {
        let (provider, mut cloud) = cloud().await;
        let url = format!("ws://{}/", cloud.addr);
        let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
        let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
        let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
        let rooms = make_rooms(&url, &mut ada, &mut bob).await;
        let ada_id = id_of(&mut root, "ada").await;
        let ada_cookie = ada.jar.clone();
        drop(rooms);
        cloud.stop().await;
        // What a crash after step 2 leaves: the status on disk, the sessions and rooms as were.
        let path = cloud.data().join("accounts/accounts.json");
        let mut file =
            curvyo_account_core::decode(&std::fs::read_to_string(&path).unwrap()).unwrap();
        file.accounts
            .get_mut(&curvyo_account_core::AccountId::parse(&ada_id).unwrap())
            .unwrap()
            .status = curvyo_account_core::AccountStatus::Deleting;
        std::fs::write(&path, curvyo_account_core::encode(&file)).unwrap();
        if tombstone_first {
            // Step 4 got as far as one room's tombstone; its files and link are still there.
            std::fs::create_dir_all(cloud.data().join("tombstones")).unwrap();
            std::fs::write(cloud.data().join("tombstones").join(room_hex(A_OWN)), "").unwrap();
        }
        cloud.boot().await;
        finished(&cloud, &ada_id).await;
        for room in [A_GROUP, A_OWN] {
            assert!(
                tombstoned(&cloud, room) && !room_dir_exists(&cloud, room),
                "{room:?}"
            );
        }
        assert!(room_dir_exists(&cloud, B_OWN) && room_dir_exists(&cloud, B_GROUP));
        assert!(!cloud.accounts_file().contains(&ada_id));
        assert_eq!(links(&cloud).len(), 2);
        let mut ada_again = cloud.browser();
        ada_again.jar = ada_cookie;
        assert_eq!(ada_again.me().await["signed_in"], false);
        assert_eq!(
            cloud.log_text().matches("deletion finished").count(),
            1,
            "once"
        );
    }
}

/// The operator's `admin delete-account`: the dry run, the mismatch, the deletion; and `allow`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_operator_deletes_an_account_after_a_dry_run_and_allows_a_refused_sign_in() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    let rooms = make_rooms(&url, &mut ada, &mut bob).await;
    let ada_id = id_of(&mut root, "ada").await;
    let data = cloud.data();
    let short = &ada_id[..8];

    // The dry run lists the rooms, deletes nothing and says the command; exit 2.
    let (code, out, err) = command(&data, &format!("delete-account {short}")).await;
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines[0],
        "ROOM      SIZE     LAST WRITE  MEMBERS  ONLINE  ALSO USED BY"
    );
    assert_eq!(lines.len(), 4, "{err}");
    assert!(
        lines
            .iter()
            .any(|l| l.ends_with("bob, 1 without an account")),
        "{err}"
    );
    assert!(
        lines[3].starts_with("Nothing was deleted. To delete ada and these 2 rooms ("),
        "{err}"
    );
    assert!(
        lines[3].ends_with(&format!(
            "), run: admin delete-account {short} --confirm {ada_id}"
        )),
        "{err}"
    );
    assert_eq!(row_of(&mut root, "ada").await["rooms"], 2);

    // The wrong confirmation, the unknown account and a prefix that is too short.
    let (code, _, err) = command(&data, &format!("delete-account {short} --confirm {short}")).await;
    assert_eq!(code, 2);
    assert_eq!(
        err.trim(),
        "The confirmation does not match the account id. Nothing was deleted."
    );
    let (code, _, err) = command(&data, "delete-account 00000000 --confirm x").await;
    assert_eq!(
        (code, err.trim()),
        (1, "No account 00000000 on this cloud.")
    );
    let (code, _, err) = command(&data, &format!("delete-account {}", &ada_id[..4])).await;
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("give at least 8 hex digits"), "{err}");
    assert_eq!(row_of(&mut root, "ada").await["rooms"], 2);

    // The deletion.
    let (code, out, err) = command(
        &data,
        &format!("delete-account {short} --confirm {}", ada_id.to_uppercase()),
    )
    .await;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.starts_with(&format!("Deleted ada ({short}) and 2 rooms (")),
        "{out}"
    );
    assert!(
        out.ends_with("). Their devices are told when they connect.\n"),
        "{out}"
    );
    assert!(tombstoned(&cloud, A_OWN) && tombstoned(&cloud, A_GROUP));
    assert!(cloud.audit().contains(&format!(
        "event=account-deleted account={ada_id} by=operator"
    )));
    let (code, _, err) = command(&data, &format!("delete-account {short}")).await;
    assert_eq!(
        (code, err.trim()),
        (1, format!("No account {short} on this cloud.").as_str())
    );
    drop(rooms);

    // Allow: unknown, then a listed refusal for want of an account.
    let (code, _, err) = command(&data, "allow K7QD").await;
    assert_eq!(
        (code, err.trim()),
        (1, "No refused sign-in K7QD in the last 24 hours.")
    );
    let (code, _, err) = command(&data, "allow nope").await;
    assert_eq!(code, 2, "{err}");
    admin_json(
        &data,
        r#"{"command":"settings-set","key":"create_on_first_login","value":false}"#,
    )
    .await;
    provider.script(|s| s.who = Who::new("cy-sub", "cy"));
    let fragment = cloud.browser().signin("test").await.fragment();
    let reference = fragment.rsplit("&ref=").next().unwrap().to_owned();
    let (code, out, err) = command(&data, &format!("allow {}", reference.to_lowercase())).await;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert_eq!(
        out.trim(),
        format!("Allowed {reference}: an account for cy (test) was created. They sign in again.")
    );
    assert_eq!(row_of(&mut root, "cy").await["status"], "enabled");
    let (code, _, err) = command(&data, &format!("allow {reference}")).await;
    assert_eq!(
        (code, err.trim()),
        (
            1,
            format!("No refused sign-in {reference} in the last 24 hours.").as_str()
        )
    );
    let (code, out, _) = command(&data, "accounts").await;
    assert_eq!(code, 0);
    assert!(
        out.lines()
            .next()
            .unwrap()
            .contains("STATE     ROOMS  SIZE")
            && out.lines().next().unwrap().ends_with("QUOTA"),
        "{out}"
    );
}

/// Criterion 36: a person deletes their own account only after a fresh sign-in at the provider:
/// `prompt=login` and `max_age=0` are asked, an `auth_time` that is missing, 301 s old or 61 s
/// ahead, and another identity, delete nothing; a fresh one deletes.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_person_deletes_their_own_account_only_after_a_fresh_sign_in_of_the_same_identity() {
    let (provider, cloud) = cloud().await;
    let url = format!("ws://{}/", cloud.addr);
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    let rooms = make_rooms(&url, &mut ada, &mut bob).await;
    let ada_id = id_of(&mut root, "ada").await;

    // The start: a session, the CSRF rule, the typed display name, a body of one key.
    let mut anon = cloud.browser();
    let reply = anon.post("/api/account/delete", r#"{"name":"ada"}"#).await;
    assert_eq!(
        (reply.status, reply.json()),
        (401, json!({"error": "signed-out"}))
    );
    let reply = ada
        .send("POST", "/api/account/delete", &[], r#"{"name":"ada"}"#)
        .await;
    assert_eq!(reply.status, 403);
    for body in [r#"{"name":"Ada"}"#, r#"{"name":""}"#] {
        let reply = ada.post("/api/account/delete", body).await;
        assert_eq!(
            (reply.status, reply.json()),
            (400, json!({"error": "name"})),
            "{body}"
        );
    }
    for body in ["{}", r#"{"name":"ada","more":1}"#, "[]"] {
        assert_eq!(
            ada.post("/api/account/delete", body).await.status,
            400,
            "{body}"
        );
    }
    assert!(
        provider
            .authorizations()
            .iter()
            .all(|q| !q.contains_key("max_age"))
    );

    // The request to the provider asks to be signed in again, now.
    let start = ada.post("/api/account/delete", r#"{"name":"ada"}"#).await;
    assert_eq!(start.status, 200, "{}", start.body);
    assert!(start.header("set-cookie").is_some());
    let target = Browser::authorize(&start).await;
    let asked = provider.authorizations().pop().unwrap();
    assert_eq!(asked.get("prompt").map(String::as_str), Some("login"));
    assert_eq!(asked.get("max_age").map(String::as_str), Some("0"));

    // Not fresh: the provider's `auth_time` is missing.
    provider.script(|s| {
        s.claims = Some(Arc::new(|c: &mut Value| {
            c.as_object_mut().unwrap().remove("auth_time");
        }));
    });
    let reply = ada.callback(&target).await;
    assert_eq!(reply.fragment(), "delete=not-fresh&provider=test");
    assert!(cloud.audit().contains(&format!(
        "event=account-delete-refused account={ada_id} provider=test source="
    )));
    assert!(cloud.audit().contains("reason=not-fresh"));

    // Not fresh: 301 s old, then 61 s ahead; a missing or old claim never counts as a failure of
    // the person (the throttle is not touched).
    for (shift, word) in [(-301_i64, "not-fresh"), (61, "not-fresh")] {
        provider.script(|s| {
            s.claims = Some(Arc::new(move |c: &mut Value| {
                c["auth_time"] = json!(i64::try_from(now()).unwrap() + shift);
            }));
        });
        let start = ada.post("/api/account/delete", r#"{"name":"ada"}"#).await;
        let target = Browser::authorize(&start).await;
        assert_eq!(
            ada.callback(&target).await.fragment(),
            format!("delete={word}&provider=test"),
            "{shift}"
        );
    }
    assert_eq!(
        ada.me().await["signed_in"],
        true,
        "the session is the old one"
    );
    assert_eq!(
        support::oidc_cloud::http(cloud.addr, "GET", "/api/me", &[], "")
            .await
            .status,
        200
    );

    // Another identity signed in at the provider: nothing is deleted.
    provider.script(|s| {
        s.claims = None;
        s.who = Who::new("cy-sub", "cy");
    });
    let start = ada.post("/api/account/delete", r#"{"name":"ada"}"#).await;
    let target = Browser::authorize(&start).await;
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "delete=other-account&provider=test"
    );
    assert_eq!(row_of(&mut root, "ada").await["rooms"], 2);
    assert_eq!(ada.me().await["signed_in"], true);
    assert!(cloud.audit().contains("reason=other-account"));
    assert_eq!(
        cloud
            .audit()
            .matches("event=account-delete-refused")
            .count(),
        4
    );
    assert_eq!(cloud.audit().matches("event=account-deleted").count(), 0);
    assert_eq!(cloud.accounts_file().matches(&ada_id).count(), 1);

    // A fresh sign-in of ada: deleted, the session cookie cleared, the rooms gone within seconds.
    provider.script(|s| s.who = Who::new("ada-sub", "ada"));
    let start = ada.post("/api/account/delete", r#"{"name":"ada"}"#).await;
    let target = Browser::authorize(&start).await;
    let reply = ada.callback(&target).await;
    assert_eq!(reply.fragment(), "delete=deleted&provider=test");
    assert!(
        reply
            .all("set-cookie")
            .iter()
            .any(|c| c.starts_with("__Host-curvyo-session=") && c.contains("Max-Age=0")),
        "{:?}",
        reply.headers
    );
    assert!(!ada.jar.contains_key("__Host-curvyo-session"));
    for room in [A_GROUP, A_OWN] {
        assert!(tombstoned(&cloud, room) && !room_dir_exists(&cloud, room));
    }
    assert!(!tombstoned(&cloud, B_OWN));
    assert_eq!(row_of(&mut root, "ada").await, Value::Null);
    assert!(cloud.audit().contains(&format!(
        "event=account-deleted account={ada_id} by={ada_id}"
    )));
    // The transaction is used up: the same callback again deletes nothing and is no sign-in.
    assert_eq!(
        ada.callback(&target).await.fragment(),
        "signin=incomplete&provider="
    );
    assert!(PUBLIC.starts_with("https://"));
    drop(rooms);
    let bob_row = row_of(&mut root, "bob").await;
    assert_eq!(bob_row["rooms"], 2);
    // `auth_time` is asked of a deletion only: an ordinary sign-in without it still works.
    provider.script(|s| {
        s.claims = Some(Arc::new(|c: &mut Value| {
            c.as_object_mut().unwrap().remove("auth_time");
        }));
    });
    assert_eq!(
        cloud.browser().signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let _ = account_bytes(&ada_id);
}

/// Step 2's second write: a sessions file that cannot be written does not stop a deletion whose
/// status is already on disk; the account's sessions are inert (nothing signs in with them).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sessions_file_that_cannot_be_written_does_not_stop_the_deletion() {
    let (provider, cloud) = cloud().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let ada_id = id_of(&mut root, "ada").await;
    std::fs::create_dir(cloud.data().join("accounts/sessions.json.tmp")).unwrap();
    let reply = root
        .post(
            "/api/admin/account",
            &json!({"account": ada_id, "action": "delete", "name": "ada"}).to_string(),
        )
        .await;
    assert_eq!(
        (reply.status, reply.json()),
        (200, json!({"ok": true, "rooms": 0, "bytes": 0}))
    );
    assert_eq!(
        ada.me().await["signed_in"],
        false,
        "the leftover session is inert"
    );
    assert_eq!(ada.post("/api/ticket", "{}").await.status, 401);
    assert!(
        cloud
            .log_text()
            .contains("the sessions file could not be written"),
        "{}",
        cloud.log_text()
    );
    assert_eq!(row_of(&mut root, "ada").await, Value::Null);
}
