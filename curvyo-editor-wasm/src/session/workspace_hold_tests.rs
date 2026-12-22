//! What keeps an own acknowledged edit and a received record from being lost on a device or in
//! the room (`specs/yccg-cloud` c1 fix round 8, architect review 3 R1 and R2, UX pass 7 N22 and
//! N24): an open document's save releases only what it holds, a snapshot never covers what a
//! file lacks, the open document catches up with what the previous holder wrote into its file,
//! and a record it could not hold is tried again on a timer.

use curvyo_document_core::pack;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{Net, seeds};
use super::workspace_channel::{BackgroundItem, BackgroundKind, DocumentPlace, WorkspaceWrite};
use super::workspace_sync_tests::{LID, WORKSPACE, joined, objects, open_document};
use crate::background_writer::{BackgroundWriter, Waiting};

/// The files a joiner wrote: path and bytes.
type Written = Vec<(Vec<String>, Vec<u8>)>;

/// The marker cursor device `i` would write now.
fn persisted(net: &Net, i: usize) -> u64 {
    let link = net.devices[i].session.sync.as_ref().unwrap();
    link.workspace
        .as_ref()
        .unwrap()
        .persisted_cursor(link.client.cursor())
}

/// The room's newest sequence.
fn head(net: &Net) -> u64 {
    net.relay
        .room(&curvyo_sync_core::RoomId(WORKSPACE))
        .unwrap()
        .head_seq()
}

/// B draws E1 in Lid (the room stores and acknowledges it), goes offline, draws E2 that never
/// goes out, and leaves Lid unsaved (Discard) by opening Left: no sent edit is kept, Lid's mark
/// is E1's acknowledgement, and Lid's file is the old one. Returns the net, A, B, the files and
/// E1's sequence.
fn discarded_with_an_unexported_edit() -> (Net, usize, usize, Written, u64) {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    assert_eq!(objects(net.s(a)), 2, "the room took E1");
    let e1 = head(&net);
    net.set_link(b, false);
    net.run(300);
    // The link has not noticed the cut yet: the edit waits for the catch-up and never goes out.
    let link = net.s(b).sync.as_mut().unwrap();
    link.export_wait = true;
    link.online = false;
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    open_document(&mut net, b, 0xb4, &written[1].1);
    assert!(
        net.s(b).take_background().iter().all(|i| i.document != LID),
        "E2 never went out, so no sent edit is kept for Lid"
    );
    (net, a, b, written, e1)
}

/// R1: B opens Lid again from its old file (which lacks E1) and saves while still offline. The
/// save must not release E1's acknowledgement: the marker stays before E1, the workspace is not
/// "Synced", and once online the room is read again so E1 comes back into the open document and
/// the next save's file.
#[test]
fn an_acknowledged_edit_the_reopened_file_lacks_comes_back_before_synced() {
    let (mut net, _a, b, written, e1) = discarded_with_an_unexported_edit();
    open_document(&mut net, b, 0xb5, &written[0].1);
    assert_eq!(objects(net.s(b)), 1, "Lid's old file lacks E1");
    net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    assert!(
        persisted(&net, b) < e1,
        "a save of a document lacking E1 does not release its acknowledgement"
    );
    assert!(!net.s(b).workspace_settled());
    net.set_link(b, true);
    net.run(4_000);
    assert_eq!(objects(net.s(b)), 2, "E1 is back in the open document");
    let saved = net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    let reopened = Session::open(0xbd, &saved).unwrap();
    assert_eq!(objects(&reopened), 2, "and in the saved file");
    net.run(500);
    // The room read again gives Left its snapshot part too: Left's writer writes it.
    for item in net.s(b).take_background() {
        net.s(b).background_written(item.document, item.seq);
    }
    assert!(persisted(&net, b) >= e1);
    let channel = net.s(b).workspace_channel().unwrap();
    assert!(channel.marks.hold().is_none() && channel.unapplied.is_empty());
}

/// R2: a snapshot due while Lid's file lacks B's own acknowledged E1 is not built (the relay would
/// prune E1 and every later join would lack it). The mark pass reads the room again, E1 comes
/// back for Lid's file, and only then is the snapshot built; a device that joins after it has E1.
#[test]
fn a_snapshot_waits_for_an_own_edit_its_file_lacks_and_a_later_join_gets_it() {
    let (mut net, a, b, written, _) = discarded_with_an_unexported_edit();
    net.set_link(b, true);
    net.run(3_000);
    let covers = head(&net);
    net.s(b).workspace_snapshot_asked(covers);
    assert_eq!(
        net.s(b).workspace_snapshot_ready(),
        None,
        "Lid's file lacks B's own E1"
    );
    assert!(net.s(b).workspace_stored_documents().contains(&LID));
    assert!(
        net.s(b)
            .workspace_mark_stored(LID, &written[0].1)
            .unwrap()
            .is_none()
    );
    net.run(4_000);
    let items: Vec<_> = net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
        .collect();
    assert!(!items.is_empty(), "E1 came back for Lid's file");
    let mut writer = BackgroundWriter::new(0xb8);
    for item in items {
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
    net.s(b).background_written(LID, out.through);
    let mut lid = out.bytes;
    if let Some(bytes) = net.s(b).workspace_mark_stored(LID, &lid).unwrap() {
        lid = bytes;
    }
    net.s(b).workspace_stored_written(LID);
    let ready = net.s(b).workspace_snapshot_ready();
    assert!(ready.is_some(), "built once Lid's file holds E1");
    for (id, place) in net.s(b).workspace_snapshot_documents() {
        assert_eq!(place, DocumentPlace::File(vec!["Lid.curvyo".to_owned()]));
        net.s(b).add_workspace_snapshot_document(id, lid.clone());
    }
    net.s(b).finish_workspace_snapshot([8; 16]).unwrap();
    net.pump();
    net.run(1_000);
    let room = net
        .relay
        .room(&curvyo_sync_core::RoomId(WORKSPACE))
        .unwrap();
    assert_eq!(Some(room.snapshot_seq()), ready);
    // C joins after the snapshot: Lid has E1.
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    net.pump();
    let c = net.add(Session::new(0xc2));
    net.s(c)
        .join_workspace(&link, "Cleo", "Box job", &seeds(3, 0), now)
        .unwrap();
    net.pump();
    net.run(2_000);
    let lid_of_c = net
        .s(c)
        .take_workspace_writes()
        .into_iter()
        .find_map(|w| match w {
            WorkspaceWrite::Document {
                document, bytes, ..
            } if document == LID => Some(bytes),
            _ => None,
        })
        .expect("Lid for C");
    assert_eq!(objects(&Session::open(0xc9, &lid_of_c).unwrap()), 2);
}

/// N22 and N24: B's background holder hands a record of A's for Lid to its writer; the editor
/// reads Lid's file, then the writer writes the record into the file and reports it, and only
/// then does the holder hand its link to the editor. The link no longer carries the record, so
/// the open document lacked it under "Synced" until the workspace was opened again, and a save
/// wrote the file without it. Read again after the hand-over, the file brings it in as a
/// received record: no unsaved change, and the save keeps it.
#[test]
fn a_record_the_previous_holder_wrote_after_the_editor_read_the_file_reaches_the_document() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    // B's link is held in the background: no document of the workspace is open there.
    let link = net.s(b).take_workspace_link().unwrap();
    let mut holder = Session::new(0xb6);
    holder.attach_workspace_link(link);
    net.devices[b].session = holder;
    net.pump();
    net.run(2_500);
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(500);
    let items: Vec<_> = net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
        .collect();
    assert!(!items.is_empty(), "A's record waits for Lid's file");
    // The editor reads Lid's file now.
    let mut editor = Session::open(0xb7, &written[0].1).unwrap();
    // The writer writes the record and reports it before the hand-over.
    let mut writer = BackgroundWriter::new(0xb8);
    for item in items {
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
    net.s(b).background_written(LID, out.through);
    let link = net.s(b).take_workspace_link().unwrap();
    editor.attach_workspace_link(link);
    net.devices[b].session = editor;
    net.pump();
    net.run(500);
    assert_eq!(objects(net.s(b)), 1, "the link no longer carries it");
    assert!(net.s(b).workspace_merge_open_file(&out.bytes));
    assert_eq!(
        objects(net.s(b)),
        2,
        "A's rectangle is in the open document"
    );
    assert!(!net.s(b).is_dirty(), "a received record, no change of B's");
    assert!(!net.s(b).workspace_merge_open_file(&out.bytes), "once");
    let saved = net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    assert_eq!(objects(&Session::open(0xbd, &saved).unwrap()), 2);
    net.run(500);
    assert_eq!(objects(net.s(a)), 2, "nothing went out again as B's own");
}

/// N24: a received record that builds on a change B's open Lid lacked waits among the records it
/// does not hold. When that change comes in another way (here straight into the document, as a
/// file merge brings it), the record goes in on the retry timer, not only when another record
/// arrives; until then the workspace is not "Synced".
#[test]
fn a_record_the_open_document_cannot_hold_is_tried_again_on_a_timer() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    // X and Y on X, made on a copy of Lid elsewhere.
    let maker = Session::open(0xa9, &written[0].1).unwrap();
    let mut maker = maker;
    let start = maker.document.version();
    draw_rect(&mut maker, (80.0, 10.0), (90.0, 20.0));
    let x = maker.document.export_updates(&start).unwrap();
    let after_x = maker.document.version();
    draw_rect(&mut maker, (50.0, 50.0), (70.0, 70.0));
    let y = maker.document.export_updates(&after_x).unwrap();
    // Y arrived and did not go in.
    let channel = net.s(b).workspace_channel_mut().unwrap();
    channel.unsaved.push(BackgroundItem {
        seq: 900,
        document: LID,
        kind: BackgroundKind::Update,
        bytes: y,
    });
    channel.unapplied.insert((900, false));
    assert!(!net.s(b).workspace_settled(), "Syncing while Y waits");
    // X comes in without a record arriving.
    net.s(b).document.import_shared_updates(&x).unwrap();
    let now = net.now;
    net.s(b)
        .sync_tick(now.plus(super::workspace_retry::RETRY_MS + 1));
    assert_eq!(objects(net.s(b)), 3, "Y went in on the timer");
    assert!(net.s(b).workspace_channel().unwrap().unapplied.is_empty());
    let _ = (a, pack);
}
