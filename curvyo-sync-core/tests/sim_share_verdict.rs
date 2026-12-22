//! `specs/yccg-cloud` PR c1 (plan C1.4; ux-notes 18.10 answers A3 and A4): a new share learns
//! whether its first snapshot was stored by the `Pong` after it, tells a full room from a full
//! cloud by the last `Usage`, and a retry drives the same session without a second genesis.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{Bytes, FullCause, NackReason, Quotas, SessionEvent, ShareSnapshot};
use support::ROOM;
use support::sim::Net;

fn drawing(objects: u32) -> Document {
    let doc = Document::new(100);
    for n in 0..objects {
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(f64::from(n) * 6.0, 0.0),
            width: Length::from_mm(5.0),
            height: Length::from_mm(5.0),
        });
    }
    doc
}

fn quotas(net: &mut Net, room: u64, total: Option<u64>) {
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: total.map(Bytes),
    });
}

fn verdict(net: &Net, i: usize) -> Option<ShareSnapshot> {
    net.clients[i].session().share_snapshot()
}

fn snapshots_due(net: &Net, i: usize) -> usize {
    net.clients[i].count(|e| matches!(e, SessionEvent::SnapshotDue { .. }))
}

fn genesis_count(net: &Net) -> usize {
    net.relay.room(&ROOM).unwrap().index().keyring.len()
}

/// A4: the share's first snapshot is stored, and the session says so once the `Pong` after it
/// arrived; before the share is admitted there is no verdict at all.
#[test]
fn a_stored_share_snapshot_is_told_by_the_pong_after_it() {
    let mut net = Net::new(21);
    let a = net.add_client(1);
    net.share(a, ROOM, drawing(3));
    assert_eq!(verdict(&net, a), None, "not admitted yet");
    assert!(
        net.run_until(3_000, |n| verdict(n, a) == Some(ShareSnapshot::Stored))
            .is_some()
    );
    assert_eq!(snapshots_due(&net, a), 1);
    assert_eq!(genesis_count(&net), 1);
    // A later snapshot is not the share's: the verdict stays.
    net.run(2_000);
    assert_eq!(verdict(&net, a), Some(ShareSnapshot::Stored));
}

/// A3 and A4: the room's own quota refuses the first snapshot: refused `full`, the room's.
#[test]
fn a_snapshot_over_the_room_quota_is_refused_as_the_rooms() {
    let mut net = Net::new(22);
    quotas(&mut net, 700, None);
    let a = net.add_client(1);
    net.share(a, ROOM, drawing(40));
    assert!(
        net.run_until(3_000, |n| matches!(
            verdict(n, a),
            Some(ShareSnapshot::Refused(_))
        ))
        .is_some()
    );
    assert_eq!(
        verdict(&net, a),
        Some(ShareSnapshot::Refused(NackReason::Full))
    );
    assert_eq!(net.clients[a].session().full_cause(), Some(FullCause::Room));
    assert_eq!(
        genesis_count(&net),
        1,
        "the genesis is never refused as full"
    );
}

/// A3: the instance total refuses it while the room's quota has space: the cloud's. A retry after
/// the operator raised the total stores it, with no second genesis (A4).
#[test]
fn a_snapshot_over_the_cloud_total_is_the_clouds_and_a_retry_stores_it() {
    let mut net = Net::new(23);
    quotas(&mut net, 2_000_000_000, Some(700));
    let a = net.add_client(1);
    net.share(a, ROOM, drawing(40));
    assert!(
        net.run_until(3_000, |n| matches!(
            verdict(n, a),
            Some(ShareSnapshot::Refused(_))
        ))
        .is_some()
    );
    assert_eq!(
        verdict(&net, a),
        Some(ShareSnapshot::Refused(NackReason::Full))
    );
    assert_eq!(
        net.clients[a].session().full_cause(),
        Some(FullCause::Cloud)
    );
    // Retrying while still full is refused again, and asks nothing twice at once.
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().retry_share(now);
    net.pump(a);
    net.run(1_000);
    assert_eq!(snapshots_due(&net, a), 2);
    assert_eq!(
        verdict(&net, a),
        Some(ShareSnapshot::Refused(NackReason::Full))
    );
    quotas(&mut net, 2_000_000_000, None);
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().retry_share(now);
    net.pump(a);
    assert!(
        net.run_until(3_000, |n| verdict(n, a) == Some(ShareSnapshot::Stored))
            .is_some()
    );
    assert_eq!(net.clients[a].session().full_cause(), None);
    assert_eq!(genesis_count(&net), 1);
}

/// A4: the connection drops after the snapshot went out and before its `Pong`: the verdict is
/// open again, and the next catch-up asks for the snapshot again.
#[test]
fn a_lost_verdict_is_asked_again_after_the_reconnect() {
    let mut net = Net::new(24);
    let a = net.add_client(1);
    net.share(a, ROOM, drawing(3));
    assert!(net.run_until(3_000, |n| snapshots_due(n, a) == 1).is_some());
    // The snapshot and its `Ping` are in flight; the cut drops them.
    net.set_link(a, false);
    net.run(100);
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().disconnected(now);
    net.pump(a);
    assert_eq!(verdict(&net, a), Some(ShareSnapshot::Waiting));
    net.set_link(a, true);
    net.network_back(a);
    assert!(
        net.run_until(5_000, |n| verdict(n, a) == Some(ShareSnapshot::Stored))
            .is_some()
    );
    assert_eq!(snapshots_due(&net, a), 2);
    assert_eq!(genesis_count(&net), 1);
}

/// A4: Create pressed again before the genesis was admitted reconnects at once and sends the same
/// genesis; the room ends with one genesis and a stored snapshot.
#[test]
fn a_retry_before_admission_reconnects_now_with_the_same_genesis() {
    let mut net = Net::new(25);
    let a = net.add_client(1);
    net.set_link(a, false);
    net.share(a, ROOM, drawing(3));
    net.run(200);
    assert_eq!(verdict(&net, a), None);
    assert!(
        net.relay.room(&ROOM).is_none(),
        "nothing reached the server"
    );
    net.set_link(a, true);
    let connects = net.clients[a].connect_times.len();
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().retry_share(now);
    net.pump(a);
    assert!(
        net.clients[a].connect_times.len() > connects,
        "connects at once"
    );
    assert!(
        net.run_until(3_000, |n| verdict(n, a) == Some(ShareSnapshot::Stored))
            .is_some()
    );
    // Retrying after the verdict changes nothing.
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().retry_share(now);
    net.pump(a);
    net.run(500);
    assert_eq!(snapshots_due(&net, a), 1);
    assert_eq!(genesis_count(&net), 1);
}

/// A3 for a push: an update the room's quota refuses is the room's.
#[test]
fn a_push_over_the_room_quota_is_the_rooms() {
    let mut net = Net::new(26);
    let a = net.add_client(1);
    net.share(a, ROOM, drawing(1));
    assert!(
        net.run_until(3_000, |n| verdict(n, a) == Some(ShareSnapshot::Stored))
            .is_some()
    );
    // Wait for the `Usage` that reports the stored snapshot.
    net.run(curvyo_sync_core::USAGE_INTERVAL_MS + 1_000);
    let used = net.relay.room(&ROOM).unwrap().stored_bytes().0;
    quotas(&mut net, used + 10, None);
    net.run(curvyo_sync_core::USAGE_INTERVAL_MS + 1_000);
    net.edit(a, |d| {
        for n in 0..30 {
            let _ = d.create_rect(RectBounds {
                origin: Point::new(f64::from(n) * 6.0, 20.0),
                width: Length::from_mm(5.0),
                height: Length::from_mm(5.0),
            });
        }
    });
    net.run(2_000);
    assert_eq!(
        net.clients[a].session().write_blocked(),
        Some(NackReason::Full)
    );
    assert_eq!(net.clients[a].session().full_cause(), Some(FullCause::Room));
}
