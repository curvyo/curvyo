//! A workspace snapshot built while the open document holds edits that did not go out
//! (`specs/yccg-cloud` criterion 51 h, c1 fix round 13, architect review 5 R13): it carries what the
//! room has or gets from this device's queue, never a held or discarded edit or its picture.

use std::sync::Arc;

use curvyo_document_core::{Affine, AssetHash, Document, NewImage};

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{Net, seeds};
use super::workspace_channel::WorkspaceWrite;
use super::workspace_sync_tests::{LID, joined, objects, open_document};

/// The files a joiner wrote: path and bytes.
type Written = Vec<(Vec<String>, Vec<u8>)>;

/// B's connection is cut and B's transport says so.
fn cut(net: &mut Net, b: usize) {
    net.set_link(b, false);
    let now = net.now;
    net.s(b).sync_disconnected(now);
    net.pump();
}

/// B's network is back; B reconnects and catches up.
fn restore(net: &mut Net, b: usize) {
    net.set_link(b, true);
    let now = net.now;
    net.s(b).sync_network_back(now);
    net.run(15_000);
}

/// A and B with Lid open and caught up; B's own edit went out and is saved.
fn both_in_lid() -> (Net, usize, usize, Written) {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(500);
    assert_eq!(objects(net.s(a)), 2, "the room took B's first edit");
    save(&mut net, b);
    (net, a, b, written)
}

/// B saves its open document; the file.
fn save(net: &mut Net, b: usize) -> Vec<u8> {
    let file = net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    file
}

/// The room asks B for a snapshot of everything up to now.
fn ask(net: &mut Net, b: usize) {
    let covers = net.s(b).sync.as_ref().unwrap().client.cursor();
    net.s(b).workspace_snapshot_asked(covers);
}

/// B's page builds the snapshot that is due from its files.
fn build(net: &mut Net, b: usize, written: &Written) {
    assert!(net.s(b).workspace_snapshot_ready().is_some());
    for (id, _) in net.s(b).workspace_snapshot_documents() {
        net.s(b)
            .add_workspace_snapshot_document(id, written[1].1.clone());
    }
    net.s(b).finish_workspace_snapshot([8; 16]).unwrap();
    net.pump();
}

/// A third device joins by A's invite: Lid as the room gives it.
fn lid_of_a_joiner(net: &mut Net, a: usize) -> Session {
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    net.pump();
    let c = net.add(Session::new(0xc2));
    net.s(c)
        .join_workspace(&link, "Cleo", "Box job", &seeds(3, 0), now)
        .unwrap();
    net.pump();
    net.run(2_000);
    let lid = net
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
    let mut opened = Session::open(0xc9, &lid).unwrap();
    // What the snapshot does not cover follows as records.
    for item in net.s(c).take_background() {
        if item.document == LID {
            let _ = opened.document.import_shared_updates(&item.bytes);
        }
    }
    opened.sync_frame_start();
    opened
}

fn picture(document: &Document, bytes: &'static [u8]) -> AssetHash {
    document
        .add_images(&[NewImage {
            bytes: Arc::from(bytes),
            placement: Affine::new(10.0, 0.0, 0.0, 10.0, 0.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap();
    AssetHash::of(bytes)
}

/// R13: a snapshot is due, the link drops, B draws E (held), the snapshot is built and kept for the
/// next connection, B answers Discard. The snapshot goes out with the link: a device that joins
/// after it never sees E, and has the edit B sent before the cut.
#[test]
fn a_snapshot_built_with_a_held_edit_does_not_carry_it_to_the_room() {
    let (mut net, a, b, written) = both_in_lid();
    ask(&mut net, b);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    assert_eq!(objects(net.s(b)), 3);
    build(&mut net, b, &written);
    net.s(b).workspace_discard_unsent();
    open_document(&mut net, b, 0xb4, &written[1].1);
    restore(&mut net, b);
    assert_eq!(objects(net.s(a)), 2, "A never gets the discarded edit");
    let joined = lid_of_a_joiner(&mut net, a);
    assert_eq!(objects(&joined), 2, "nor does a device that joins");
}

/// The same with the Discard before the build, and without one: a held edit that is kept reaches
/// the joiner as a record of its own.
#[test]
fn a_held_edit_that_is_kept_follows_the_snapshot_as_a_record() {
    for discard in [true, false] {
        let (mut net, a, b, written) = both_in_lid();
        ask(&mut net, b);
        cut(&mut net, b);
        draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
        net.run(300);
        if discard {
            net.s(b).workspace_discard_unsent();
        }
        // A colour noted since the last save is no edit that ends the Discard.
        let colour = "#112233".to_owned();
        net.s(b).palettes.pending_history.push(colour);
        build(&mut net, b, &written);
        assert_eq!(net.s(b).workspace_discard_pending(), discard);
        restore(&mut net, b);
        let expected = if discard { 2 } else { 3 };
        assert_eq!(objects(net.s(a)), expected, "discard {discard}");
        let joined = lid_of_a_joiner(&mut net, a);
        assert_eq!(objects(&joined), expected, "discard {discard}");
    }
}

/// The pictures of the snapshot are those of the version it shows: the one B sent is in it, the one
/// B held is not.
#[test]
fn a_snapshot_carries_the_sent_picture_and_not_the_held_one() {
    let (mut net, a, b, written) = both_in_lid();
    let sent = picture(&net.s(b).document, b"sent picture");
    net.run(500);
    assert!(net.s(a).document.asset(&sent).is_some());
    save(&mut net, b);
    ask(&mut net, b);
    cut(&mut net, b);
    let held = picture(&net.s(b).document, b"held picture");
    net.run(300);
    build(&mut net, b, &written);
    net.s(b).workspace_discard_unsent();
    open_document(&mut net, b, 0xb4, &written[1].1);
    restore(&mut net, b);
    let joined = lid_of_a_joiner(&mut net, a);
    assert!(joined.document.asset(&sent).is_some(), "the sent picture");
    assert!(joined.document.asset(&held).is_none(), "the held picture");
    assert_eq!(objects(&joined), 3);
}

/// Lid is opened again while the link is down (its first export still waits for the catch-up), A's
/// record received before is in it, and B draws E. The snapshot holds A's record and not E.
#[test]
fn a_snapshot_of_a_document_opened_offline_keeps_the_rooms_records() {
    let (mut net, a, b, written) = both_in_lid();
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(500);
    assert_eq!(objects(net.s(b)), 3);
    let file = save(&mut net, b);
    ask(&mut net, b);
    cut(&mut net, b);
    open_document(&mut net, b, 0xb5, &file);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    build(&mut net, b, &written);
    net.s(b).workspace_discard_unsent();
    open_document(&mut net, b, 0xb6, &written[1].1);
    restore(&mut net, b);
    let joined = lid_of_a_joiner(&mut net, a);
    assert_eq!(objects(&joined), 3, "A's record and B's first, not E");
}

/// What the file carried and this build does not know (ADR dqvc decision 9) stays in the snapshot,
/// also when it is packed from the version that went out.
#[test]
fn a_snapshot_without_the_held_edit_keeps_an_unknown_feature() {
    use super::view_only_tests::file_of;
    let (mut net, _, b, written) = joined();
    let lid = curvyo_document_core::unpack(0xb1, &written[0].1).unwrap();
    let feature = serde_json::json!({"future.note": {"v": 1, "level": "optional", "since": "9.0"}});
    open_document(&mut net, b, 0xb3, &file_of(&lid, &feature));
    net.run(2_500);
    let entries = |bytes: &[u8]| {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
        let mut text = String::new();
        let mut manifest = zip.by_name("manifest.json").unwrap();
        manifest.read_to_string(&mut text).unwrap();
        text.contains("future.note")
    };
    let whole = net.s(b).snapshot_open_document().unwrap();
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    let without = net.s(b).snapshot_open_document().unwrap();
    assert_eq!(objects(&Session::open(0xc8, &without).unwrap()), 1);
    assert!(entries(&whole) && entries(&without));
}
