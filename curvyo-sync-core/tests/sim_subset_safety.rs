//! A browser's subset mode where the browser really evicts and the relay may be older (architect
//! review 2 of c2, must 2 and 3, should 1): an evicted document comes back from its stream and
//! the untagged part in an untagged and in a half-converted room; reading one stream again reads
//! the untagged part again with it; a subset browser that falls back to protocol 4 reads the
//! room from 0; an `Ack` never moves a stream's cursor past a record that waits for a key.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod subset_sim;
mod support;

use curvyo_sync_core::{RecordKind, StreamTag, encode_inner_record};
use subset_sim::{LIST, Ws, doc, rect, tag};

/// An untagged room: a protocol 4 desktop `A` made it, so it never converts (rule A keeps a
/// subset browser from converting); a browser `W` in subset mode.
fn untagged_room() -> (Ws, usize, usize) {
    let mut ws = Ws::new();
    let a = ws.add(1, true);
    ws.share(a, 3, 1);
    ws.edit(a, doc(2), 3);
    ws.run(200);
    assert!(ws.index().streams.is_empty(), "never converted");
    let w = ws.add(2, false);
    ws.admit(a, w, Some(&[]));
    (ws, a, w)
}

/// Must 2: in an untagged room a document's tag holds nothing, so an evicted document can come
/// back only from the untagged part; the eviction drops the untagged part's stored cursor, so
/// the next connection reads that part from 0 again.
#[test]
fn an_evicted_document_of_an_untagged_room_comes_back() {
    let (mut ws, a, w) = untagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(200);
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    ws.evict_and_restart(w, doc(2), 0);
    assert!(ws.devs[w].s().is_online());
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(200);
    assert!(ws.devs[w].s().fetch_progress(doc(2)).unwrap().done);
    assert_eq!(
        ws.devs[w].json(&[doc(2)]),
        ws.devs[a].json(&[doc(2)]),
        "the evicted document has its whole content again"
    );
}

/// Must 2, the rule E case: a room whose conversion was cut keeps document 3 in its untagged
/// part only; evicted and opened again it has everything the untagged part holds of it.
#[test]
fn an_evicted_document_of_a_half_converted_room_comes_back() {
    let mut ws = Ws::new();
    let old = ws.add(1, true);
    ws.share(old, 3, 1);
    let b = ws.add(3, false);
    ws.admit(old, b, None);
    ws.edit(old, doc(3), 2);
    ws.devs[b].cut_after = Some(2);
    ws.edit(b, doc(1), 500);
    ws.run(100);
    ws.devs[b].no_snapshots = true;
    ws.set_link(b, true);
    ws.run(15_000);
    assert_eq!(ws.index().streams.len(), 2, "half converted");
    let w = ws.add(2, false);
    ws.admit(b, w, Some(&[]));
    ws.devs[w].session().fetch_stream(doc(3), 0).unwrap();
    ws.pump();
    ws.run(200);
    assert_eq!(ws.devs[w].json(&[doc(3)]), ws.devs[b].json(&[doc(3)]));
    ws.evict_and_restart(w, doc(3), 0);
    ws.devs[w].session().fetch_stream(doc(3), 0).unwrap();
    ws.pump();
    ws.run(200);
    assert_eq!(
        ws.devs[w].json(&[doc(3)]),
        ws.devs[b].json(&[doc(3)]),
        "the untagged part brought the evicted document's records again"
    );
}

/// Must 2: reading one stream again (Get again, a record that does not apply) reads the
/// untagged part again from 0 with it, where the stream's older records may be.
#[test]
fn reading_a_stream_again_reads_the_untagged_part_again() {
    let (mut ws, _a, w) = untagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(200);
    let before = ws.devs[w].fetches.len();
    assert!(ws.devs[w].session().refetch_stream(doc(2), true));
    ws.pump();
    let mut asked: Vec<(StreamTag, u64)> = ws.devs[w].fetches[before..]
        .iter()
        .flatten()
        .copied()
        .collect();
    asked.sort_unstable();
    let mut expected = vec![([0; 16], 0), (tag(doc(2)), 0)];
    expected.sort_unstable();
    assert_eq!(asked, expected, "the stream and the untagged part, from 0");
    assert!(ws.devs[w].s().stored_zero_cursor().is_some());
    assert!(
        ws.devs[w].s().stored_stream_cursor(LIST).is_some(),
        "the list untouched"
    );
}

/// Must 3: a subset browser whose relay refuses protocol 5 before its `Challenge` syncs the
/// room in all mode; it reads it from 0, not from the marker's cursor, so a document evicted
/// earlier comes back before any whole snapshot of this browser could leave it out.
#[test]
fn a_subset_browser_falling_back_to_protocol_4_reads_the_room_from_0() {
    let (mut ws, a, w) = untagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(200);
    // The marker's cursor after an earlier Keep: past every record of the room.
    let marker = ws.index().records.last().map_or(0, |r| r.seq);
    assert!(marker > 0);
    ws.devs[w].refuse5 = true;
    ws.evict_and_restart(w, doc(2), marker);
    ws.run(15_000);
    assert!(ws.devs[w].s().is_online());
    assert!(!ws.devs[w].s().is_subset(), "fell back to all mode");
    assert_eq!(
        ws.devs[w].json(&[doc(2)]),
        ws.devs[a].json(&[doc(2)]),
        "the evicted document is here again"
    );
    assert_eq!(ws.devs[w].json(&[]), ws.devs[a].json(&[]));
    // Its later reconnects read on from its cursor, not from 0 again.
    ws.set_link(w, false);
    ws.run(6_000);
    ws.set_link(w, true);
    ws.run(15_000);
    assert!(ws.devs[w].s().is_online());
    assert!(ws.devs[w].s().cursor() >= marker);
}

/// Should 1: a stream's record that waits for a new epoch's wrap, followed by the `Ack` of an
/// own push of that stream, leaves the stream's stored cursor below the waiting record.
#[test]
fn an_ack_does_not_move_a_stream_cursor_past_a_record_waiting_for_a_key() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a, 3, 1);
    let b = ws.add(3, false);
    ws.admit(a, b, None);
    // `B` has not heard of `X` when it rotates: its `NewEpoch` wraps no key for `X`. `A` hears
    // nothing either, so nobody rewraps for `X` meanwhile.
    ws.devs[b].hold_all = true;
    let x = ws.add(2, false);
    ws.admit(a, x, Some(&[]));
    ws.devs[a].hold_all = true;
    ws.devs[x].session().fetch_stream(doc(1), 0).unwrap();
    ws.pump();
    ws.run(200);
    let before = ws.devs[x].s().stored_stream_cursor(doc(1)).unwrap();
    let head = ws.index().records.last().map_or(0, |r| r.seq);
    // In one step: `B` rotates and pushes to document 1 under the new epoch, `X` pushes to it
    // under the old one; the relay stores `B`'s record first.
    ws.devs[b].session().rotate().unwrap();
    let replica = ws.devs[b].streams.get(&doc(1)).unwrap();
    let version = replica.version();
    rect(replica, 9.0);
    let bytes = replica.export_updates(&version).unwrap();
    ws.devs[b]
        .session()
        .push_stream(
            RecordKind::Update,
            doc(1),
            encode_inner_record(doc(1), 0, &bytes),
        )
        .unwrap();
    let replica = ws.devs[x].streams.get(&doc(1)).unwrap();
    let version = replica.version();
    rect(replica, 7.0);
    let bytes = replica.export_updates(&version).unwrap();
    ws.devs[x]
        .session()
        .push_stream(
            RecordKind::Update,
            doc(1),
            encode_inner_record(doc(1), 0, &bytes),
        )
        .unwrap();
    ws.pump();
    let waiting = head + 1;
    assert_eq!(
        ws.index()
            .records
            .iter()
            .rev()
            .map(|r| r.seq)
            .take(2)
            .collect::<Vec<_>>(),
        vec![head + 2, waiting],
        "`B`'s record, then `X`'s push"
    );
    assert_eq!(ws.devs[x].s().waiting(), 0, "`X`'s push is acknowledged");
    let cursor = ws.devs[x].s().stored_stream_cursor(doc(1)).unwrap();
    assert!(
        cursor < waiting,
        "the stored cursor {cursor} passed the record {waiting} that waits for a key (it was {before})"
    );
    // Once a holder rewraps for `X`, the waiting record arrives and the cursor moves past it.
    ws.devs[a].hold_all = false;
    ws.release_pongs(a);
    ws.run(500);
    assert!(
        ws.devs[x].s().stored_stream_cursor(doc(1)).unwrap() >= waiting,
        "delivered once its key came"
    );
}

/// Should 2: a subset browser ignores a stale stored "room is tagged" flag: in an untagged room
/// its push goes untagged, so the room stays open to the protocol 4 desktop that made it.
#[test]
fn a_subset_browser_ignores_a_stale_tagged_flag() {
    let (mut ws, a, w) = untagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(200);
    ws.devs[w].session().assume_tagged();
    ws.edit(w, doc(2), 1);
    ws.run(200);
    assert_eq!(ws.devs[w].s().waiting(), 0, "stored");
    assert!(
        ws.index().records.iter().all(|r| r.tag == [0; 16]),
        "nothing tagged"
    );
    assert!(!ws.devs[w].s().is_tagged());
    ws.edit(a, doc(2), 1);
    ws.run(200);
    assert!(
        ws.devs[a].s().is_online(),
        "the old desktop is still let in"
    );
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
}
