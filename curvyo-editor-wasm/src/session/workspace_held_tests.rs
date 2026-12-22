//! Edits held in the open cloud document while its link is offline, resyncing or refused
//! (`specs/yccg-cloud` c1 fix round 11, architect review 4 R7): a record applied meanwhile never
//! counts them as gone out, so they reach the room once the link is back.

use curvyo_sync_core::{Bytes, Quotas, RoomId};

use super::align_test_support::draw_rect;
use super::sync_test_support::Net;
use super::workspace_state::FACT_ACKNOWLEDGED;
use super::workspace_sync_tests::{WORKSPACE, joined, objects, open_document};

/// A and B with Lid open, online and caught up.
fn both_in_lid() -> (Net, usize, usize) {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    open_document(&mut net, b, 0xb3, &written[0].1);
    net.run(2_500);
    (net, a, b)
}

/// B's connection is cut and B's transport says so.
fn cut(net: &mut Net, b: usize) {
    net.set_link(b, false);
    let now = net.now;
    net.s(b).sync_disconnected(now);
    net.pump();
}

/// Whether the room acknowledged every edit of B's open document.
fn acknowledged(net: &mut Net, b: usize) -> bool {
    net.s(b).workspace_unsent_facts() & FACT_ACKNOWLEDGED != 0
}

/// (a) B draws offline while A draws; B comes back and a frame applies A's catch-up record
/// before the link is online again. A gets B's offline edit and B reads acknowledged.
#[test]
fn an_offline_edit_survives_a_catch_up_record_applied_before_online() {
    let (mut net, a, b) = both_in_lid();
    cut(&mut net, b);
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(300);
    // B's network is back; every frame the relay sends B arrives on its own, with a frame start
    // after it (the catch-up's records come before its end, which raises Online).
    net.delay = Some((b, 60_000));
    net.set_link(b, true);
    let now = net.now;
    net.s(b).sync_network_back(now);
    net.pump();
    net.deliver_held_framewise();
    net.run(3_000);
    assert_eq!(objects(net.s(b)), 3, "B has A's edit");
    assert_eq!(objects(net.s(a)), 3, "A gets B's offline edit");
    assert!(acknowledged(&mut net, b), "B reads acknowledged");
    draw_rect(net.s(b), (80.0, 80.0), (90.0, 90.0));
    net.run(500);
    assert_eq!(objects(net.s(a)), 4, "and B's later edits");
}

/// (b) An edit made between `Resyncing` and `Online` (the room read again, no cut) reaches the
/// room, although the resync's records are applied before the link is online again.
#[test]
fn an_edit_made_during_a_resync_reaches_the_room() {
    let (mut net, a, b) = both_in_lid();
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(500);
    assert_eq!(objects(net.s(b)), 2);
    net.delay = Some((b, 60_000));
    let head = net.relay.room(&RoomId(WORKSPACE)).unwrap().head_seq();
    net.s(b).refetch(head);
    assert!(!net.s(b).sync.as_ref().unwrap().online, "resyncing");
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.s(b).sync_frame_start();
    net.pump();
    net.deliver_held_framewise();
    net.run(3_000);
    assert_eq!(
        objects(net.s(a)),
        3,
        "A gets the edit made during the resync"
    );
    assert!(acknowledged(&mut net, b));
}

/// (c) A full room: B's push is refused and B's later edits wait; A's small push still fits and
/// reaches B. Once the quota is raised, A has every edit of B's.
#[test]
fn edits_held_in_a_full_room_survive_a_record_that_fits() {
    let (mut net, a, b) = both_in_lid();
    let used = net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0;
    net.relay.set_quotas(Quotas {
        room: Bytes(used + 600),
        total: None,
    });
    net.run_ticking(61_000);
    // One large push (many shapes in one frame) does not fit.
    for n in 0..40 {
        let x = f64::from(n) * 12.0;
        draw_rect(net.s(b), (x, 200.0), (x + 10.0, 210.0));
    }
    net.run(300);
    assert!(
        net.s(b)
            .sync
            .as_ref()
            .unwrap()
            .client
            .write_blocked()
            .is_some(),
        "B's push was refused"
    );
    draw_rect(net.s(b), (20.0, 60.0), (30.0, 70.0));
    net.run(300);
    draw_rect(net.s(a), (60.0, 60.0), (70.0, 70.0));
    net.run(500);
    assert_eq!(objects(net.s(b)), 43, "A's small push reached B");
    net.relay.set_quotas(Quotas {
        room: Bytes(used * 100),
        total: None,
    });
    net.run_ticking(61_000);
    assert_eq!(objects(net.s(a)), 43, "A has every edit of B's");
    assert!(acknowledged(&mut net, b));
}
