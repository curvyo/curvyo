//! Records another device sent to an open workspace document while this device saves it (`specs/
//! yccg-cloud` c1 fix round 6, UX pass 6 N24 and N28): a save never counts a record as written
//! into the file that is not in the document it packed, and a record applied while the save's
//! bytes are written is no unsaved change of this device.

use super::align_test_support::draw_rect;
use super::sync_test_support::{Device, reopen, seeds};
use super::workspace_sync_tests::{LID, joined, objects, open_document};

/// N24: A's edit reaches B's open Lid while B's Ctrl+S packs it, before a frame of B's applied it.
/// The bytes on disk lack the record; the save must not release it, or the marker's cursor passes
/// it and a reload of B never brings it back (B shows Lid without A's edit under "Synced").
#[test]
fn a_record_received_during_a_save_is_on_the_device_after_a_reload() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    // A draws; B's socket receives the record, no frame of B's has applied it yet.
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    let now = net.now;
    net.s(a).sync_tick(now);
    net.s(a).sync_frame_start();
    net.pump();
    // B's save: the bytes go to disk, then the next frame shows A's edit.
    let (_, keys) = net.s(b).take_key_update().unwrap_or_default();
    let file = net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    net.run(300);
    assert_eq!(objects(net.s(b)), 3);
    let marker = net.s(b).take_workspace_marker().expect("the marker");
    // B reloads: Lid opens from the file it saved and the workspace resumes from the marker.
    net.set_link(b, false);
    net.set_link(b, true);
    let reopened = reopen(&net, 0xb7, (file, marker, keys), "Ben", &seeds(2, 8));
    net.devices[b] = Device {
        session: reopened,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.pump();
    net.run(3_000);
    assert_eq!(objects(net.s(b)), 3, "A's edit is on B after the reload");
}

/// N28: B saves its own edit and A's edit arrives while B's bytes are written. B made no change
/// since the pack, so the document is saved once the write is done ("*" goes); A's record still
/// waits for Lid's file.
#[test]
fn an_edit_received_while_a_save_is_written_leaves_the_document_saved() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    let _bytes = net.s(b).pack_for_save().unwrap();
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    assert_eq!(
        objects(net.s(b)),
        3,
        "B shows A's edit while its write runs"
    );
    net.s(b).mark_saved();
    assert!(!net.s(b).is_dirty(), "nothing of B's own is unsaved");
    // A's record is not in the bytes B wrote: leaving Lid hands it to the background writer.
    open_document(&mut net, b, 0xb4, &written[1].1);
    let items = net.s(b).take_background();
    assert!(
        items.iter().any(|i| i.document == LID),
        "A's record waits for Lid's file"
    );
}

/// N28: an own edit made after the pack stays unsaved when the write is done.
#[test]
fn an_own_edit_after_the_pack_stays_unsaved() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    let _bytes = net.s(b).pack_for_save().unwrap();
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(300);
    draw_rect(net.s(b), (100.0, 10.0), (110.0, 20.0));
    net.s(b).mark_saved();
    assert!(net.s(b).is_dirty());
}
