//! Document files that lack records the room holds (`specs/yccg-cloud` c1 fix round 7, the
//! round 6 kit run: P3 on W1 had 26 objects, W2 and the desktop 33, all "Synced"): a record the
//! document does not hold is never counted as written, keeps the workspace from "Synced", and
//! the device fetches the room again so what it builds on comes back.

use curvyo_document_core::unpack;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{Device, Net, seeds};
use super::workspace_channel::WorkspaceWrite;
use super::workspace_sync_tests::{LID, WORKSPACE, joined, objects, open_document};
use crate::background_writer::{BackgroundWriter, Waiting};

/// `share.json` with its cursor moved to `cursor`.
fn with_cursor(share_json: &[u8], cursor: u64) -> Vec<u8> {
    let mut json: serde_json::Value = serde_json::from_slice(share_json).unwrap();
    json["server_seq"] = cursor.into();
    serde_json::to_vec(&json).unwrap()
}

/// The files a joiner wrote: path and bytes.
type Written = Vec<(Vec<String>, Vec<u8>)>;

/// A, B and C ("Cleo", the third device) with Lid open on each; the files B wrote.
fn three_on_lid() -> (Net, [usize; 3], Written) {
    let (mut net, a, b, written) = joined();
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
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    open_document(&mut net, c, 0xc3, &written[0].1);
    net.run(2_500);
    (net, [a, b, c], written)
}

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

/// The P3 case on W1: the room delivers B a record that builds on history B's Lid lacks (here a
/// change of C's that went out without what it builds on, so fetching the room again does not
/// bring it either). Before the fix B's Ctrl+S counted the record as written: the marker's cursor
/// passed it, B read "Synced" with Lid lacking it, and a reload never brought it back. Now the
/// record keeps the cursor and "Syncing" until what it builds on arrives, then goes in.
#[test]
fn a_record_the_document_cannot_hold_is_never_counted_as_written() {
    let (mut net, [anna, ben, cleo], _) = three_on_lid();
    // C's X stays on C: its link counts it as gone out (N26's shape, for a document).
    let before_x = net.s(cleo).document.version();
    draw_rect(net.s(cleo), (80.0, 10.0), (90.0, 20.0));
    let x = net.s(cleo).document.version();
    net.s(cleo).sync.as_mut().unwrap().exported = x;
    // C's Y, on X, goes out alone.
    draw_rect(net.s(cleo), (50.0, 50.0), (70.0, 70.0));
    net.run(3_000);
    let y = head(&net);
    assert_eq!(objects(net.s(ben)), 1, "Y cannot go into B's Lid without X");
    // B saves (Ctrl+S) and its marker would be written now.
    let file = net.s(ben).pack_for_save().unwrap();
    net.s(ben).mark_saved();
    net.run(500);
    assert!(
        persisted(&net, ben) < y,
        "the marker's cursor stays before Y while Lid lacks it"
    );
    assert!(!net.s(ben).workspace_settled(), "B is not \"Synced\"");
    assert!(!net.s(anna).workspace_settled(), "neither is A");
    // C sends X after all: Y goes in on A and B.
    net.s(cleo).sync.as_mut().unwrap().exported = before_x;
    draw_rect(net.s(cleo), (20.0, 60.0), (30.0, 70.0));
    net.run(3_000);
    for i in [anna, ben, cleo] {
        assert_eq!(objects(net.s(i)), 4, "X, Y and C's third edit on {i}");
    }
    let file2 = net.s(ben).pack_for_save().unwrap();
    net.s(ben).mark_saved();
    net.run(500);
    assert_eq!(objects(&Session::open(0xbd, &file2).unwrap()), 4);
    let channel = net.s(ben).workspace_channel().unwrap();
    assert!(
        channel.unapplied.is_empty() && channel.unsaved.is_empty(),
        "the save holds every record of Lid"
    );
    assert_eq!(objects(&Session::open(0xbe, &file).unwrap()), 1);
}

/// W1's P3 as the `IndexedDB` log shows it: B's Lid file lacks B's own edit X while the marker's
/// cursor is past X; C draws Y on X while B holds Lid in the background, so B's writer cannot
/// write Y. The writer's failure fetches the room again: X comes back and both reach the file.
#[test]
fn a_file_the_writer_cannot_advance_gets_what_it_lacks_from_the_room() {
    let (mut net, [_, b, c], written) = three_on_lid();
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(500);
    let cursor = net.s(b).sync.as_ref().unwrap().client.cursor();
    let (_, keys) = net.s(b).take_key_update().unwrap_or_default();
    let marker = net.s(b).take_workspace_marker().expect("the marker");
    net.set_link(b, false);
    // B comes back with Left open, Lid's file without X, the cursor past X.
    let mut back = Session::open(0xb7, &written[1].1).unwrap();
    assert!(back.resume_workspace(
        &with_cursor(&marker.share_json, cursor),
        &marker.keyring_log,
        &marker.list,
        "Box job",
        "Ben",
        keys,
        &seeds(2, 9),
        net.now,
    ));
    net.devices[b] = Device {
        session: back,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.set_link(b, true);
    net.pump();
    net.run(1_000);
    draw_rect(net.s(c), (50.0, 50.0), (70.0, 70.0));
    net.run(1_000);
    let mut lid = written[0].1.clone();
    let mut writer = BackgroundWriter::new(0xb8);
    let feed = |net: &mut Net, writer: &mut BackgroundWriter| {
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
    };
    feed(&mut net, &mut writer);
    assert!(
        writer.write_for(LID, WORKSPACE, &lid, 0).is_err(),
        "Y builds on X, which Lid's file lacks"
    );
    net.s(b).background_write_failed(LID);
    net.run(2_000);
    feed(&mut net, &mut writer);
    let out = writer.write_for(LID, WORKSPACE, &lid, 10_000).unwrap();
    lid = out.bytes;
    net.s(b).background_written(LID, out.through);
    assert_eq!(objects(&Session::open(0xb9, &lid).unwrap()), 3, "X and Y");
    assert_eq!(unpack(0xba, &lid).unwrap().object_ids().len(), 3);
}
