//! Discard of a cloud document's unsent edits (`specs/yccg-cloud` criterion 51 g to h, Frage ft2d
//! C, c1 fix round 10): an edit made while the link is down waits in the document, not in the
//! outbox, so Discard drops it and the room never gets it, while every edit the room took before
//! the cut stays; without Discard the edit goes out when the link is back.

use curvyo_document_core::{pack, unpack};

use super::Session;
use super::align_test_support::draw_rect;
use super::workspace_sync_tests::{LID, joined, objects, open_document};

/// B's connection is cut and B's transport says so (a closed socket).
fn cut(net: &mut super::sync_test_support::Net, b: usize) {
    net.set_link(b, false);
    let now = net.now;
    net.s(b).sync_disconnected(now);
    net.pump();
}

/// B's network is back; B reconnects and catches up.
fn restore(net: &mut super::sync_test_support::Net, b: usize) {
    net.set_link(b, true);
    let now = net.now;
    net.s(b).sync_network_back(now);
    net.run(15_000);
}

/// B's Lid's file with what B's background queue holds for it imported.
fn lid_file_after_leaving(
    net: &mut super::sync_test_support::Net,
    b: usize,
    lid: &[u8],
) -> Session {
    let file = unpack(0xb9, lid).unwrap();
    for item in net
        .s(b)
        .take_background()
        .into_iter()
        .filter(|i| i.document == LID)
    {
        let _ = file.import_shared_updates(&item.bytes);
    }
    Session::open(0xba, &pack(&file, "test").unwrap()).unwrap()
}

/// 51 h: B's edit before the cut is the room's; B's offline edit is discarded: after the link is
/// back A has the first and never the second, and B's Lid file holds the first only.
#[test]
fn a_discarded_offline_edit_never_reaches_the_room() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    assert_eq!(objects(net.s(a)), 2, "the room took B's first edit");
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    assert_eq!(objects(net.s(b)), 3);
    assert!(!net.s(b).workspace_edits_acknowledged());
    net.s(b).workspace_discard_unsent();
    open_document(&mut net, b, 0xb4, &written[1].1);
    let reopened = lid_file_after_leaving(&mut net, b, &written[0].1);
    assert_eq!(
        objects(&reopened),
        2,
        "Lid's file holds the room's edit only"
    );
    restore(&mut net, b);
    assert_eq!(objects(net.s(a)), 2, "A never gets the discarded edit");
}

/// 51 g: without Discard (an offline Save or a close that keeps them) the offline edit leaves
/// with the link and reaches the room when the link is back.
#[test]
fn an_offline_edit_kept_reaches_the_room_after_the_link_is_back() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    open_document(&mut net, b, 0xb4, &written[1].1);
    restore(&mut net, b);
    assert_eq!(objects(net.s(a)), 2, "A gets B's offline edit");
}

/// An offline edit of a document that stays open goes out when the link is back.
#[test]
fn an_offline_edit_goes_out_when_the_link_is_back() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    restore(&mut net, b);
    assert_eq!(objects(net.s(a)), 2);
    assert!(net.s(b).workspace_edits_acknowledged());
}

/// A Discard whose action did not leave the document (an Open dialog cancelled): the next edit
/// builds on the kept ones, so all of them go out once the link is back.
#[test]
fn an_edit_after_a_discard_that_did_not_leave_sends_everything() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(100);
    net.s(b).workspace_discard_unsent();
    draw_rect(net.s(b), (60.0, 60.0), (70.0, 70.0));
    restore(&mut net, b);
    assert_eq!(objects(net.s(a)), 3);
}

/// The facts the page's unsent rule reads (`lib/unsentEdits.ts`): a cloud document, every edit
/// acknowledged, the link online, the workspace settled.
#[test]
fn the_unsent_facts_follow_the_link() {
    use super::workspace_state::{FACT_ACKNOWLEDGED, FACT_CLOUD, FACT_ONLINE};
    assert_eq!(
        Session::new(0xc1).workspace_unsent_facts(),
        0,
        "no workspace"
    );
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    let facts = net.s(b).workspace_unsent_facts();
    assert_eq!(
        facts & (FACT_CLOUD | FACT_ACKNOWLEDGED | FACT_ONLINE),
        FACT_CLOUD | FACT_ACKNOWLEDGED | FACT_ONLINE
    );
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    assert_eq!(
        net.s(b).workspace_unsent_facts() & (FACT_CLOUD | FACT_ACKNOWLEDGED | FACT_ONLINE),
        FACT_CLOUD
    );
}

/// 51 h, a room that refuses writes (full): the push that met the refusal stays queued, the edits
/// after it wait in the document and Discard drops them; once the quota is raised A gets exactly
/// what B's Lid file keeps.
#[test]
fn a_discard_in_a_full_room_drops_the_edits_after_the_refusal() {
    use super::workspace_sync_tests::WORKSPACE;
    use curvyo_sync_core::{Bytes, Quotas, RoomId};
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    let used = net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0;
    net.relay.set_quotas(Quotas {
        room: Bytes(used + 200),
        total: None,
    });
    net.run_ticking(61_000);
    for n in 0..30 {
        let x = f64::from(n) * 12.0;
        draw_rect(net.s(b), (x, 0.0), (x + 10.0, 10.0));
        net.run(50);
    }
    assert!(
        net.s(b)
            .sync
            .as_ref()
            .unwrap()
            .client
            .write_blocked()
            .is_some()
    );
    assert_eq!(objects(net.s(b)), 31);
    net.s(b).workspace_discard_unsent();
    open_document(&mut net, b, 0xb4, &written[1].1);
    let kept = objects(&lid_file_after_leaving(&mut net, b, &written[0].1));
    assert!(
        kept < 31,
        "the edits after the refusal are dropped ({kept})"
    );
    net.relay.set_quotas(Quotas {
        room: Bytes(used * 100),
        total: None,
    });
    net.run_ticking(61_000);
    assert_eq!(
        objects(net.s(a)),
        kept,
        "A gets what B's file keeps, no more"
    );
}

/// R8: B discards its offline edit while the Discard's action has not left Lid yet (its dialog is
/// up); the link comes back and A's record arrives first. The arrival does not undo the Discard:
/// A never gets the edit and B's Lid file lacks it after the leave.
#[test]
fn a_record_arriving_after_a_discard_does_not_send_the_discarded_edit() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    net.s(b).workspace_discard_unsent();
    assert!(net.s(b).workspace_discard_pending());
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(300);
    restore(&mut net, b);
    assert_eq!(objects(net.s(b)), 3, "A's record arrived in B's open Lid");
    assert_eq!(objects(net.s(a)), 2, "A never gets the discarded edit");
    open_document(&mut net, b, 0xb4, &written[1].1);
    net.run(2_000);
    assert_eq!(objects(net.s(a)), 2, "nor after the leave");
    let reopened = lid_file_after_leaving(&mut net, b, &written[0].1);
    assert_eq!(
        objects(&reopened),
        2,
        "B's Lid file has A's edit, not the discarded one"
    );
}

/// N42: a Discard whose action did not leave Lid (a cancelled file chooser): the page opens Lid
/// again from its file, so the open document is the room's, nothing discarded goes out later and
/// nothing waits.
#[test]
fn a_discard_whose_action_did_not_leave_settles_on_the_rooms_content() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    draw_rect(net.s(b), (80.0, 10.0), (90.0, 20.0));
    net.run(300);
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    net.s(b).workspace_discard_unsent();
    // The action was cancelled: the page opens the same document again.
    assert!(net.s(b).workspace_discard_pending());
    open_document(&mut net, b, 0xb5, &written[0].1);
    assert!(!net.s(b).workspace_discard_pending());
    assert_eq!(
        objects(net.s(b)),
        2,
        "the pushed edit is back, the discarded one gone"
    );
    restore(&mut net, b);
    draw_rect(net.s(b), (40.0, 40.0), (45.0, 45.0));
    net.run(1_000);
    assert_eq!(
        objects(net.s(a)),
        3,
        "A has the pushed edit and the new one only"
    );
    assert_eq!(objects(net.s(b)), 3);
    assert_eq!(net.s(b).workspace_waiting(), 0, "nothing waits on B");
    assert_ne!(
        net.s(b).workspace_unsent_facts() & super::workspace_state::FACT_ACKNOWLEDGED,
        0,
        "B's open Lid is acknowledged"
    );
}

/// The page's unsent rule (`frontend/src/lib/unsentEdits.ts`) reads the same bits as
/// `workspace_unsent_facts` sets (architect review 4 S10).
#[test]
fn the_fact_bits_are_the_pages() {
    use super::workspace_state::{FACT_ACKNOWLEDGED, FACT_CLOUD, FACT_ONLINE, FACT_SETTLED};
    let page = include_str!("../../../frontend/src/lib/unsentEdits.ts");
    for (name, value) in [
        ("FACT_CLOUD", FACT_CLOUD),
        ("FACT_ACKNOWLEDGED", FACT_ACKNOWLEDGED),
        ("FACT_ONLINE", FACT_ONLINE),
        ("FACT_SETTLED", FACT_SETTLED),
    ] {
        assert!(
            page.contains(&format!("export const {name} = {value};")),
            "{name} = {value} on the page too"
        );
    }
}
