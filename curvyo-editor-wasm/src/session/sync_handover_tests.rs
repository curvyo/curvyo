//! The link of a shared workspace moving between holders (`specs/yccg-cloud` c1 fix round 4): the
//! sweep and the writer's records survive a hand-over (R1, R2), a received list change leaves
//! every device settled (N15), and a push a full room refused is stored once after the raise,
//! whether its document was opened meanwhile or not (N16).

use curvyo_document_core::{Created, pack};
use curvyo_sync_core::{Bytes, Quotas, RoomId};

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{Net, seeds};
use super::workspace_state_tests::sweep_all;
use super::workspace_sync::WorkspaceWrite;
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, joined, open_document, p};
use super::workspace_tree::ListEdit;

const NEW: [u8; 16] = [0x46; 16];

/// The room's newest sequence: every stored record takes one.
fn records(net: &Net) -> u64 {
    net.relay.room(&RoomId(WORKSPACE)).unwrap().head_seq()
}

fn used(net: &Net) -> u64 {
    net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0
}

fn quota(net: &mut Net, room: u64) {
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: None,
    });
}

/// The holder of device `i` changes (the editor's link goes to a background runner or back): the
/// socket closes, the link leaves the session, and a session opened from `file` (an empty one
/// without) takes it.
fn hand_over(net: &mut Net, i: usize, peer: u64, file: Option<&[u8]>) {
    let now = net.now;
    net.s(i).detach_workspace_link(now);
    net.pump();
    let link = net.s(i).take_workspace_link().expect("a workspace link");
    let mut holder = file.map_or_else(|| Session::new(peer), |f| Session::open(peer, f).unwrap());
    holder.attach_workspace_link(link);
    net.devices[i].session = holder;
    net.pump();
}

/// A sweep pass that sends: each due document's file from `files` goes out, then it is swept.
fn sweep_sending(net: &mut Net, i: usize, files: &[([u8; 16], Vec<u8>)]) -> Vec<[u8; 16]> {
    let due = net.s(i).workspace_sweep_due();
    for (id, _) in &due {
        if let Some((_, file)) = files.iter().find(|(d, _)| d == id) {
            net.s(i).workspace_send_unsent(*id, file).unwrap();
        }
        net.s(i).workspace_swept(*id);
    }
    due.into_iter().map(|(id, _)| id).collect()
}

fn file_of(written: &[(Vec<String>, Vec<u8>)], path: &str) -> Vec<u8> {
    written
        .iter()
        .find(|(at, _)| *at == p(path))
        .map(|(_, bytes)| bytes.clone())
        .expect("a joined file")
}

/// R1 (a): a sweep pass ends early when the link moves; what it was handed is swept by the next
/// holder, which then settles.
#[test]
fn a_sweep_cut_short_by_a_hand_over_is_finished_by_the_next_holder() {
    let (mut net, _, b, written) = joined();
    open_document(&mut net, b, 0xb3, &file_of(&written, "Lid.curvyo"));
    net.run(500);
    let due = net.s(b).workspace_sweep_due();
    assert_eq!(due.len(), 1, "{due:?}");
    // The pass ends here: the editor's link goes to a runner.
    hand_over(&mut net, b, 0xb4, None);
    net.run(1_000);
    sweep_all(&mut net, b);
    net.run(200);
    assert!(
        net.s(b).workspace_settled(),
        "the handed document was swept"
    );
}

/// R1 (b): a document swept before it was opened, edited offline and left, is swept again by the
/// next holder: the edit reaches the room once and the state ends settled.
#[test]
fn a_document_edited_offline_and_left_is_swept_again() {
    let (mut net, _, b, written) = joined();
    net.run(500);
    sweep_all(&mut net, b);
    net.set_link(b, false);
    net.run(10_000);
    assert!(!net.s(b).sync_online());
    open_document(&mut net, b, 0xb3, &file_of(&written, "Lid.curvyo"));
    draw_rect(net.s(b), (60.0, 60.0), (70.0, 70.0));
    net.run(100);
    let lid = net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    // The link goes to the runner (Close workspace), still offline.
    hand_over(&mut net, b, 0xb5, None);
    let before = records(&net);
    net.set_link(b, true);
    net.run(30_000);
    assert!(net.s(b).sync_online());
    // The writer writes what the catch-up brought for the file first; then the sweep.
    for item in net.s(b).take_background() {
        net.s(b).background_written(item.document, item.seq);
    }
    assert_eq!(records(&net), before, "nothing sent before the sweep");
    let swept = sweep_sending(&mut net, b, &[(LID, lid)]);
    assert!(swept.contains(&LID), "{swept:?}");
    net.run(3_000);
    assert_eq!(records(&net), before + 1, "the edit, once");
    net.run(200);
    assert!(net.s(b).workspace_settled());
}

/// R2: records handed to the old holder's writer go to the next holder's writer, so the
/// workspace settles without a reload.
#[test]
fn records_handed_to_the_old_writer_go_to_the_next_holder() {
    let (mut net, a, b, written) = joined();
    net.run(500);
    sweep_all(&mut net, b);
    open_document(&mut net, a, 0xa3, &file_of(&written, "Sides/Left.curvyo"));
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(2_000);
    let handed = net.s(b).take_background();
    assert!(
        handed.iter().any(|item| item.document == LEFT),
        "{handed:?}"
    );
    hand_over(&mut net, b, 0xb6, None);
    net.run(1_000);
    let again = net.s(b).take_background();
    assert_eq!(
        again.iter().map(|item| item.seq).collect::<Vec<_>>(),
        handed.iter().map(|item| item.seq).collect::<Vec<_>>(),
        "the next writer takes them again"
    );
    for item in again {
        net.s(b).background_written(item.document, item.seq);
    }
    sweep_all(&mut net, b);
    net.run(200);
    assert!(net.s(b).workspace_settled());
}

/// N15: three devices; one changes the list; every one of them settles ("In sync"), the
/// receivers too.
#[test]
fn a_received_list_change_leaves_every_device_settled() {
    let (mut net, a, b, _) = joined();
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    net.pump();
    let c = net.add(Session::new(0xc2));
    net.s(c)
        .join_workspace(&link, "Cleo", "Box job", &seeds(3, 0), now)
        .unwrap();
    net.pump();
    net.run(1_000);
    for write in net.s(c).take_workspace_writes() {
        if let WorkspaceWrite::Document { document, .. } = write {
            net.s(c).workspace_document_written(document);
        }
    }
    net.run(500);
    net.s(b)
        .workspace_list_edit(
            ListEdit::CreateFolder {
                path: vec!["Spare".to_owned()],
            },
            Created {
                at: 1_800_000_100,
                id: [5; 16],
            },
        )
        .unwrap();
    net.run(3_000);
    for i in [a, b, c] {
        sweep_all(&mut net, i);
    }
    net.run(500);
    for (i, who) in [(a, "the maker"), (b, "the changer"), (c, "the third")] {
        assert_eq!(net.s(i).workspace_waiting(), 0, "{who}");
        assert!(net.s(i).workspace_settled(), "{who}");
    }
}

/// The bytes of a document with one rectangle and one picture.
fn picture_document() -> Vec<u8> {
    let mut made = Session::new(0xa7);
    draw_rect(&mut made, (0.0, 0.0), (10.0, 10.0));
    let png = include_bytes!("../../../curvyo-image-core/tests/fixtures/images/png_rgba_8.png");
    made.import_begin_from(super::ImportOrigin::Paste, None);
    made.import_add(png, "");
    made.import_finish(false);
    pack(&made.document, "test").unwrap()
}

/// Save to cloud on device `i` as the page runs it: the file stored (`workspace_mark_document`),
/// the list node, the adoption. The stored file.
fn save_to_cloud(net: &mut Net, i: usize, bytes: &[u8]) -> Vec<u8> {
    let stored = net.s(i).workspace_mark_document(NEW, bytes).unwrap();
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
    net.s(i).workspace_adopt_document(NEW, &stored).unwrap();
    stored
}

/// N16: Save to cloud into the open workspace of a full room; the switch moves the link to a
/// runner (which sweeps) and back to the editor, which opens the stored file; once the quota is
/// raised the room holds the list node, the picture and the update once each.
#[test]
fn a_refused_save_into_the_open_workspace_is_stored_once_after_the_raise() {
    let (mut net, _, b, written) = joined();
    net.run(500);
    sweep_all(&mut net, b);
    let before = records(&net);
    let room = used(&net) + 600;
    quota(&mut net, room);
    net.run_ticking(61_000);
    let stored = save_to_cloud(&mut net, b, &picture_document());
    net.run_ticking(3_000);
    hand_over(&mut net, b, 0xb7, None);
    net.run_ticking(3_000);
    let mut files = vec![(NEW, stored.clone())];
    files.extend([
        (LID, file_of(&written, "Lid.curvyo")),
        (LEFT, file_of(&written, "Sides/Left.curvyo")),
    ]);
    sweep_sending(&mut net, b, &files);
    net.run_ticking(1_000);
    hand_over(&mut net, b, 0xb8, Some(&stored));
    net.run_ticking(5_000);
    sweep_sending(&mut net, b, &files);
    assert!(records(&net) < before + 3, "the room refused the picture");
    quota(&mut net, 2_000_000_000);
    net.run_ticking(125_000);
    assert_eq!(
        records(&net),
        before + 3,
        "list node, picture, update: once"
    );
}

/// N16, the same without the document opened: the runner keeps the refused push.
#[test]
fn a_refused_save_into_a_workspace_not_opened_is_stored_once_after_the_raise() {
    let (mut net, _, b, written) = joined();
    net.run(500);
    sweep_all(&mut net, b);
    let before = records(&net);
    let room = used(&net) + 600;
    quota(&mut net, room);
    net.run_ticking(61_000);
    let stored = save_to_cloud(&mut net, b, &picture_document());
    net.run_ticking(3_000);
    hand_over(&mut net, b, 0xb7, None);
    let files = vec![
        (NEW, stored),
        (LID, file_of(&written, "Lid.curvyo")),
        (LEFT, file_of(&written, "Sides/Left.curvyo")),
    ];
    net.run_ticking(3_000);
    sweep_sending(&mut net, b, &files);
    quota(&mut net, 2_000_000_000);
    net.run_ticking(125_000);
    assert_eq!(
        records(&net),
        before + 3,
        "list node, picture, update: once"
    );
}
