//! A browser's subset mode against a tagged room (plan C2.2 stage 3, ADR 17n3 notes 2026-12-22,
//! criteria 47, 51 b, 52, 56; the safety rules A to E of the architect's review 1 of c2): a
//! subset session fetches the untagged part, the list and the streams it holds, a pressed
//! document on demand, never a conversion or a whole snapshot, per-stream snapshots only of
//! streams it holds whole and covering their own cursors, no room cursor, stored cursors only
//! after a stream's catch-up, untagged records of every document kept; criterion 47's bytes.
//!
//! A desktop `A` (all mode) holds every stream as `Document` replicas; a browser `W` (subset
//! mode) holds the streams it fetched and keeps the untagged part's documents as they come.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod subset_sim;
mod support;

use curvyo_sync_core::{
    Bytes, ClientFrame, Relay, RelayFrame, RelayOutput, SessionError, SessionEvent, SessionStart,
    StreamTag,
};
use subset_sim::{LIST, Ws, doc, fetched_tags, tag, tagged_room, tagged_room_on};

#[test]
fn a_subset_session_fetches_the_untagged_part_and_the_list_then_a_document_on_demand() {
    let (mut ws, a, w) = tagged_room();
    let first = ws.devs[w].fetches[0].clone();
    assert_eq!(
        first.iter().map(|(t, _)| *t).collect::<Vec<_>>(),
        {
            let mut tags = vec![[0; 16], tag(LIST)];
            tags.sort_unstable();
            tags
        },
        "the untagged part and the list only"
    );
    assert!(ws.devs[w].s().is_online());
    assert!(
        ws.devs[w].s().list_tagged(),
        "the list came tagged: converted"
    );
    assert_eq!(ws.devs[w].json(&[LIST]), ws.devs[a].json(&[LIST]));
    assert!(!ws.devs[w].streams.contains_key(&doc(1)), "no document yet");
    // A press on document 2 fetches its stream on the open connection.
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    assert!(!ws.devs[w].streams.contains_key(&doc(1)));
    assert!(!ws.devs[w].streams.contains_key(&doc(3)));
    assert!(ws.devs[w].s().fetch_progress(doc(2)).unwrap().done);
    // Live records follow for the fetched streams only.
    ws.edit(a, doc(2), 2);
    ws.edit(a, doc(1), 2);
    ws.run(100);
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    assert!(!ws.devs[w].streams.contains_key(&doc(1)));
    assert!(!fetched_tags(&ws.devs[w]).contains(&tag(doc(1))));
    // The browser's own edit reaches the desktop, acknowledged per stream.
    ws.edit(w, doc(2), 1);
    ws.run(100);
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    let last = ws.index().records.last().unwrap().seq;
    assert_eq!(ws.devs[w].s().stored_stream_cursor(doc(2)), Some(last));
}

#[test]
fn nothing_is_fetched_or_queued_while_offline_and_a_reconnect_fetches_the_held_streams() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[w].session().fetch_stream(doc(1), 0).unwrap();
    ws.pump();
    ws.set_link(w, false);
    assert_eq!(
        ws.devs[w].session().fetch_stream(doc(3), 0),
        Err(SessionError::Offline),
        "a press offline sends and queues nothing"
    );
    ws.edit(a, doc(1), 3);
    ws.set_link(w, true);
    ws.run(15_000);
    assert!(ws.devs[w].s().is_online());
    let last = ws.devs[w].fetches.last().unwrap();
    let tags: Vec<StreamTag> = last.iter().map(|(t, _)| *t).collect();
    assert!(tags.contains(&tag(doc(1))) && !tags.contains(&tag(doc(3))));
    assert_eq!(ws.devs[w].json(&[doc(1)]), ws.devs[a].json(&[doc(1)]));
}

#[test]
fn a_cancel_reconnects_without_the_stream_and_keeps_the_outbox() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[w].session().fetch_stream(doc(1), 0).unwrap();
    ws.pump();
    ws.devs[w].session().cancel_stream(doc(1));
    ws.run(15_000);
    assert!(ws.devs[w].s().is_online());
    assert!(ws.devs[w].s().fetch_progress(doc(1)).is_none());
    let last = ws.devs[w].fetches.last().unwrap();
    assert!(!last.iter().any(|(t, _)| *t == tag(doc(1))));
    // A record of the cancelled stream no longer arrives.
    let before = ws.devs[w].events.len();
    ws.edit(a, doc(1), 1);
    ws.run(100);
    assert!(
        ws.devs[w].events[before..]
            .iter()
            .all(|e| !matches!(e, SessionEvent::StreamRemote { .. }))
    );
}

/// A: a subset session never converts and never builds a whole snapshot, however long the
/// untagged part grows: its empty untagged snapshot would prune every untagged record.
#[test]
fn rule_a_a_subset_session_never_converts_or_snapshots_whole() {
    let mut ws = Ws::new();
    let old = ws.add(1, true);
    ws.share(old, 3, 1);
    assert!(ws.index().streams.is_empty(), "made untagged");
    let w = ws.add(2, false);
    ws.admit(old, w, Some(&[]));
    assert!(ws.devs[w].s().is_subset());
    assert!(!ws.devs[w].s().list_tagged(), "an unconverted room");
    // The untagged part brought the whole workspace (as in c1).
    assert_eq!(ws.devs[w].json(&[]), ws.devs[old].json(&[]));
    ws.edit(w, doc(1), 520);
    ws.run(500);
    let w_events = &ws.devs[w].events;
    assert!(
        !w_events
            .iter()
            .any(|e| matches!(e, SessionEvent::SnapshotDue { .. })),
        "no whole snapshot or conversion is asked of a subset session"
    );
    assert!(ws.index().streams.is_empty(), "nothing converted");
    assert!(ws.index().records.len() >= 520, "no untagged record pruned");
    let entries = ws.devs[w].entries(None);
    assert_eq!(
        ws.devs[w]
            .session()
            .upload_stream_snapshots(&entries, 1, true),
        Err(SessionError::NotWhole)
    );
    assert_eq!(
        ws.devs[w].session().upload_snapshot_parts(&[vec![1]], 1),
        Err(SessionError::NotWhole)
    );
}

/// B: a per-stream snapshot of a subset session covers that stream's own cursor and is asked
/// only after the stream's catch-up ended.
#[test]
fn rule_b_a_stream_snapshot_covers_its_own_cursor_after_its_catch_up() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[a].no_snapshots = true;
    ws.edit(a, doc(1), 250);
    ws.edit(a, doc(2), 5);
    ws.run(100);
    let doc1_last = ws
        .index()
        .records
        .iter()
        .filter(|r| r.tag == tag(doc(1)))
        .map(|r| r.seq)
        .max()
        .unwrap();
    let head = ws.index().records.last().unwrap().seq;
    assert!(head > doc1_last);
    ws.devs[w].session().fetch_stream(doc(1), 0).unwrap();
    ws.pump();
    let events = &ws.devs[w].events;
    let fetched = events
        .iter()
        .position(|e| {
            *e == SessionEvent::StreamFetched {
                stream: Some(doc(1)),
            }
        })
        .expect("its catch-up ended");
    let due = events
        .iter()
        .position(
            |e| matches!(e, SessionEvent::StreamSnapshotDue { stream, .. } if *stream == doc(1)),
        )
        .expect("its snapshot is due");
    assert!(due > fetched, "asked only after the catch-up");
    assert_eq!(
        events[due],
        SessionEvent::StreamSnapshotDue {
            stream: doc(1),
            covers_seq: doc1_last
        }
    );
    // The relay pruned that stream's records only, up to its own cursor.
    let index = ws.index();
    assert!(!index.records.iter().any(|r| r.tag == tag(doc(1))));
    assert!(index.records.iter().any(|r| r.tag == tag(doc(2))));
    // A desktop joining later reads the same document.
    let c = ws.add(3, false);
    ws.admit(a, c, None);
    assert_eq!(ws.devs[c].json(&[doc(1)]), ws.devs[a].json(&[doc(1)]));
}

/// C: the room cursor a protocol 5 catch-up sets at its `Pong` is never taken in subset mode,
/// so a subset session never claims the whole room as its `server_seq`.
#[test]
fn rule_c_a_subset_session_never_moves_the_room_cursor() {
    let (mut ws, a, w) = tagged_room();
    ws.edit(a, doc(1), 5);
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.edit(w, doc(2), 2);
    ws.run(200);
    let head = ws.index().records.last().unwrap().seq;
    assert!(head > 0);
    assert_eq!(ws.devs[w].s().cursor(), 0, "the cursor it was made with");
    // The switch to all mode (Keep) reads the whole room from that cursor.
    ws.devs[w].session().use_all(0);
    ws.run(15_000);
    assert!(!ws.devs[w].s().is_subset());
    assert_eq!(ws.devs[w].json(&[]), ws.devs[a].json(&[]));
    assert_eq!(ws.devs[w].s().cursor(), head);
}

/// D: a stream's cursor is handed to the host only after that stream's catch-up `Pong`, and
/// never after a relay fault on it.
#[test]
fn rule_d_a_stream_cursor_is_handed_out_only_after_its_catch_up() {
    let (mut ws, a, w) = tagged_room();
    ws.edit(a, doc(1), 3);
    ws.devs[w].hold_pongs = true;
    ws.devs[w].session().fetch_stream(doc(1), 0).unwrap();
    ws.pump();
    let progress = ws.devs[w].s().fetch_progress(doc(1)).unwrap();
    assert!(progress.received.0 > 0 && !progress.done, "{progress:?}");
    assert_eq!(ws.devs[w].s().stored_stream_cursor(doc(1)), None);
    // The number shown never passes the total and holds there until the `Pong`.
    assert_eq!(progress.shown(Bytes(1)), Bytes(1));
    ws.release_pongs(w);
    let head = ws.index().records.last().unwrap().seq;
    assert_eq!(ws.devs[w].s().stored_stream_cursor(doc(1)), Some(head));
    assert!(ws.devs[w].s().fetch_progress(doc(1)).unwrap().done);
    assert!(ws.devs[w].events.contains(&SessionEvent::StreamFetched {
        stream: Some(doc(1))
    }));
    // A relay fault on the stream: its cursor is not handed out again in this session.
    ws.devs[w].session().note_stream_fault(tag(doc(1)));
    assert_eq!(ws.devs[w].s().stored_stream_cursor(doc(1)), None);
    assert!(
        !fetched_tags(&ws.devs[w]).contains(&tag(doc(2))),
        "document 2 never asked for, yet kept from the untagged part"
    );
    assert!(ws.devs[w].s().stored_zero_cursor().is_some());
}

/// E: a room whose conversion was cut midway keeps documents in its untagged part only; a
/// subset device keeps what the untagged part brings of documents it does not hold, so opening
/// one later loses nothing.
#[test]
fn rule_e_untagged_records_of_documents_not_held_are_kept() {
    let mut ws = Ws::new();
    let old = ws.add(1, true);
    ws.share(old, 3, 1);
    let b = ws.add(3, false);
    ws.admit(old, b, None);
    ws.edit(old, doc(3), 2);
    // B's conversion is cut after two documents: document 3 and the list stay untagged.
    ws.devs[b].cut_after = Some(2);
    ws.edit(b, doc(1), 500);
    ws.run(100);
    assert_eq!(ws.index().streams.len(), 2);
    // Nobody converts again here: the room stays half converted.
    ws.devs[b].no_snapshots = true;
    ws.set_link(b, true);
    ws.run(15_000);
    let w = ws.add(2, false);
    ws.admit(b, w, Some(&[]));
    // The conversion went in stream order and was cut before the list's snapshot: no tagged
    // list, so the opening shows no numbers (answer 20.13 A1).
    assert!(!ws.devs[w].s().list_tagged());
    assert_eq!(ws.index().streams.len(), 2, "still half converted");
    // Opening document 3 fetches its tag, which holds nothing: its content is the untagged
    // part's, which the device kept, as it kept document 2's.
    ws.devs[w].session().fetch_stream(doc(3), 0).unwrap();
    ws.pump();
    assert_eq!(ws.devs[w].json(&[doc(3)]), ws.devs[b].json(&[doc(3)]));
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[b].json(&[doc(2)]));
    assert!(
        !fetched_tags(&ws.devs[w]).contains(&tag(doc(2))),
        "document 2 never asked for, yet kept from the untagged part"
    );
    assert!(ws.devs[w].s().stored_zero_cursor().is_some());
}

/// Should 4: a connection's fetched set is capped at the room's streams plus 256 and the
/// untagged part: a flood of arbitrary tags is refused `protocol`.
#[test]
fn the_fetched_set_of_a_connection_is_capped() {
    let (mut ws, _a, w) = tagged_room();
    let conn = ws.devs[w].conn.unwrap();
    let mut refused = None;
    for k in 0..8_u16 {
        let streams = (0..256_u16)
            .map(|i| {
                let mut t = [0x77; 16];
                t[..2].copy_from_slice(&k.to_le_bytes());
                t[2..4].copy_from_slice(&i.to_le_bytes());
                (t, 0)
            })
            .collect();
        let frame = ClientFrame::Fetch { streams }.encode();
        let out = ws.relay.receive(conn, &frame, ws.now, [9; 32]);
        if ws.store.settle(out).iter().any(|o| {
            matches!(
                o,
                RelayOutput::Send {
                    frame: RelayFrame::Refused { .. },
                    ..
                }
            )
        }) {
            refused = Some(k);
            break;
        }
    }
    // 4 stored streams + 256 + 1, the list and the untagged part already fetched: the second
    // frame of 256 passes it.
    assert_eq!(refused, Some(1));
}

/// Should 4: `Fetch` and `BlobGet` count against the record rate; past it the relay closes the
/// connection (the client reconnects with its backoff and fetches again).
#[test]
fn fetches_count_against_the_record_rate() {
    let limits = curvyo_sync_core::Limits::new(curvyo_sync_core::LimitConfig::default());
    let (mut ws, _a, w) = tagged_room_on(Relay::new().with_limits(limits));
    let conn = ws.devs[w].conn.unwrap();
    let mut closed = false;
    for k in 0..2_000_u32 {
        let frame = if k % 2 == 0 {
            ClientFrame::Fetch {
                streams: vec![(tag(doc(1)), u64::from(k))],
            }
        } else {
            ClientFrame::BlobGet {
                tags: vec![tag(doc(1))],
            }
        }
        .encode();
        let out = ws.relay.receive(conn, &frame, ws.now, [9; 32]);
        if ws
            .store
            .settle(out)
            .iter()
            .any(|o| matches!(o, RelayOutput::Close { connection } if *connection == conn))
        {
            closed = true;
            break;
        }
    }
    assert!(closed, "a loop of fetches is cut");
}

/// Criterion 47 c: opening one document of a workspace of 20 documents of 1,000 objects each
/// transfers only the list and that document, at most 15 percent of the workspace's bytes; the
/// other 19 are not asked for.
#[test]
fn criterion_47_opening_one_document_transfers_at_most_15_percent() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a, 20, 1_000);
    let w = ws.add(2, false);
    let total = ws.room_bytes();
    let before = ws.devs[w].rx_bytes;
    ws.admit(a, w, Some(&[]));
    let list_bytes = ws.devs[w].rx_bytes - before;
    ws.devs[w].session().fetch_stream(doc(7), 0).unwrap();
    ws.pump();
    let opened = ws.devs[w].rx_bytes - before;
    assert_eq!(ws.devs[w].json(&[doc(7)]), ws.devs[a].json(&[doc(7)]));
    let tags = fetched_tags(&ws.devs[w]);
    for n in (1..=20).filter(|n| *n != 7) {
        assert!(!tags.contains(&tag(doc(n))), "document {n} not asked for");
    }
    assert!(
        opened * 100 <= total * 15,
        "list {list_bytes} + document = {opened} of {total} bytes"
    );
    assert!(
        list_bytes < 1_000_000,
        "the list within criterion 47 b's 1 MB"
    );
}

/// c1 review 3 items 1 and 3 (c2 ux-notes 20.8): a stream whose record does not apply is read
/// again from its snapshot by a `Fetch` of that stream and the untagged part, not by a resync of
/// the room; a
/// second ask at the same room head sends nothing, a forced one (Get again) does.
#[test]
fn one_stream_is_read_again_by_its_own_fetch() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.devs[w].session().fetch_stream(doc(3), 0).unwrap();
    ws.pump();
    ws.edit(a, doc(2), 2);
    ws.run(100);
    let before = ws.devs[w].fetches.len();
    assert!(ws.devs[w].session().refetch_stream(doc(2), false));
    ws.pump();
    let asked: Vec<Vec<(StreamTag, u64)>> = ws.devs[w].fetches[before..].to_vec();
    // The untagged part goes along (architect review 2 of c2, must 2).
    let mut expected = vec![([0; 16], 0), (tag(doc(2)), 0)];
    expected.sort_unstable();
    assert_eq!(
        asked,
        vec![expected],
        "that stream and the untagged part, from 0"
    );
    assert!(ws.devs[w].s().fetch_progress(doc(2)).unwrap().done);
    assert!(
        ws.devs[w].s().stored_stream_cursor(doc(3)).is_some(),
        "the others untouched"
    );
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    let after = ws.devs[w].fetches.len();
    assert!(ws.devs[w].session().refetch_stream(doc(2), false));
    ws.pump();
    assert_eq!(ws.devs[w].fetches.len(), after, "once per room head");
    assert!(ws.devs[w].session().refetch_stream(doc(2), true));
    ws.pump();
    assert_eq!(ws.devs[w].fetches.len(), after + 1, "Get again always asks");
    assert!(
        !ws.devs[w].session().refetch_stream(doc(1), true),
        "a stream not fetched: the caller reads the room whole"
    );
}

/// Criterion 54 b and d without a browser (c2 stage 3 leftovers; Chromium checked it by hand
/// before): `W`'s site data is cleared, the same device comes back holding nothing (restored
/// keys, an empty store); its first connection fetches the untagged part and the list only, each
/// document comes on demand with the content every device has, and the one edit that had not
/// reached the room is the one thing lost.
#[test]
fn after_cleared_site_data_every_synced_document_comes_back_on_demand() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.edit(w, doc(2), 2);
    ws.run(200);
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    // An edit made offline never reaches the room.
    ws.set_link(w, false);
    ws.run(6_000);
    ws.edit(w, doc(2), 1);
    assert_ne!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    // Site data cleared: nothing of `W` is left; the same device starts again, holding nothing.
    ws.devs[w].session = None;
    let back = ws.add(2, false);
    let member = SessionStart::Member {
        keyring: Vec::new(),
        epoch_keys: Vec::new(),
    };
    ws.start(back, member, Some(&[]));
    ws.run(500);
    assert!(ws.devs[back].s().is_online());
    let mut first: Vec<StreamTag> = ws.devs[back].fetches[0].iter().map(|(t, _)| *t).collect();
    first.sort_unstable();
    let mut expected = vec![[0; 16], tag(LIST)];
    expected.sort_unstable();
    assert_eq!(
        first, expected,
        "the untagged part and the list, no document"
    );
    assert_eq!(ws.devs[back].json(&[LIST]), ws.devs[a].json(&[LIST]));
    for id in [doc(1), doc(2), doc(3)] {
        assert!(
            !ws.devs[back].streams.contains_key(&id),
            "not before its press"
        );
        ws.devs[back].session().fetch_stream(id, 0).unwrap();
        ws.pump();
        ws.run(100);
        assert_eq!(
            ws.devs[back].json(&[id]),
            ws.devs[a].json(&[id]),
            "every synced document has its content"
        );
    }
    assert_ne!(
        ws.devs[back].json(&[doc(2)]),
        ws.devs[w].json(&[doc(2)]),
        "the edit that had not reached the room is gone"
    );
}
