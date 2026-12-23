//! `specs/yccg-cloud` c1 on the session: the registers of a save, the workspace summary, and the
//! verdict, retry and cancel of a new workspace (`ux-notes.md` 18.10 answers A2 to A4).

use std::collections::BTreeSet;

use curvyo_document_core::{ByteCount, Document, UnixMillis, pack};
use curvyo_sync_core::{Bytes, Gate, Login, Millis, Quotas, Relay, RoomId};
use curvyo_ui_core::cloud_list_text::NotMade;

use super::Session;
use super::sync_test_support::{Net, SERVER, seeds};
use super::workspace_summary::MakeVerdict;
use super::workspace_sync_tests::{joined, open_document};
use crate::WorkspaceShareBuilder;

pub(super) const NEW_ROOM: [u8; 16] = [0x91; 16];
const NEW_DOC: [u8; 16] = [0x92; 16];

/// The caller's side of New workspace: the ids drawn once, one empty document, the share built.
pub(super) fn new_share(room: [u8; 16], document: [u8; 16]) -> crate::session::PreparedShare {
    let empty = pack(&Document::new(0x7a), "test").unwrap();
    let mut builder = WorkspaceShareBuilder::new(room, 0xc1, 1_800_000_000, [4; 16]);
    builder
        .add_new_document(&["Untitled.curvyo".to_owned()], &empty, document)
        .unwrap();
    builder.finish([6; 16]).0
}

pub(super) fn start_new(net: &mut Net) -> usize {
    let a = net.add(Session::new(0xc1));
    let now = net.now;
    net.s(a)
        .share_workspace(
            SERVER,
            "Anna",
            "Untitled",
            new_share(NEW_ROOM, NEW_DOC),
            &seeds(1, 0),
            now,
        )
        .unwrap();
    a
}

pub(super) fn quotas(net: &mut Net, room: u64, total: Option<u64>) {
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: total.map(Bytes),
    });
}

pub(super) fn genesis_count(net: &Net) -> usize {
    net.relay
        .room(&RoomId(NEW_ROOM))
        .unwrap()
        .index()
        .keyring
        .len()
}

/// Criteria 45b and 56b: a save writes the three registers of the open document in the list
/// and they reach the other device with the rest of the list.
#[test]
fn a_save_writes_the_registers_and_the_other_device_reads_them() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    let at = UnixMillis::new(1_800_000_123_000);
    net.s(a)
        .workspace_record_save(ByteCount(4_321), at)
        .unwrap();
    net.run(300);
    let own = net.s(a).workspace_summary().unwrap();
    assert_eq!(own.documents, Some(2));
    assert_eq!(own.modified, Some(at));
    // Share wrote no registers for the scanned documents (R7): the other document has none yet,
    // so there is no sum to show (criterion 45c).
    assert_eq!(own.bytes, None);
    let theirs = net.s(b).workspace_summary().unwrap();
    assert_eq!(theirs, own);
    let entries = net.s(b).workspace_channel().unwrap().list.entries();
    let lid = entries
        .iter()
        .find(|e| e.document == Some(super::workspace_sync_tests::LID))
        .unwrap();
    let summary = lid.summary.unwrap();
    assert_eq!((summary.bytes.0, summary.pages), (4_321, 1));
}

/// No open workspace document, no registers: nothing is written and nothing is claimed.
#[test]
fn a_save_without_an_open_workspace_document_writes_nothing() {
    let (mut net, a, _, _) = joined();
    // The session shares the workspace but holds no document of it open.
    assert!(
        net.s(a)
            .workspace_record_save(ByteCount(1), UnixMillis::new(1))
            .is_err()
    );
    let mut alone = Session::new(5);
    assert!(
        alone
            .workspace_record_save(ByteCount(1), UnixMillis::new(1))
            .is_err()
    );
    assert!(alone.workspace_summary().is_none());
}

/// A4 step 2: the epoch key is there to be stored before the first connection action, and the
/// verdict reads waiting until the relay stored the snapshot, then stored.
#[test]
fn a_new_workspace_gives_its_key_before_the_socket_and_is_stored_at_the_end() {
    let mut net = Net::new();
    let a = start_new(&mut net);
    let (room, keys) = net.s(a).take_key_update().expect("key before any socket");
    assert_eq!(room, crate::session::hex(&NEW_ROOM));
    assert_eq!(keys.len(), 1);
    assert_eq!(net.s(a).workspace_make_verdict(), MakeVerdict::Waiting);
    net.pump();
    net.run(300);
    assert_eq!(net.s(a).workspace_make_verdict(), MakeVerdict::Stored);
    assert_eq!(genesis_count(&net), 1);
}

/// A3 and A4: a full cloud refuses the first snapshot, the verdict says the cloud is full, and
/// Create again drives the same session: stored after the operator raised the limit, one
/// genesis only.
#[test]
fn a_full_cloud_refuses_and_the_retry_reuses_the_session() {
    let mut net = Net::new();
    quotas(&mut net, 2_000_000_000, Some(300));
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert_eq!(
        net.s(a).workspace_make_verdict(),
        MakeVerdict::Refused(NotMade::CloudFull)
    );
    assert_eq!(genesis_count(&net), 1);
    quotas(&mut net, 2_000_000_000, None);
    let now = net.now;
    net.s(a).workspace_retry_make(now);
    net.pump();
    net.run(500);
    assert_eq!(net.s(a).workspace_make_verdict(), MakeVerdict::Stored);
    assert_eq!(genesis_count(&net), 1);
}

/// A4: Create pressed before the genesis was admitted reconnects at once with the same genesis.
#[test]
fn a_retry_before_admission_sends_the_same_genesis() {
    let mut net = Net::new();
    let a = net.add(Session::new(0xc1));
    net.set_link(a, false);
    let now = net.now;
    net.s(a)
        .share_workspace(
            SERVER,
            "Anna",
            "Untitled",
            new_share(NEW_ROOM, NEW_DOC),
            &seeds(1, 0),
            now,
        )
        .unwrap();
    net.pump();
    net.run(200);
    assert_eq!(net.s(a).workspace_make_verdict(), MakeVerdict::Waiting);
    assert!(net.relay.room(&RoomId(NEW_ROOM)).is_none(), "nothing there");
    net.set_link(a, true);
    let now = net.now;
    net.s(a).workspace_retry_make(now);
    net.pump();
    net.run(500);
    assert_eq!(net.s(a).workspace_make_verdict(), MakeVerdict::Stored);
    assert_eq!(genesis_count(&net), 1);
}

/// A4 Cancel: an admitted room is deleted by its admin, so nothing stays on the server.
#[test]
fn cancel_deletes_an_admitted_room() {
    let mut net = Net::new();
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert!(net.relay.room(&RoomId(NEW_ROOM)).is_some());
    net.s(a).delete_from_server().unwrap();
    net.pump();
    net.run(300);
    assert!(
        net.relay.room(&RoomId(NEW_ROOM)).is_none(),
        "the room is gone"
    );
}

/// Criterion 44d: a cloud that requires a login refuses a browser with no owner; the verdict is
/// the login one and no room exists.
#[test]
fn a_cloud_that_requires_a_login_makes_no_room() {
    let mut net = Net::new();
    net.relay = Relay::new().with_gate(Gate {
        login: Login::Required {
            grace_end: Millis(0),
        },
        enabled: BTreeSet::new(),
        ..Gate::default()
    });
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert_eq!(
        net.s(a).workspace_make_verdict(),
        MakeVerdict::Refused(NotMade::LoginRequired)
    );
    assert!(net.relay.room(&RoomId(NEW_ROOM)).is_none());
}

/// The page's path from a save to the row: the session's summary text is what the group is
/// given, with the workspace id as hex, and the group's view carries it back to the rows.
#[test]
fn the_pages_strings_carry_a_save_from_the_session_to_the_groups_row() {
    use crate::cloud_list_glue as page;
    let (mut net, a, _b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    // A save that was written: the size registered is the one it packed (N23).
    let _ = net.s(a).pack_for_save().unwrap();
    net.s(a).mark_saved();
    assert!(page::record_save(net.s(a), 1_800_000_123_000.0, None));
    let json = page::session_summary_json(net.s(a));
    let sent: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(sent["documents"], 2);
    assert_eq!(sent["modified"], 1_800_000_123_000_i64);
    assert!(
        sent["bytes"].is_null(),
        "the other document was never saved since the share: no partial sum"
    );

    let mut group = crate::DeviceGroupGlue::create(
        SERVER,
        [0x6e; 16],
        "Browser",
        &seeds(7, 0),
        9,
        Millis(1_800_000_000_000),
    )
    .unwrap();
    let id = crate::session::hex(&super::workspace_sync_tests::WORKSPACE);
    group.switch_workspace(super::workspace_sync_tests::WORKSPACE, "Box job", true);
    assert!(page::write_summary(
        &mut group,
        &id,
        &json,
        1_800_000_124_000.0
    ));
    let view: serde_json::Value = serde_json::from_str(&group.view_json(0, &[])).unwrap();
    let row = &view["workspaces"][0];
    assert_eq!(row["name"], "Box job");
    assert_eq!(row["summary"]["documents"], 2);
    assert_eq!(row["summary"]["modified"], 1_800_000_123_000_i64);
    assert!(row["summary"]["bytes"].is_null());
    assert!(
        !page::write_summary(&mut group, "not hex", &json, 1.0),
        "a bad id writes nothing"
    );
    assert!(!page::write_summary(&mut group, &id, "{", 1.0));
    // A workspace nobody saved in has no summary object, never zeros.
    let other = crate::session::hex(&[0x44; 16]);
    group.switch_workspace([0x44; 16], "Lid kit", true);
    let view: serde_json::Value = serde_json::from_str(&group.view_json(0, &[])).unwrap();
    let lid = view["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == other)
        .unwrap();
    assert!(lid["summary"].is_null());
}

/// Save to cloud adopts a new document in a workspace this session does not hold open: its
/// registers are written for that document, and the summary counts it.
#[test]
fn a_document_adopted_without_being_open_gets_its_registers() {
    use crate::cloud_list_glue as page;
    let (mut net, a, b, _) = joined();
    let list = |net: &mut Net, i: usize| net.s(i).workspace_channel().unwrap().list.entries().len();
    let before = list(&mut net, a);
    let doc = [0x66; 16];
    net.s(a)
        .workspace_list_edit(
            super::ListEdit::CreateDocument {
                path: vec!["Poster.curvyo".to_owned()],
                document: doc,
            },
            curvyo_document_core::Created {
                at: 1_800_000_000,
                id: [9; 16],
            },
        )
        .unwrap();
    let bytes = pack(&Document::new(5), "test").unwrap();
    net.s(a).workspace_adopt_document(doc, &bytes).unwrap();
    let two = Document::new(6);
    two.add_page();
    let file = pack(&two, "test").unwrap();
    assert!(page::record_document(
        net.s(a),
        &crate::session::hex(&doc),
        &file,
        1_800_000_200_000.0
    ));
    net.run(300);
    assert_eq!(list(&mut net, b), before + 1);
    let summary = net.s(b).workspace_summary().unwrap();
    assert_eq!(summary.documents, Some(3));
    assert_eq!(summary.modified.unwrap().get(), 1_800_000_200_000);
    let registers = net
        .s(b)
        .workspace_channel()
        .unwrap()
        .list
        .entries()
        .into_iter()
        .find(|e| e.document == Some(doc))
        .unwrap()
        .summary
        .unwrap();
    assert_eq!(registers.pages, 2, "R6: the project's own page count");
    assert_eq!(registers.bytes.0, file.len() as u64);
    assert!(!page::record_document(net.s(a), "nope", &file, 1.0));
    assert!(!page::record_document(
        net.s(a),
        &crate::session::hex(&doc),
        b"junk",
        1.0
    ));
}
