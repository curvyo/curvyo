//! A room at its quota through the simulator with real document replicas (plan task Q1,
//! criterion 11): the writer is refused, the others keep syncing what fits, nothing stored is
//! lost, a compaction in a full room is admitted and a raised quota resumes without re-pairing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds, pack};
use curvyo_sync_core::{
    Bytes, ClientFrame, FULL_RETRY_MS, NackReason, Quotas, RecordKind, SessionEvent,
    USAGE_INTERVAL_MS,
};
use support::ROOM;
use support::sim::{Net, shared};

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

fn used(net: &Net) -> u64 {
    net.relay.room(&ROOM).unwrap().stored_bytes().0
}

fn quota(net: &mut Net, room: u64) {
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: None,
    });
}

fn not_stored_full(net: &Net, client: usize) -> usize {
    net.clients[client].count(|e| {
        matches!(
            e,
            SessionEvent::NotStored {
                reason: NackReason::Full,
                ..
            }
        )
    })
}

/// Three devices converged; one small edit measured; a quota that leaves room for four of them.
fn near_full(seed: u64) -> (Net, [usize; 3], u64) {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(seed, ROOM, doc, &[2, 3]);
    let before = used(&net);
    net.edit(c[0], |d| rect(d, 10.0));
    net.run(500);
    let small = used(&net) - before;
    assert!(small > 0);
    let room = used(&net) + 4 * small;
    quota(&mut net, room);
    (net, [c[0], c[1], c[2]], small)
}

fn big_edit(net: &mut Net, i: usize) {
    net.edit(i, |d| {
        for n in 0..60 {
            rect(d, 20.0 + f64::from(n) * 6.0);
        }
    });
}

/// The writer whose edit does not fit is refused `full` and keeps its edit; the others keep
/// syncing what fits; nothing stored is lost, also across a relay restart.
#[test]
fn at_the_quota_the_writer_is_refused_and_the_others_keep_syncing_what_fits() {
    let (mut net, [a, b, c], _) = near_full(1);
    let stored = net.store.indexes();
    big_edit(&mut net, b);
    net.run(3_000);
    assert!(
        not_stored_full(&net, b) > 0,
        "the writer is told: room is full"
    );
    assert_eq!(net.store.indexes(), stored, "nothing was stored");
    assert!(!net.converged(&[a, b]), "the others did not get it");
    // Another device's small edit still fits.
    net.edit(c, |d| rect(d, 500.0));
    assert!(net.run_until(3_000, |n| n.converged(&[a, c])).is_some());
    assert_eq!(net.clients[a].doc().object_ids().len(), 3);
    assert_eq!(net.clients[b].doc().object_ids().len(), 63);
    // Nothing stored is lost: the relay restarts on its store and everybody still has it.
    let before = used(&net);
    net.restart_relay();
    quota(&mut net, before + 1);
    assert_eq!(used(&net), before);
    net.run(5_000);
    assert!(net.converged(&[a, c]));
    assert_eq!(net.clients[c].doc().object_ids().len(), 3);
}

fn pushes_sent(net: &Net, client: usize) -> usize {
    net.clients[client]
        .sent
        .iter()
        .filter(|bytes| matches!(ClientFrame::decode(bytes), Ok(ClientFrame::Push { .. })))
        .count()
}

/// Criterion 11, last sentence: the admin raises the quota and writing resumes on the same
/// connections, without re-pairing: the refused edit lands and every device converges. The
/// writer learns of the new quota by the next `Usage`, which the relay sends once a minute at
/// most, and sends the held push then.
#[test]
fn a_raised_quota_resumes_without_reconnecting() {
    let (mut net, all, _) = near_full(2);
    let [a, b, c] = all;
    big_edit(&mut net, b);
    net.run(3_000);
    assert!(not_stored_full(&net, b) > 0);
    let connects: Vec<usize> = all
        .iter()
        .map(|&i| net.clients[i].connect_times.len())
        .collect();
    quota(&mut net, 2_000_000_000);
    assert!(
        net.run_until(USAGE_INTERVAL_MS + FULL_RETRY_MS, |n| n
            .converged(&[a, b, c]))
            .is_some(),
        "the refused edit lands once the quota allows it"
    );
    assert!(
        net.clients[b]
            .count(|e| matches!(e, SessionEvent::Usage { quota, .. } if *quota == 2_000_000_000))
            > 0,
        "the writer was told the new quota"
    );
    assert_eq!(net.clients[a].doc().object_ids().len(), 62);
    let after: Vec<usize> = all
        .iter()
        .map(|&i| net.clients[i].connect_times.len())
        .collect();
    assert_eq!(connects, after, "no device reconnected or re-paired");
    assert_eq!(net.clients[b].session().write_blocked(), None);
}

/// A push nacked `full` is held, not sent every second: nothing goes out for a minute while
/// the room stays full, then the writer tries once more.
#[test]
fn a_full_push_is_held_for_a_minute() {
    let (mut net, [_, b, _], _) = near_full(5);
    big_edit(&mut net, b);
    net.run(3_000);
    assert_eq!(
        net.clients[b].session().write_blocked(),
        Some(NackReason::Full)
    );
    assert_eq!(net.clients[b].session().waiting(), 1);
    let sent = pushes_sent(&net, b);
    net.run(FULL_RETRY_MS - 10_000);
    assert_eq!(pushes_sent(&net, b), sent, "held while the room is full");
    net.run(15_000);
    assert!(pushes_sent(&net, b) > sent, "one more try after the minute");
    assert_eq!(net.clients[b].session().waiting(), 1, "the edit is kept");
}

/// The writer is told the room's use right after it connects (criterion 11).
#[test]
fn the_client_reports_the_usage_after_welcome() {
    let (net, [a, ..], _) = near_full(6);
    let (used_now, quota_now) = net.clients[a].session().usage().expect("a usage");
    assert!(quota_now > 0 && used_now > 0);
    assert!(
        net.clients[a].count(|e| matches!(e, SessionEvent::Usage { .. })) > 0,
        "an event for the app"
    );
}

/// A full room compacts: a snapshot that leaves the room smaller is admitted at the quota.
#[test]
fn a_compaction_in_a_full_room_is_admitted() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(3, ROOM, doc, &[2]);
    for n in 1..40 {
        net.edit(c[0], |d| rect(d, f64::from(n) * 6.0));
        net.run(60);
    }
    net.run(1_000);
    let full = used(&net);
    quota(&mut net, full);
    let head = net.relay.room(&ROOM).unwrap().head_seq();
    let bytes = pack(net.clients[c[0]].doc(), "sim").unwrap();
    net.clients[c[0]]
        .session
        .as_mut()
        .unwrap()
        .upload_snapshot(&bytes, head)
        .unwrap();
    net.pump(c[0]);
    net.run(1_000);
    assert_eq!(not_stored_full(&net, c[0]), 0);
    assert_eq!(net.relay.room(&ROOM).unwrap().snapshot_seq(), head);
    assert!(
        used(&net) < full,
        "the room is smaller after the compaction"
    );
}

/// A snapshot that would make a full room larger is dropped with `Nack{client_id: 0, full}`;
/// the room keeps its records.
#[test]
fn a_snapshot_that_grows_a_full_room_is_dropped() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(4, ROOM, doc, &[]);
    net.edit(c[0], |d| rect(d, 10.0));
    net.run(500);
    let full = used(&net);
    quota(&mut net, full);
    // Covering nothing prunes nothing, so the snapshot only adds its bytes.
    let bytes = pack(net.clients[c[0]].doc(), "sim").unwrap();
    net.clients[c[0]]
        .session
        .as_mut()
        .unwrap()
        .upload_snapshot(&bytes, 0)
        .unwrap();
    net.pump(c[0]);
    net.run(1_000);
    assert!(net.clients[c[0]].saw(&SessionEvent::NotStored {
        client_id: 0,
        reason: NackReason::Full
    }));
    assert_eq!(net.relay.room(&ROOM).unwrap().snapshot_seq(), 0);
    assert_eq!(used(&net), full);
}

/// a4 UX review, D1: the first snapshot of a new share that the room refuses as full is
/// uploaded again once the quota is raised, so a device that joins afterwards gets the document
/// (it used to wait at "Downloading" for ever).
#[test]
fn a_first_snapshot_refused_as_full_is_uploaded_again_when_the_quota_is_raised() {
    let doc = Document::new(100);
    for n in 0..40 {
        rect(&doc, f64::from(n) * 6.0);
    }
    let mut net = Net::new(9);
    quota(&mut net, 700);
    let a = net.add_client(1);
    net.share(a, ROOM, doc);
    net.run(3_000);
    assert!(not_stored_full(&net, a) > 0, "the snapshot was refused");
    quota(&mut net, 2_000_000_000);
    net.run(USAGE_INTERVAL_MS + 5_000);
    let secret = net.invite(a, 24 * 3600);
    let b = net.add_client(2);
    net.join(b, secret);
    assert!(net.run_until(5_000, |n| n.converged(&[a, b])).is_some());
    assert_eq!(net.clients[b].doc().object_ids().len(), 40);
}

/// a4 UX review 2, point 9: the real relay answers a big push with `Nack` full and stores the
/// small update that went out beside it (`Ack`); that `Ack` must not lift the full state while
/// the refused push is still held, so the writer shows "full" at the first refusal.
#[test]
fn an_ack_of_a_small_edit_does_not_lift_the_full_state_of_a_held_push() {
    let (mut net, [_, b, _], _) = near_full(11);
    big_edit(&mut net, b);
    net.edit(b, |d| rect(d, 900.0));
    net.run(3_000);
    assert!(not_stored_full(&net, b) > 0, "the big push was refused");
    assert!(
        net.clients[b].count(|e| matches!(e, SessionEvent::Acked { .. })) > 0,
        "the small edit was stored"
    );
    assert_eq!(
        net.clients[b].session().write_blocked(),
        Some(NackReason::Full),
        "the held push keeps the room full"
    );
}

/// a4 UX review 3, point 1: the `Ack` of a small edit stored beside a refused share snapshot
/// must not lift the full state that refusal set.
#[test]
fn an_ack_of_a_small_edit_does_not_lift_the_full_state_of_a_refused_snapshot() {
    let doc = Document::new(100);
    for n in 0..40 {
        rect(&doc, f64::from(n) * 6.0);
    }
    let mut net = Net::new(13);
    quota(&mut net, 1_500);
    let a = net.add_client(1);
    net.share(a, ROOM, doc);
    // The edit goes out right behind the snapshot, so the relay's refusal reaches the client
    // before the edit's `Ack`, as in the real flow.
    assert!(
        net.run_until(3_000, |n| {
            n.clients[a].count(|e| matches!(e, SessionEvent::SnapshotDue { .. })) > 0
        })
        .is_some()
    );
    net.edit(a, |d| rect(d, 900.0));
    net.run(3_000);
    assert!(not_stored_full(&net, a) > 0, "the snapshot was refused");
    let acked = 0;
    assert!(
        net.clients[a].count(|e| matches!(e, SessionEvent::Acked { .. })) > acked,
        "the small edit was stored"
    );
    assert_eq!(
        net.clients[a].session().write_blocked(),
        Some(NackReason::Full),
        "the refused snapshot keeps the room full"
    );
}

/// a4 UX review 2, point 8: a joiner connected to an empty room (the first snapshot was
/// refused as full) converges when the snapshot is stored after a quota raise, without anything
/// outside the client touching it.
#[test]
fn a_waiting_joiner_gets_the_snapshot_stored_after_it_connected() {
    let doc = Document::new(100);
    for n in 0..40 {
        rect(&doc, f64::from(n) * 6.0);
    }
    let mut net = Net::new(12);
    quota(&mut net, 700);
    let a = net.add_client(1);
    net.share(a, ROOM, doc);
    net.run(3_000);
    assert!(not_stored_full(&net, a) > 0, "the snapshot was refused");
    // An update stored before the join is a record, but not the snapshot the joiner waits for.
    net.edit(a, |d| rect(d, 900.0));
    net.run(1_000);
    let secret = net.invite(a, 24 * 3600);
    let b = net.add_client(2);
    net.join(b, secret);
    net.run(5_000);
    assert!(net.clients[b].doc.is_none(), "nothing to show yet");
    quota(&mut net, 2_000_000_000);
    assert!(
        net.run_until(2 * USAGE_INTERVAL_MS + 10_000, |n| n.converged(&[a, b]))
            .is_some(),
        "the joiner got the document"
    );
    assert_eq!(net.clients[b].doc().object_ids().len(), 41);
}

/// c1 UX pass 1, finding 15: a picture the room refuses as full holds back the update that shows
/// it, so no member gets a document whose picture never arrives; both land once the quota allows.
#[test]
fn an_update_never_goes_out_before_the_refused_asset_it_shows() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(5, ROOM, doc, &[]);
    let a = c[0];
    let room = used(&net) + 600;
    quota(&mut net, room);
    let before = used(&net);
    let session = net.clients[a].session.as_mut().unwrap();
    session.push(RecordKind::Asset, vec![7; 2_000]).unwrap();
    session.push(RecordKind::Update, vec![9; 40]).unwrap();
    net.pump(a);
    net.run(3_000);
    assert!(not_stored_full(&net, a) > 0, "the picture was refused");
    assert_eq!(
        used(&net),
        before,
        "the update that shows it was held back too"
    );
    quota(&mut net, 2_000_000_000);
    net.run(USAGE_INTERVAL_MS + FULL_RETRY_MS + 5_000);
    assert!(
        used(&net) > before + 2_000,
        "both are stored after the raise"
    );
}
