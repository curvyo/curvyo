//! Acceptance tests of the yccg c1 sync points (`specs/yccg-cloud/specification.md` criteria 51 a
//! and b, 57, 58) through the simulator with real document replicas.
//!
//! Written from the specification before the production code was read. Runs against: the
//! in-memory simulator (`tests/support/sim.rs`) with its in-memory relay store, not a server and
//! not a browser. Criterion 55 (the marker search over the server's files, logs and wire) and
//! criterion 56 (the group summary records) are not in this file: see the report.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds};
use curvyo_sync_core::{Bytes, NackReason, Quotas, SessionEvent};
use support::ROOM;
use support::member;
use support::sim::{Net, shared};

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

/// Two devices of a maker's group on one workspace room, converged on one rectangle.
fn pair(seed: u64) -> (Net, usize, usize) {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (net, c) = shared(seed, ROOM, doc, &[2]);
    (net, c[0], c[1])
}

/// Criterion 51 a and b: with the connection cut, a save on `W` stays on `W` and no other device
/// shows it; when the connection returns, `W2` shows the saved content within 30 s.
#[test]
fn c1_51ab_offline_save_stays_local_then_reaches_the_other_device_within_30_s() {
    let (mut net, a, b) = pair(11);
    net.set_link(b, false);
    net.edit(b, |d| rect(d, 10.0));
    net.run(2_000);
    assert_eq!(
        net.clients[b].doc().object_ids().len(),
        2,
        "the save is not on the device that made it"
    );
    assert_eq!(
        net.clients[a].doc().object_ids().len(),
        1,
        "another device shows a save made with the connection cut"
    );

    net.set_link(b, true);
    let took = net.run_until(30_000, |n| n.converged(&[a, b]));
    assert!(
        took.is_some(),
        "the offline save did not reach the other device within 30 s"
    );
    assert_eq!(net.clients[a].doc().object_ids().len(), 2);
    assert_eq!(
        net.clients[a].doc().version().to_text(),
        net.clients[b].doc().version().to_text()
    );
}

/// Criterion 57: after a device is removed from the group, its replica gets nothing of the
/// changes made afterwards on the others; the others keep syncing.
#[test]
fn c1_57_a_removed_device_gets_no_change_after_the_removal() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(12, ROOM, doc, &[2, 3]);
    let (admin, removed, kept) = (c[0], c[1], c[2]);

    net.clients[admin]
        .session
        .as_mut()
        .unwrap()
        .remove(member(2))
        .unwrap();
    net.pump(admin);
    net.run(2_000);

    let before = net.clients[removed].doc().object_ids().len();
    net.edit(admin, |d| rect(d, 30.0));
    net.run(10_000);
    assert_eq!(
        net.clients[kept].doc().object_ids().len(),
        2,
        "the device that stayed stopped syncing"
    );
    assert_eq!(
        net.clients[removed].doc().object_ids().len(),
        before,
        "the removed device got a change made after its removal"
    );
}

/// Criterion 58: at the quota, the save that does not fit is refused as full and stays with its
/// writer; every document stored before is still there and still opens on the other device; the
/// stored bytes stay within the quota.
#[test]
fn c1_58_a_save_at_the_quota_stays_with_its_writer_and_nothing_stored_is_dropped() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(13, ROOM, doc, &[2, 3]);
    let (writer, other) = (c[0], c[1]);

    let before = net.relay.room(&ROOM).unwrap().stored_bytes().0;
    let first = net.edit(writer, |d| rect(d, 10.0));
    net.run(500);
    let small = net.relay.room(&ROOM).unwrap().stored_bytes().0 - before;
    assert!(small > 0);
    let quota = net.relay.room(&ROOM).unwrap().stored_bytes().0 + 4 * small;
    net.relay.set_quotas(Quotas {
        room: Bytes(quota),
        total: None,
    });

    net.edit(writer, |d| {
        for n in 0..60 {
            rect(d, 20.0 + f64::from(n) * 6.0);
        }
    });
    net.run(5_000);

    let refused = net.clients[writer].count(|e| {
        matches!(
            e,
            SessionEvent::NotStored {
                reason: NackReason::Full,
                ..
            }
        )
    });
    assert!(
        refused >= 1,
        "the save that does not fit was not refused as full"
    );
    assert!(
        net.clients[writer].doc().object_ids().len() > 61,
        "the writer lost its own unsynced save"
    );
    assert!(
        net.clients[other].doc().object(first).is_some(),
        "a document stored before is gone on the other device"
    );
    let used = net.relay.room(&ROOM).unwrap().stored_bytes().0;
    assert!(used <= quota, "stored {used} bytes over the quota {quota}");
}
