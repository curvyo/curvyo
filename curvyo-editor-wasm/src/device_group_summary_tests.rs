//! `specs/yccg-cloud` c1 on the device group: the summary is in the local devices list at once
//! and goes out by the 15 s rule (answer A2), the first summary is written once per run (A1),
//! New workspace is greyed for the states of 15.4, a frozen group and a plain address (A5), and
//! another key holder is read from the keyring (A7).

use curvyo_crypto_core::keyring::{Entry, Keyring, Payload, RecipientWrap, Role, encode_log};
use curvyo_crypto_core::{DocumentId, EpochKey, IdentityKeys, wrap_epoch_key};
use curvyo_document_core::{ByteCount, DevicesList, SUMMARY_EXPORT_WINDOW_MS, UnixMillis};
use curvyo_sync_core::{Millis, RefusalReason, SessionEvent};

use super::DeviceGroupGlue;
use super::tests::{Net, ROOM, SERVER, identity, seeds};
use curvyo_document_core::WorkspaceSummary;

const WS: [u8; 16] = [0x31; 16];
const OTHER: [u8; 16] = [0x32; 16];

fn summary(modified: i64, bytes: u64, documents: u32) -> WorkspaceSummary {
    WorkspaceSummary {
        modified: Some(UnixMillis::new(modified)),
        bytes: Some(ByteCount(bytes)),
        documents: Some(documents),
    }
}

/// Two devices of one group, both online.
fn pair() -> (Net, usize, usize) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    net.run(500);
    net.devices[a].0.add_device(identity(2), "Laptop");
    net.run(200);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
    );
    net.run(1_000);
    (net, a, b)
}

/// Criteria 44c and 45: the writer's own list holds the summary in the same step, the other
/// device reads it from the group room, and the group's files carry it (offline too).
#[test]
fn a_summary_is_local_at_once_and_reaches_the_other_device() {
    let (mut net, a, b) = pair();
    let _ = net.devices[a].0.take_files();
    let now = Millis(net.now);
    assert!(
        net.devices[a]
            .0
            .write_summary(WS, &summary(10, 100, 2), now)
    );
    assert_eq!(
        net.devices[a].0.list().summary(&WS),
        Some(summary(10, 100, 2)),
        "this device's own row changes in the same step"
    );
    assert!(
        net.devices[a].0.take_files().is_some(),
        "kept with the group's files"
    );
    assert!(
        !net.devices[a]
            .0
            .write_summary(WS, &summary(10, 100, 2), now),
        "the same values write nothing"
    );
    net.run(300);
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(10, 100, 2))
    );
}

/// Answer A2: the first change after a quiet period goes out at once; changes within the
/// window are held and only the newest goes out at the window's end.
#[test]
fn summaries_within_the_window_are_held_and_the_newest_goes_out_at_its_end() {
    let (mut net, a, b) = pair();
    net.run(SUMMARY_EXPORT_WINDOW_MS as u64 + 1_000);
    let t0 = net.now;
    net.devices[a]
        .0
        .write_summary(WS, &summary(1, 10, 1), Millis(t0));
    net.run(200);
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(1, 10, 1))
    );
    net.devices[a]
        .0
        .write_summary(WS, &summary(2, 20, 1), Millis(net.now));
    net.run(200);
    net.devices[a]
        .0
        .write_summary(WS, &summary(3, 30, 1), Millis(net.now));
    net.run(200);
    assert_eq!(
        net.devices[a].0.list().summary(&WS),
        Some(summary(3, 30, 1)),
        "local at once"
    );
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(1, 10, 1)),
        "held inside the window"
    );
    let end = t0 + SUMMARY_EXPORT_WINDOW_MS as u64;
    while net.now + 50 < end {
        net.run(50);
    }
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(1, 10, 1))
    );
    net.run(400);
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(3, 30, 1)),
        "the newest at the window's end, within 15 s plus one tick"
    );
}

/// Answer A2: any other change of the list sends what is held at once.
#[test]
fn another_change_of_the_list_sends_the_held_summary_with_it() {
    let (mut net, a, b) = pair();
    net.run(SUMMARY_EXPORT_WINDOW_MS as u64 + 1_000);
    net.devices[a]
        .0
        .write_summary(WS, &summary(1, 10, 1), Millis(net.now));
    net.run(100);
    net.devices[a]
        .0
        .write_summary(WS, &summary(2, 20, 1), Millis(net.now));
    net.run(100);
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(1, 10, 1))
    );
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.run(200);
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(2, 20, 1))
    );
    assert_eq!(net.devices[b].0.list().switched_on(), vec![WS]);
}

/// Criterion 56a: two workspaces' summaries written at once keep both, and a summary write never
/// undoes another device's switch-off.
#[test]
fn two_workspaces_keep_both_summaries_and_a_switch_off_stays_off() {
    let (mut net, a, b) = pair();
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.run(300);
    net.devices[b].0.switch_workspace(WS, "Box job", false);
    net.devices[a]
        .0
        .write_summary(WS, &summary(5, 50, 1), Millis(net.now));
    net.devices[b]
        .0
        .write_summary(OTHER, &summary(6, 60, 3), Millis(net.now));
    net.run(500);
    for device in [a, b] {
        let list = net.devices[device].0.list();
        assert_eq!(list.summary(&WS), Some(summary(5, 50, 1)));
        assert_eq!(list.summary(&OTHER), Some(summary(6, 60, 3)));
        assert!(
            list.switched_on().is_empty(),
            "the switch-off was not undone"
        );
    }
}

/// Answer A1: the first summary is written once per run and only where none exists.
#[test]
fn the_first_summary_is_written_once_and_never_over_an_existing_one() {
    let (mut net, a, b) = pair();
    let now = Millis(net.now);
    assert!(
        net.devices[a]
            .0
            .write_missing_summary(WS, &summary(1, 10, 1), now)
    );
    assert!(
        !net.devices[a]
            .0
            .write_missing_summary(WS, &summary(2, 20, 1), now),
        "once per run"
    );
    net.run(300);
    assert!(
        !net.devices[b]
            .0
            .write_missing_summary(WS, &summary(9, 90, 1), Millis(net.now)),
        "another device's summary is there"
    );
    assert_eq!(
        net.devices[b].0.list().summary(&WS),
        Some(summary(1, 10, 1))
    );
}

/// Answer A7: another key holder is any other member of the group keyring.
#[test]
fn another_key_holder_is_read_from_the_group_keyring() {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Browser", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    assert_eq!(
        net.devices[a].0.other_key_holder(),
        None,
        "not admitted since the page started"
    );
    net.run(500);
    assert_eq!(net.devices[a].0.other_key_holder(), Some(false));
    // N44: offline right after, the keys step still reads the keyring it confirmed.
    net.devices[a].0.disconnected(Millis(net.now));
    assert!(!net.devices[a].0.is_online());
    assert_eq!(net.devices[a].0.other_key_holder(), Some(false), "offline");
    net.run(500);
    net.devices[a].0.add_device(identity(2), "Desktop");
    net.run(300);
    assert_eq!(net.devices[a].0.other_key_holder(), Some(true));
}

/// Criterion 44a and 44d, answer A5: the causes of a greyed New workspace in the order of the
/// notes, each with the words the surface says.
#[test]
fn new_workspace_is_greyed_with_the_words_of_its_cause() {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Browser", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    assert_eq!(
        net.devices[a].0.new_workspace_block(false, true),
        Some("Not connected. Try again when connected."),
        "not admitted yet"
    );
    net.run(500);
    let glue = &mut net.devices[a].0;
    assert_eq!(glue.new_workspace_block(false, false), None);
    assert_eq!(
        glue.new_workspace_block(true, false),
        Some("This device is open in another tab.")
    );
    glue.cloud
        .event(&SessionEvent::Grace { end: 1_900_000_000 });
    assert_eq!(
        glue.new_workspace_block(false, false),
        Some("This cloud requires a login."),
        "no owner during the grace"
    );
    assert_eq!(
        glue.new_workspace_block(false, true),
        None,
        "a signed-in browser's ticket"
    );
    glue.cloud
        .event(&SessionEvent::Refused(RefusalReason::LoginRequired));
    assert_eq!(
        glue.new_workspace_block(false, true),
        Some("This cloud requires a login.")
    );
    glue.cloud
        .event(&SessionEvent::Refused(RefusalReason::AccountDisabled));
    assert_eq!(
        glue.new_workspace_block(false, true),
        Some("Account disabled")
    );
    glue.cloud
        .event(&SessionEvent::Refused(RefusalReason::Protocol));
    assert_eq!(
        glue.new_workspace_block(false, true),
        Some("This cloud requires a newer Curvyo.")
    );
}

#[test]
fn a_plain_address_is_refused_before_anything_else() {
    let glue = DeviceGroupGlue::create(
        "ws://cloud.example.com",
        ROOM,
        "Browser",
        &seeds(1),
        11,
        Millis(1_800_000_000_000),
    )
    .unwrap();
    assert_eq!(
        glue.new_workspace_block(false, true),
        Some("A browser needs a server address that starts with wss://.")
    );
}

/// Answer A5: two devices that removed each other are the only admins and neither can be removed;
/// a group in that state makes no workspace, because the other one would become admin of the
/// new room with its key.
#[test]
fn a_frozen_group_makes_no_workspace() {
    let a = IdentityKeys::from_entropy(&[1; 64]);
    let b = IdentityKeys::from_entropy(&[2; 64]);
    let key = EpochKey::from_bytes([0x40; 32]);
    let wraps: Vec<RecipientWrap> = [&a, &b]
        .iter()
        .enumerate()
        .map(|(i, d)| RecipientWrap {
            member: d.identity().member,
            wrap: wrap_epoch_key(
                &key,
                0,
                DocumentId(ROOM),
                &d.identity(),
                [u8::try_from(i).unwrap() + 1; 32],
            )
            .unwrap(),
        })
        .collect();
    let first = Entry::sign(
        Vec::new(),
        &a,
        Payload::Genesis {
            document_id: DocumentId(ROOM),
            admins: vec![a.identity(), b.identity()],
            epoch0_wraps: wraps,
        },
    )
    .unwrap();
    let remove = |author: &IdentityKeys, who: &IdentityKeys| {
        Entry::sign(
            vec![first.try_hash().unwrap()],
            author,
            Payload::RemoveMember {
                member: who.identity().member,
            },
        )
        .unwrap()
    };
    let entries = [first.clone(), remove(&a, &b), remove(&b, &a)];
    assert!(Keyring::replay(&entries).unwrap().admin_set_restored());
    let _ = Role::Admin;
    let log = encode_log(&entries).unwrap();
    let list = DevicesList::new(11).snapshot().unwrap();
    let glue = DeviceGroupGlue::resume(
        SERVER,
        ROOM,
        &log,
        &list,
        &[],
        0,
        vec![(0, *key.as_bytes())],
        &seeds(1),
        11,
        Millis(1_800_000_000_000),
    )
    .unwrap();
    assert_eq!(
        glue.new_workspace_block(false, true),
        Some("Your devices removed each other earlier.")
    );
}

/// Ux-notes 18.3: an arrival in progress and what the cloud refused replace line 2 of a row;
/// normal syncing is not on a row.
#[test]
fn row_states_are_arrivals_and_refusals_only() {
    use crate::session::{DeviceFacts, OwnState};
    let (mut net, a, _b) = pair();
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.devices[a].0.switch_workspace(OTHER, "Lid kit", true);
    let facts = |id: [u8; 16], state| DeviceFacts {
        id: crate::session::hex(&id),
        name: "x".to_owned(),
        state,
        ..DeviceFacts::default()
    };
    let shown = serde_json::from_str::<serde_json::Value>(&net.devices[a].0.view_json(
        0,
        &[
            facts(WS, OwnState::Receiving { done: 7, total: 20 }),
            facts(OTHER, OwnState::Syncing { done: 3, total: 14 }),
        ],
    ))
    .unwrap();
    let states = &shown["rowStates"];
    // Criterion 41 e: a workspace room refusing this build names it on its row; a press opens the
    // local copy.
    let newer = serde_json::from_str::<serde_json::Value>(
        &net.devices[a]
            .0
            .view_json(0, &[facts(OTHER, OwnState::NeedsNewer)]),
    )
    .unwrap();
    let row = &newer["rowStates"][crate::session::hex(&OTHER)];
    assert_eq!(row["text"], "Needs a newer Curvyo");
    assert_eq!(row["opens"], true);
    assert_eq!(
        states[crate::session::hex(&WS)]["text"],
        "Receiving 7 of 20"
    );
    assert_eq!(states[crate::session::hex(&WS)]["opens"], false);
    assert!(states[crate::session::hex(&OTHER)].is_null());
    net.devices[a]
        .0
        .cloud
        .event(&SessionEvent::Refused(RefusalReason::AccountDisabled));
    let refused =
        serde_json::from_str::<serde_json::Value>(&net.devices[a].0.view_json(0, &[])).unwrap();
    assert_eq!(
        refused["rowStates"][crate::session::hex(&OTHER)]["text"],
        "Account disabled"
    );
    assert_eq!(
        refused["rowStates"][crate::session::hex(&OTHER)]["opens"],
        true
    );
}

/// The workspaces of `device`'s view as the page reads them: id to `(on, summary)`.
fn rows(net: &Net, device: usize) -> std::collections::BTreeMap<String, (bool, serde_json::Value)> {
    let view: serde_json::Value =
        serde_json::from_str(&net.devices[device].0.view_json(0, &[])).unwrap();
    view["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["id"].as_str().unwrap().to_owned(),
                (w["on"].as_bool().unwrap(), w["summary"].clone()),
            )
        })
        .collect()
}

/// Criterion 56a through the page's strings: saves of different workspaces on two devices within
/// one second keep both summaries on both devices.
#[test]
fn saves_of_two_workspaces_within_a_second_keep_both_rows_on_both_devices() {
    use crate::cloud_list_glue as page;
    let (mut net, a, b) = pair();
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.devices[b].0.switch_workspace(OTHER, "Lid kit", true);
    net.run(300);
    #[allow(clippy::cast_precision_loss)] // a test clock in ms, far below 2^52
    let at = net.now as f64;
    let ws = crate::session::hex(&WS);
    let other = crate::session::hex(&OTHER);
    assert!(page::write_summary(
        &mut net.devices[a].0,
        &ws,
        r#"{"modified":1800000000100,"bytes":4321,"documents":2}"#,
        at
    ));
    assert!(page::write_summary(
        &mut net.devices[b].0,
        &other,
        r#"{"modified":1800000000900,"bytes":77,"documents":1}"#,
        at + 800.0
    ));
    net.run(1_000);
    for device in [a, b] {
        let shown = rows(&net, device);
        assert_eq!(shown[&ws].1["bytes"], 4321);
        assert_eq!(shown[&ws].1["documents"], 2);
        assert_eq!(shown[&other].1["bytes"], 77);
        assert_eq!(shown[&other].1["modified"], 1_800_000_000_900_i64);
    }
}

/// Criterion 56c: a workspace written off on one device (Delete from server, then the device's
/// switch-off of the entry) leaves every device's list of rows within the sync time.
#[test]
fn a_deleted_workspace_leaves_every_list() {
    let (mut net, a, b) = pair();
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.devices[a]
        .0
        .write_summary(WS, &summary(5, 50, 1), Millis(net.now));
    net.run(500);
    let ws = crate::session::hex(&WS);
    assert!(rows(&net, b)[&ws].0, "a row on the other device");
    net.devices[a].0.switch_workspace(WS, "Box job", false);
    net.run(1_000);
    for device in [a, b] {
        assert!(
            !rows(&net, device)[&ws].0,
            "switched off: the File tab lists no row for it"
        );
    }
}

/// c1 UX pass 1, finding 15: a workspace whose room refuses this device's writes is a row state
/// ("Server full, 3 changes waiting") that opens, and its full lines reach the page by id.
#[test]
fn a_full_room_is_a_row_state_and_a_storage_line() {
    use crate::session::{DeviceFacts, OwnState};
    let (mut net, a, _b) = pair();
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    let full = DeviceFacts {
        id: crate::session::hex(&WS),
        name: "Box job".to_owned(),
        state: OwnState::Full { waiting: 3 },
        storage_alert: "Box job is full on the server (1 MB).".to_owned(),
        ..DeviceFacts::default()
    };
    let shown =
        serde_json::from_str::<serde_json::Value>(&net.devices[a].0.view_json(0, &[full])).unwrap();
    let id = crate::session::hex(&WS);
    assert_eq!(
        shown["rowStates"][&id]["text"],
        "Server full, 3 changes waiting"
    );
    assert_eq!(shown["rowStates"][&id]["opens"], true);
    assert_eq!(
        shown["storage"][&id]["alert"],
        "Box job is full on the server (1 MB)."
    );
}
