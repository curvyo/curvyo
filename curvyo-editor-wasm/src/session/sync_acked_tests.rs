//! Stored means acknowledged (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision 1): a shared
//! workspace's document file says the room holds a version only after the room's `Ack`; marks of
//! documents that are not open are written by the holder; the marker's cursor waits for them.

use curvyo_document_core::{Created, DocumentVersion, WorkspaceRoomRecord, pack, unpack};
use curvyo_sync_core::{Bytes, Quotas, RoomId};

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{Net, view};
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, joined, open_document};
use super::workspace_tree::ListEdit;

const NEW: [u8; 16] = [0x44; 16];

fn synced(file: &[u8]) -> DocumentVersion {
    unpack(1, file)
        .unwrap()
        .workspace_share()
        .unwrap()
        .synced_version
}

fn used(net: &Net) -> u64 {
    net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0
}

/// The room's newest sequence: every stored push takes one.
fn records(net: &Net) -> u64 {
    net.relay.room(&RoomId(WORKSPACE)).unwrap().head_seq()
}

fn quota(net: &mut Net, room: u64) {
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: None,
    });
}

/// The bytes of a document with `rects` rectangles and, when `picture`, one picture.
fn document_bytes(rects: u32, picture: bool) -> Vec<u8> {
    let mut made = Session::new(0xa7);
    for n in 0..rects {
        draw_rect(
            &mut made,
            (f64::from(n) * 12.0, 0.0),
            (f64::from(n) * 12.0 + 10.0, 10.0),
        );
    }
    if picture {
        let png = include_bytes!("../../../curvyo-image-core/tests/fixtures/images/png_rgba_8.png");
        made.import_begin_from(super::ImportOrigin::Paste, None);
        made.import_add(png, "");
        made.import_finish(false);
    }
    pack(&made.document, "test").unwrap()
}

/// Save to cloud's order on `i`: the file (nothing sent), the list node, the adoption.
fn save_to_cloud(net: &mut Net, i: usize, bytes: &[u8]) -> Vec<u8> {
    let marked = net.s(i).workspace_mark_document(NEW, bytes).unwrap();
    net.s(i)
        .workspace_list_edit(
            ListEdit::CreateDocument {
                path: vec!["New.curvyo".to_owned()],
                document: NEW,
            },
            Created {
                at: 1_800_000_100,
                id: [3; 16],
            },
        )
        .unwrap();
    let adopted = net.s(i).workspace_adopt_document(NEW, &marked).unwrap();
    assert_eq!(synced(&marked), DocumentVersion::never());
    adopted
}

/// The holder's write chain for one stored mark: read, mark, write, written.
fn write_mark(net: &mut Net, i: usize, document: [u8; 16], file: &[u8]) -> Vec<u8> {
    assert!(net.s(i).workspace_stored_documents().contains(&document));
    let marked = net
        .s(i)
        .workspace_mark_stored(document, file)
        .unwrap()
        .expect("the file gets the acknowledged version");
    net.s(i).workspace_stored_written(document);
    marked
}

fn marker_seq(net: &mut Net, i: usize) -> u64 {
    let marker = net.s(i).take_workspace_marker().expect("marker files");
    WorkspaceRoomRecord::from_bytes(&marker.share_json)
        .unwrap()
        .server_seq
}

/// Save to cloud into a full room: the stored file says "nothing acknowledged" until the room's
/// `Ack`, which comes once the quota is raised; then the holder writes the mark.
#[test]
fn a_save_into_a_full_room_is_marked_only_after_its_ack() {
    let (mut net, _, b, _) = joined();
    net.run(200);
    let room = used(&net) + 300;
    quota(&mut net, room);
    net.run_ticking(61_000);
    let adopted = save_to_cloud(&mut net, b, &document_bytes(60, false));
    net.run(3_000);
    assert_eq!(synced(&adopted), DocumentVersion::never());
    assert_eq!(
        net.s(b).workspace_stored_documents(),
        Vec::<[u8; 16]>::new()
    );
    quota(&mut net, 2_000_000_000);
    net.run_ticking(125_000);
    let marked = write_mark(&mut net, b, NEW, &adopted);
    assert_eq!(synced(&marked), unpack(1, &marked).unwrap().version());
    assert_eq!(
        net.s(b).workspace_stored_documents(),
        Vec::<[u8; 16]>::new()
    );
}

/// A slow link (answers 9 s late): the form does not wait; the late `Ack` makes the mark, the
/// marker's cursor waits for it, and the room holds the picture once.
#[test]
fn a_late_ack_is_marked_and_the_room_holds_the_picture_once() {
    let (mut net, _, b, _) = joined();
    net.run(200);
    let before = records(&net);
    net.delay = Some((b, 9_000));
    let adopted = save_to_cloud(&mut net, b, &document_bytes(2, true));
    net.run(12_000);
    assert!(
        net.s(b).workspace_stored_documents().is_empty(),
        "no Ack yet"
    );
    // The link is fast again: the reconnect's catch-up returns the stored push, its answer.
    net.end_delay();
    net.run(15_000);
    let head = net.relay.room(&RoomId(WORKSPACE)).unwrap().head_seq();
    assert!(
        marker_seq(&mut net, b) < head,
        "the cursor waits for the mark"
    );
    let marked = write_mark(&mut net, b, NEW, &adopted);
    assert_ne!(synced(&marked), DocumentVersion::never());
    net.run(20_000);
    // The reconnect read the room again from before the push: the writer writes what came.
    for item in net.s(b).take_background() {
        net.s(b).background_written(item.document, item.seq);
    }
    // The list node, the picture and the update: nothing went out twice.
    assert_eq!(records(&net), before + 3);
    assert_eq!(marker_seq(&mut net, b), head);
}

/// A push acknowledged after the maker switched documents marks the file it left.
#[test]
fn a_push_acked_after_a_switch_marks_the_document_left() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    net.delay = Some((a, 9_000));
    draw_rect(net.s(a), (50.0, 50.0), (60.0, 60.0));
    net.run(100);
    let lid = net.s(a).pack_for_save().unwrap();
    net.s(a).mark_saved();
    assert_ne!(synced(&lid), unpack(1, &lid).unwrap().version(), "not yet");
    open_document(&mut net, a, 0xa3, &written[1].1);
    net.run(12_000);
    net.end_delay();
    net.run(15_000);
    assert_eq!(net.s(a).workspace_stored_documents(), vec![LID]);
    let marked = write_mark(&mut net, a, LID, &lid);
    assert_eq!(synced(&marked), unpack(1, &marked).unwrap().version());
    assert!(!net.s(a).workspace_stored_documents().contains(&LEFT));
}

/// A push refused as full advances nothing: the open document's acknowledged version stays.
#[test]
fn a_refused_push_leaves_the_acknowledged_version() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    let saved = net.s(a).pack_for_save().unwrap();
    let room = used(&net) + 200;
    quota(&mut net, room);
    net.run_ticking(61_000);
    for n in 0..30 {
        draw_rect(
            net.s(a),
            (f64::from(n) * 12.0, 0.0),
            (f64::from(n) * 12.0 + 10.0, 10.0),
        );
    }
    net.run(2_000);
    assert_eq!(view(net.s(a))["workspace"]["headerLine"], "Server full");
    let file = net.s(a).pack_for_save().unwrap();
    assert_eq!(synced(&file), synced(&saved), "nothing acknowledged");
}

/// S4 (note 2026-12-17): a reload after an edit and a picture were stored and their `Ack`s lost
/// (the update that shows the picture waits for the picture's answer). The new session's catch-up
/// returns the own records; the acknowledged version advances by them, only the update that never
/// went out is sent, and the room holds the picture once.
#[test]
fn a_reload_after_a_lost_ack_sends_only_what_never_went_out() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(2_500);
    net.delay = Some((a, 9_000));
    draw_rect(net.s(a), (50.0, 50.0), (60.0, 60.0));
    net.run(300);
    let png = include_bytes!("../../../curvyo-image-core/tests/fixtures/images/png_rgba_8.png");
    net.s(a).import_begin_from(super::ImportOrigin::Paste, None);
    net.s(a).import_add(png, "");
    net.s(a).import_finish(false);
    net.run(300);
    let stored = records(&net);
    let files = super::sync_test_support::kept(&mut net, a);
    assert_ne!(synced(&files.0), unpack(1, &files.0).unwrap().version());
    // The app reloads: the old socket is gone, the session resumes from the marker.
    net.drop_delay();
    net.set_link(a, false);
    net.set_link(a, true);
    let reopened = super::sync_test_support::reopen(
        &net,
        0xa9,
        files,
        "Anna",
        &super::sync_test_support::seeds(1, 3),
    );
    net.devices[a] = super::sync_test_support::Device {
        session: reopened,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.pump();
    net.run(10_000);
    assert_eq!(records(&net), stored + 1, "only the update that waited");
    let file = net.s(a).pack_for_save().unwrap();
    assert_eq!(synced(&file), unpack(1, &file).unwrap().version());
}

/// S2 and S6 (note 2026-12-17): after a reload a document the full room refused is sent by the
/// workspace's holder after its catch-up, without being opened, and shows "Server full"; once the
/// quota is raised it goes out and the room holds it once.
#[test]
fn after_a_reload_the_holder_sends_a_refused_document_it_did_not_open() {
    let (mut net, _, b, written) = joined();
    net.run(200);
    let room = used(&net) + 300;
    quota(&mut net, room);
    net.run_ticking(61_000);
    let adopted = save_to_cloud(&mut net, b, &document_bytes(60, false));
    net.run(3_000);
    assert_eq!(view(net.s(b))["workspace"]["headerLine"], "Server full");
    // The app reloads: the runner resumes from the marker; the refused push is gone with it.
    let (_, keys) = net.s(b).take_key_update().unwrap_or_default();
    let marker = net.s(b).take_workspace_marker().expect("the marker");
    net.set_link(b, false);
    net.set_link(b, true);
    let mut runner = Session::new(0xb9);
    assert!(runner.resume_workspace(
        &marker.share_json,
        &marker.keyring_log,
        &marker.list,
        "Box job",
        "Ben",
        keys,
        &super::sync_test_support::seeds(2, 4),
        net.now,
    ));
    net.devices[b] = super::sync_test_support::Device {
        session: runner,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.pump();
    net.run_ticking(3_000);
    let due = net.s(b).workspace_sweep_due();
    assert!(due.iter().any(|(id, _)| *id == NEW), "{due:?}");
    assert!(
        net.s(b).workspace_sweep_due().is_empty(),
        "each listed once"
    );
    for (id, path) in due {
        let file = if id == NEW {
            adopted.clone()
        } else {
            written
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, bytes)| bytes.clone())
                .expect("a joined file")
        };
        net.s(b).workspace_send_unsent(id, &file).unwrap();
        net.s(b).workspace_swept(id);
    }
    net.run_ticking(3_000);
    assert_eq!(view(net.s(b))["workspace"]["headerLine"], "Server full");
    let head = records(&net);
    quota(&mut net, 2_000_000_000);
    net.run_ticking(125_000);
    assert_eq!(records(&net), head + 1, "stored once");
    assert_eq!(net.s(b).workspace_stored_documents(), vec![NEW]);
}
