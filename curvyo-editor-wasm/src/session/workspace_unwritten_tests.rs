//! A file write the page could not carry out (`specs/yccg-cloud` c1 fix round 13, architect review 5
//! R11): the writer's worker forgot its records when it answered, so the session hands them out
//! again, and a later record that does not build on them never hides them.

use curvyo_document_core::DocumentVersion;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::Net;
use super::workspace_sync_tests::{LID, WORKSPACE, joined, objects, open_document};
use crate::background_writer::{BackgroundWriter, Waiting, Written};

/// The marker cursor device `i` would write now.
fn persisted(net: &Net, i: usize) -> u64 {
    let link = net.devices[i].session.sync.as_ref().unwrap();
    link.workspace
        .as_ref()
        .unwrap()
        .persisted_cursor(link.client.cursor())
}

/// Hands B's waiting records to `writer` and lets it write Lid's `file`, as its worker does; the
/// page has not written the answer yet.
fn answer(net: &mut Net, b: usize, writer: &mut BackgroundWriter, file: &[u8]) -> Written {
    for item in net.s(b).take_background() {
        writer.add(
            item.document,
            Waiting {
                seq: item.seq,
                kind: item.kind,
                bytes: item.bytes,
            },
        );
    }
    writer.write_for(LID, WORKSPACE, file, 0).unwrap()
}

/// A's record R for Lid is written by B's worker, but the page refuses the write (the editor opened
/// the workspace meanwhile). Then R2 arrives, a change of A's other replica that does not build
/// on R. Lid's file gets both, and the marker's cursor stays before R until then.
#[test]
fn a_refused_file_write_is_tried_again_and_a_later_record_does_not_hide_it() {
    let (mut net, a, b, written) = joined();
    let lid = written[0].1.clone();
    open_document(&mut net, a, 0xa2, &lid);
    net.run(500);
    // R2 is drawn on a copy that never saw R.
    let mut apart = Session::open(0xa9, &lid).unwrap();
    let start = apart.document.version();
    draw_rect(&mut apart, (80.0, 10.0), (90.0, 20.0));
    let r2 = apart.document.export_updates(&start).unwrap();
    assert_ne!(start, DocumentVersion::never());

    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(500);
    let r = net
        .s(b)
        .workspace_channel()
        .unwrap()
        .background
        .iter()
        .map(|item| item.seq)
        .min()
        .expect("R waits for Lid's file");
    let mut writer = BackgroundWriter::new(0xb8);
    let _ = answer(&mut net, b, &mut writer, &lid);
    net.s(b).background_unwritten(LID);
    assert!(persisted(&net, b) < r);

    net.s(a).document.import_shared_updates(&r2).unwrap();
    net.s(a).sync_export();
    net.run(500);
    let out = answer(&mut net, b, &mut writer, &lid);
    net.s(b).background_written(LID, out.through);
    let kept = objects(&Session::open(0xb9, &out.bytes).unwrap());
    let head = net
        .relay
        .room(&curvyo_sync_core::RoomId(WORKSPACE))
        .unwrap()
        .head_seq();
    assert_eq!(
        (kept, persisted(&net, b)),
        (3, head),
        "R and R2 in the file"
    );
}

/// Only the document whose write was refused goes back; another document's records stay with the
/// writer, and a document with nothing handed out changes nothing.
#[test]
fn only_the_refused_document_is_handed_out_again() {
    use super::workspace_sync_tests::LEFT;
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    draw_rect(net.s(a), (50.0, 50.0), (70.0, 70.0));
    net.run(500);
    open_document(&mut net, a, 0xa3, &written[1].1);
    draw_rect(net.s(a), (5.0, 5.0), (15.0, 15.0));
    net.run(500);
    let first = net.s(b).take_background();
    assert!(first.iter().any(|i| i.document == LEFT));
    net.s(b).background_unwritten([9; 16]);
    assert_eq!(net.s(b).take_background().len(), 0);
    net.s(b).background_unwritten(LID);
    let again = net.s(b).take_background();
    let lid: Vec<_> = first.into_iter().filter(|i| i.document == LID).collect();
    assert_eq!(again, lid);
}
