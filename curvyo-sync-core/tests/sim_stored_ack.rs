//! A push stored with its `Ack` lost is answered by its own record in the next catch-up, never
//! stored twice (ADR 0031 note 2026-12-17; `specs/yccg-cloud/adrs.md` note 2026-12-17 "c1: stored
//! means acknowledged", decision 3).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds};
use curvyo_sync_core::{ClientFrame, NackReason, Quotas, SessionEvent};
use support::ROOM;
use support::sim::{Net, shared};

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

fn pair(seed: u64) -> (Net, usize, usize) {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (net, c) = shared(seed, ROOM, doc, &[2]);
    (net, c[0], c[1])
}

fn records(net: &Net) -> usize {
    net.relay.room(&ROOM).unwrap().record_count()
}

fn acked(net: &Net, i: usize) -> usize {
    net.clients[i].count(|e| matches!(e, SessionEvent::Acked { .. }))
}

fn pushes_sent(net: &Net, i: usize) -> usize {
    net.clients[i]
        .sent
        .iter()
        .filter(|bytes| matches!(ClientFrame::decode(bytes), Ok(ClientFrame::Push { .. })))
        .count()
}

/// Steps until the relay stored one more record, then cuts client `i` before its `Ack` arrives
/// (an answer is never delivered in the step that sends it).
fn cut_after_stored(net: &mut Net, i: usize) {
    let before = records(net);
    assert!(
        net.run_until(2_000, |n| records(n) > before).is_some(),
        "the relay stored the push"
    );
    net.set_link(i, false);
}

fn back_online(net: &mut Net, i: usize) {
    net.set_link(i, true);
    assert!(
        net.run_until(30_000, |n| {
            n.clients[i].session().is_online() && n.clients[i].session().waiting() == 0
        })
        .is_some(),
        "online again with nothing waiting"
    );
    net.run(1_000);
}

#[test]
fn a_push_stored_and_cut_before_its_ack_is_stored_once_and_acked_once() {
    let (mut net, a, b) = pair(11);
    let (before, acks) = (records(&net), acked(&net, b));
    net.edit(b, |d| rect(d, 10.0));
    cut_after_stored(&mut net, b);
    assert_eq!(acked(&net, b), acks, "the Ack was lost");
    back_online(&mut net, b);
    assert_eq!(records(&net), before + 1, "exactly one record in the room");
    assert_eq!(acked(&net, b), acks + 1, "one Acked, from its own record");
    assert_eq!(pushes_sent(&net, b), 1, "not sent again");
    assert!(net.converged(&[a, b]));
}

#[test]
fn a_push_cut_before_the_relay_got_it_is_sent_once_more_and_stored_once() {
    let (mut net, a, b) = pair(12);
    let (before, acks) = (records(&net), acked(&net, b));
    net.edit(b, |d| rect(d, 10.0));
    net.set_link(b, false);
    back_online(&mut net, b);
    assert_eq!(records(&net), before + 1, "stored once");
    assert_eq!(acked(&net, b), acks + 1);
    assert_eq!(pushes_sent(&net, b), 2, "the lost send and one more");
    assert!(net.converged(&[a, b]));
}

#[test]
fn an_epoch_change_between_two_sends_of_one_push_still_matches_the_stored_envelope() {
    let (mut net, a, b) = pair(13);
    let acks = acked(&net, b);
    net.edit(b, |d| rect(d, 10.0));
    // The first send is lost on the way; the admin rotates meanwhile.
    net.set_link(b, false);
    net.clients[a].session.as_mut().unwrap().rotate().unwrap();
    net.pump(a);
    net.run(2_000);
    // The second send, sealed under the new epoch, is stored and its `Ack` lost.
    net.set_link(b, true);
    let before = records(&net);
    assert!(
        net.run_until(30_000, |n| records(n) > before).is_some(),
        "the second send is stored"
    );
    net.set_link(b, false);
    let stored = records(&net);
    back_online(&mut net, b);
    assert_eq!(records(&net), stored, "not stored a second time");
    assert_eq!(acked(&net, b), acks + 1);
    assert_eq!(pushes_sent(&net, b), 2);
    assert!(net.converged(&[a, b]));
}

#[test]
fn the_cursor_never_passes_an_unanswered_push() {
    let (mut net, a, b) = pair(14);
    let at_send = net.clients[b].session().cursor();
    net.edit(b, |d| rect(d, 10.0));
    cut_after_stored(&mut net, b);
    let seq = net.relay.room(&ROOM).unwrap().head_seq();
    assert!(net.clients[b].session().cursor() < seq);
    assert_eq!(net.clients[b].session().cursor(), at_send);
    // Others write meanwhile; the reconnect asks from before the unanswered push.
    for n in 0..3 {
        net.edit(a, |d| rect(d, 100.0 + f64::from(n) * 6.0));
    }
    net.run(1_000);
    let hellos_before = net.clients[b].sent.len();
    back_online(&mut net, b);
    let since = net.clients[b].sent[hellos_before..]
        .iter()
        .find_map(|bytes| match ClientFrame::decode(bytes) {
            Ok(ClientFrame::Hello { since_seq, .. }) => Some(since_seq),
            _ => None,
        })
        .expect("a reconnect");
    assert!(since < seq, "the reconnect receives the push's own record");
    assert_eq!(
        net.clients[b].session().cursor(),
        net.relay.room(&ROOM).unwrap().head_seq()
    );
    assert!(net.converged(&[a, b]));
}

#[test]
fn a_push_held_as_full_is_not_answered_by_a_foreign_record() {
    let (mut net, a, b) = pair(15);
    let used = net.relay.room(&ROOM).unwrap().stored_bytes().0;
    net.relay.set_quotas(Quotas {
        room: curvyo_sync_core::Bytes(used + 600),
        total: None,
    });
    net.edit(b, |d| {
        for n in 0..60 {
            rect(d, 20.0 + f64::from(n) * 6.0);
        }
    });
    net.run(3_000);
    assert_eq!(
        net.clients[b].session().write_blocked(),
        Some(NackReason::Full)
    );
    let acks = acked(&net, b);
    // A small foreign record lands while B is away; B's catch-up receives it.
    net.set_link(b, false);
    net.edit(a, |d| rect(d, 500.0));
    net.run(1_000);
    net.set_link(b, true);
    assert!(
        net.run_until(30_000, |n| n.clients[b].session().is_online())
            .is_some()
    );
    net.run(5_000);
    assert_eq!(net.clients[b].session().waiting(), 1, "still waiting");
    assert_eq!(acked(&net, b), acks, "no answer from a foreign record");
    assert_eq!(
        net.clients[b].session().cursor(),
        net.relay.room(&ROOM).unwrap().head_seq(),
        "a refused push holds no cursor back"
    );
}
