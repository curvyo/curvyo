//! An open workspace document and the room (`specs/yccg-cloud` c1 fix round 5, UX pass 5 N21 to
//! N23): records received from another device are no unsaved change of this one, edits that
//! already went to the room reach the document's file when it is left unsaved (so this device
//! never shows a document the others moved past), and a save records the size it packed.

use curvyo_document_core::{pack, unpack};

use super::Session;
use super::align_test_support::draw_rect;
use super::workspace_sync_tests::{LID, joined, objects, open_document};

/// N21: B's open Lid receives A's edit; B made none, so B has nothing to save, and the record
/// still waits for Lid's file.
#[test]
fn a_received_edit_is_no_unsaved_change() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    assert!(!net.s(b).is_dirty());
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    assert_eq!(objects(net.s(b)), 2, "B sees A's rectangle");
    assert!(
        !net.s(b).is_dirty(),
        "a received edit is not B's unsaved change"
    );
    assert!(net.s(a).is_dirty(), "A's own edit is A's unsaved change");
    // B leaves Lid: A's record goes to Lid's file by the background writer.
    open_document(&mut net, b, 0xb4, &written[1].1);
    let items = net.s(b).take_background();
    assert!(
        items.iter().any(|i| i.document == LID),
        "the record waits for Lid's file"
    );
}

/// N21: an edit of B's own stays unsaved when another device's edit arrives after it.
#[test]
fn an_own_edit_stays_unsaved_when_a_received_one_follows() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    assert_eq!(objects(net.s(b)), 3);
    assert!(net.s(b).is_dirty());
}

/// N22: B draws in Lid (the room takes it at once), then leaves Lid without saving (Discard).
/// The edit is the room's: it goes to Lid's file like a received record, so B's Lid shows what
/// A's shows when it opens again, instead of an older file that never catches up.
#[test]
fn an_edit_the_room_took_reaches_the_file_when_left_unsaved() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    assert_eq!(objects(net.s(a)), 2, "the room took B's edit");
    // B leaves Lid unsaved.
    open_document(&mut net, b, 0xb4, &written[1].1);
    let items: Vec<_> = net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
        .collect();
    assert!(!items.is_empty(), "B's sent edit waits for Lid's file");
    // The background writer imports them into Lid's old file: B's Lid then shows the edit.
    let file = unpack(0xb9, &written[0].1).unwrap();
    for item in &items {
        file.import_shared_updates(&item.bytes).unwrap();
    }
    let reopened = Session::open(0xba, &pack(&file, "test").unwrap()).unwrap();
    assert_eq!(
        objects(&reopened),
        2,
        "Lid's file holds what the room holds"
    );
}

/// N23: a save's size register is the container that save packed, the document without the
/// previews a device joins into its own file, so a picture document's row does not jump when it
/// is first saved; before a written save there is no size to record.
#[test]
fn a_save_records_the_size_it_packed() {
    use curvyo_document_core::UnixMillis;
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    let at = UnixMillis::new(1_800_000_123_000);
    assert!(
        net.s(a).workspace_record_saved(at).is_err(),
        "nothing saved yet"
    );
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    let packed = net.s(a).pack_for_save().unwrap().len() as u64;
    net.s(a).mark_saved();
    net.s(a).workspace_record_saved(at).unwrap();
    let entries = net.s(a).workspace_channel().unwrap().list.entries();
    let lid = entries.iter().find(|e| e.document == Some(LID)).unwrap();
    assert_eq!(lid.summary.unwrap().bytes.0, packed);
}

/// N21 and N22: B opens Lid again from its older file before the background writer wrote it: the
/// records waiting for it (A's and B's own sent edit) are applied and are no unsaved change.
#[test]
fn reopening_applies_the_waiting_records_as_saved() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    open_document(&mut net, b, 0xb4, &written[1].1);
    open_document(&mut net, b, 0xb5, &written[0].1);
    net.run(50);
    assert_eq!(objects(net.s(b)), 3);
    assert!(!net.s(b).is_dirty(), "nothing of B's own is unsaved");
}

/// B's runner after a reload: a new session resumed from the marker the page wrote last, its
/// records not yet in files gone with the old session's memory.
fn reload_runner(net: &mut super::sync_test_support::Net, b: usize, peer: u64) {
    let (_, keys) = net.s(b).take_key_update().unwrap_or_default();
    let marker = net.s(b).take_workspace_marker().expect("the marker");
    net.set_link(b, false);
    net.set_link(b, true);
    let mut runner = Session::new(peer);
    assert!(runner.resume_workspace(
        &marker.share_json,
        &marker.keyring_log,
        &marker.list,
        "Box job",
        "Ben",
        keys,
        &super::sync_test_support::seeds(2, 7),
        net.now,
    ));
    net.devices[b] = super::sync_test_support::Device {
        session: runner,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.pump();
}

/// c1 fix round 6, N22: B draws in Lid (the room stores it), A draws after it, B leaves Lid
/// unsaved (Discard). The holder's mark pass reads Lid's file before the writer wrote B's sent
/// edit into it, and the app reloads before that write. A mark the file cannot hold stays, so the
/// marker's cursor stays before B's own record: the catch-up brings it back into Lid's file.
#[test]
fn a_discarded_edit_reaches_the_file_after_a_reload_before_its_write() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    assert_eq!(objects(net.s(a)), 3, "the room took B's edit");
    assert_eq!(objects(net.s(b)), 3);
    // Discard: B opens Left; Lid's file is still the old one.
    open_document(&mut net, b, 0xb4, &written[1].1);
    net.run(300);
    if net.s(b).workspace_stored_documents().contains(&LID) {
        let marked = net.s(b).workspace_mark_stored(LID, &written[0].1).unwrap();
        assert!(
            marked.is_none_or(|bytes| {
                let file = unpack(0xbe, &bytes).unwrap();
                file.version() == unpack(0xbf, &written[0].1).unwrap().version()
            }),
            "a mark never claims what the file lacks"
        );
        net.s(b).workspace_stored_written(LID);
    }
    reload_runner(&mut net, b, 0xb6);
    net.run(3_000);
    let file = unpack(0xb9, &written[0].1).unwrap();
    for item in net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
    {
        // Before the fix, A's record waited for B's (it builds on it), which never came.
        let _ = file.import_shared_updates(&item.bytes);
    }
    let reopened = Session::open(0xba, &pack(&file, "test").unwrap()).unwrap();
    assert_eq!(
        objects(&reopened),
        3,
        "Lid's file gets B's own edit back after the reload"
    );
}

/// c1 fix round 6, N22: B's edit is pushed and its `Ack` still on the way when B leaves Lid
/// unsaved. The writer puts the sent edit into Lid's file, but the file does not say the room
/// holds it: it stays unsent until the `Ack` is marked, so a reload before the `Ack` sends it
/// again instead of losing it for the other devices.
#[test]
fn a_sent_edit_written_into_its_file_is_not_acknowledged_by_it() {
    use super::workspace_sync_tests::WORKSPACE;
    use crate::background_writer::{BackgroundWriter, Waiting};
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    net.delay = Some((b, 9_000));
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    open_document(&mut net, b, 0xb4, &written[1].1);
    let mut writer = BackgroundWriter::new(0xb8);
    for item in net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
    {
        writer.add(
            LID,
            Waiting {
                seq: item.seq,
                kind: item.kind,
                bytes: item.bytes,
            },
        );
    }
    let out = writer.write_for(LID, WORKSPACE, &written[0].1, 0).unwrap();
    let file = unpack(0xbb, &out.bytes).unwrap();
    assert_eq!(
        Session::open(0xbc, &out.bytes).map(|s| objects(&s)).ok(),
        Some(2)
    );
    assert!(
        out.unsent,
        "the file has changes the room has not acknowledged"
    );
    assert_ne!(
        file.workspace_share().unwrap().synced_version,
        file.version(),
        "the sent edit is not acknowledged by being written"
    );
}

/// c1 fix round 8, N32: a cloud document whose unsaved edits the room acknowledged keeps no
/// recovery copy (a reload is no crash); one with an edit the room has not taken does.
#[test]
fn only_edits_the_room_has_not_acknowledged_need_a_recovery_copy() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    assert!(net.s(b).is_dirty());
    assert!(net.s(b).workspace_edits_acknowledged());
    net.set_link(b, false);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    assert!(!net.s(b).workspace_edits_acknowledged());
    assert!(
        !Session::new(0xc1).workspace_edits_acknowledged(),
        "no workspace"
    );
}
