//! A document's file is never left without records its marker cursor covers (`specs/yccg-cloud`
//! c1 fix round 12, UX passes 8 and 10, N39 and N47): an editor that opened the file as a local
//! document beside the workspace's background runner joins the runner's writes before it replaces
//! the file, and a file that lacks them all the same has the room read again when the link meets
//! it, so two devices never read "Synced" with different contents.

use curvyo_document_core::{pack, unpack};

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::Net;
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, joined, objects, open_document};
use crate::background_writer::{BackgroundWriter, Waiting};

/// Writes what waits on device `i` for Lid into `file`, as its background writer does; the file
/// then.
fn write_background(
    net: &mut Net,
    i: usize,
    writer: &mut BackgroundWriter,
    file: &[u8],
) -> Vec<u8> {
    for item in net.s(i).take_background() {
        writer.add(
            item.document,
            Waiting {
                seq: item.seq,
                kind: item.kind,
                bytes: item.bytes,
            },
        );
    }
    let out = writer.write_for(LID, WORKSPACE, file, 0).unwrap();
    net.s(i).background_written(LID, out.through);
    out.bytes
}

/// The cursor the marker of device `i` names now, and the room's newest sequence.
fn covered(net: &mut Net, i: usize) -> (u64, u64) {
    let link = net.devices[i].session.sync.as_ref().unwrap();
    let cursor = link.client.cursor();
    let persisted = link.workspace.as_ref().unwrap().persisted_cursor(cursor);
    let head = net
        .relay
        .room(&curvyo_sync_core::RoomId(WORKSPACE))
        .unwrap()
        .head_seq();
    (persisted, head)
}

/// N47's start: A has Lid open; B's link is with a background runner while B's editor shows Lid's
/// file with no link. A draws, B's runner writes A's record into the file and the marker's cursor
/// passes it. B's editor (Lid as it was before), the file, the net, A and B.
fn local_beside_the_runner() -> (Session, Vec<u8>, Net, usize, usize) {
    let (mut net, a, b, written) = joined();
    let lid = written[0].1.clone();
    open_document(&mut net, a, 0xa2, &lid);
    // B's runner: a session of no document that holds the link.
    let link = net.s(b).take_workspace_link().unwrap();
    net.devices[b].session = Session::new(0xb3);
    net.s(b).attach_workspace_link(link);
    net.run(500);
    let local = Session::open(0xb5, &lid).unwrap();
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(500);
    let file = write_background(&mut net, b, &mut BackgroundWriter::new(0xb8), &lid);
    assert_eq!(objects(&Session::open(0xb9, &file).unwrap()), 2);
    let (cursor, head) = covered(&mut net, b);
    assert_eq!(cursor, head, "the cursor passed A's record");
    (local, file, net, a, b)
}

/// B opens Lid with the link, as the page does: the file is read again after the link was
/// attached, and the other documents are swept.
fn reopen_lid(net: &mut Net, b: usize, file: &[u8]) {
    open_document(net, b, 0xb6, file);
    net.s(b).workspace_merge_open_file(file);
    net.pump();
    for (document, _) in net.s(b).workspace_sweep_due() {
        net.s(b).workspace_swept(document);
    }
}

/// The write: B's Save replaces the file, and A's record is still in it; reopened with the link, A
/// and B hold the same three objects.
#[test]
fn a_save_of_a_stale_document_keeps_the_records_of_its_file() {
    let (mut local, file, mut net, a, b) = local_beside_the_runner();
    draw_rect(&mut local, (80.0, 10.0), (90.0, 20.0));
    assert!(local.is_workspace_document());
    assert!(
        local.workspace_join_file(&file),
        "the save may replace the file"
    );
    let saved = local.pack_for_save().unwrap();
    local.mark_saved();
    assert!(!local.is_dirty());
    assert_eq!(objects(&Session::open(0xb9, &saved).unwrap()), 3);
    reopen_lid(&mut net, b, &saved);
    net.run(2_000);
    assert_eq!((objects(net.s(a)), objects(net.s(b))), (3, 3));
    assert!(net.s(b).workspace_settled());
}

/// The file joined is no change of the maker's: a clean document stays clean, and nothing the room
/// holds is counted as unsent.
#[test]
fn a_clean_document_joined_with_its_file_stays_clean_and_sends_nothing() {
    let (mut local, file, mut net, _, b) = local_beside_the_runner();
    assert!(local.workspace_join_file(&file));
    assert!(!local.is_dirty());
    let saved = local.pack_for_save().unwrap();
    let share = |bytes: &[u8]| unpack(0xb9, bytes).unwrap().workspace_share().unwrap();
    assert_eq!(share(&saved), share(&file));
    let (_, before) = covered(&mut net, b);
    net.s(b).workspace_send_unsent(LID, &saved).unwrap();
    net.run(500);
    assert_eq!(covered(&mut net, b).1, before);
}

/// A file whose history cannot be joined is not replaced; another document's file, or bytes that do
/// not open, never stand in the way of a save.
#[test]
fn a_file_that_cannot_be_joined_refuses_the_save() {
    let (mut local, file, ..) = local_beside_the_runner();
    let other = unpack(0xc1, &file).unwrap();
    let mut record = other.workspace_share().unwrap();
    record.document = LEFT;
    other.set_workspace_share(Some(record.clone()));
    assert!(local.workspace_join_file(&pack(&other, "test").unwrap()));
    assert_eq!(objects(&local), 1, "another document's file is not joined");
    assert!(local.workspace_join_file(b"damaged"));
    // The same document rebuilt without its history: nothing of it can be merged.
    let mut session = Session::new(0xc2);
    draw_rect(&mut session, (1.0, 1.0), (5.0, 5.0));
    session.document.wipe_history().unwrap();
    record.document = LID;
    session.document.set_workspace_share(Some(record));
    assert!(!local.workspace_join_file(&session.pack("test").unwrap()));
    assert_eq!(objects(&local), 1);
}

/// The resume: the file lacks A's record although the cursor covers it (written over by a build or
/// a program that did not join it). The link that meets it reads the room again, so B gets the
/// record back instead of reading "Synced" without it.
#[test]
fn a_file_that_lacks_a_covered_record_gets_it_from_the_room() {
    let (mut local, _, mut net, a, b) = local_beside_the_runner();
    draw_rect(&mut local, (80.0, 10.0), (90.0, 20.0));
    let stale = local.pack_for_save().unwrap();
    reopen_lid(&mut net, b, &stale);
    assert!(!net.s(b).workspace_settled(), "not \"Synced\" meanwhile");
    net.run(2_000);
    assert_eq!((objects(net.s(a)), objects(net.s(b))), (3, 3));
    // The writer's turn for the other documents the room was read again for.
    for item in net.s(b).take_background() {
        net.s(b).background_written(item.document, item.seq);
    }
    for (document, _) in net.s(b).workspace_sweep_due() {
        net.s(b).workspace_swept(document);
    }
    assert!(net.s(b).workspace_settled());
}

/// The same for a document that is not opened: the sweep's read of the file finds it.
#[test]
fn the_sweep_finds_a_file_that_lacks_a_covered_record() {
    let (local, _, mut net, _, b) = local_beside_the_runner();
    let stale = local.pack("test").unwrap();
    net.s(b).workspace_send_unsent(LID, &stale).unwrap();
    net.run(2_000);
    let healed = write_background(&mut net, b, &mut BackgroundWriter::new(0xb8), &stale);
    assert_eq!(objects(&Session::open(0xb9, &healed).unwrap()), 2);
}

/// A file whose own acknowledged version it does not hold is found without anything remembered of
/// this run: the room is read again.
#[test]
fn a_file_that_lacks_its_own_acknowledged_version_is_read_again() {
    let (local, file, mut net, a, b) = local_beside_the_runner();
    let stale = unpack(0xc1, &local.pack("test").unwrap()).unwrap();
    stale.set_workspace_share(unpack(0xc4, &file).unwrap().workspace_share());
    let stale = pack(&stale, "test").unwrap();
    net.s(b).workspace_channel_mut().unwrap().written.clear();
    reopen_lid(&mut net, b, &stale);
    net.run(2_000);
    assert_eq!((objects(net.s(a)), objects(net.s(b))), (2, 2));
}
