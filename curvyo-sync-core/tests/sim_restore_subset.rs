//! The client rule after a restore in subset mode (`specs/yccg-cloud` criterion 101, adrs.md
//! §e.6): a browser whose stream cursors are above a restored room's head fetches from that head
//! and asks for a snapshot of each stream it holds whole; the desktop beside it (all mode) does the
//! same for the whole room, and both converge again.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod subset_sim;
mod support;

use curvyo_sync_core::{Relay, SessionEvent};
use subset_sim::{Ws, doc, tagged_room};

fn head(ws: &Ws) -> u64 {
    ws.index().records.last().map_or(0, |r| r.seq)
}

fn restore(ws: &mut Ws, backup: curvyo_sync_core::MemoryStore, devices: &[usize]) {
    for &i in devices {
        ws.set_link(i, false);
    }
    ws.store = backup;
    ws.relay = Relay::restore_index(ws.store.indexes()).unwrap();
    for &i in devices {
        ws.set_link(i, true);
    }
}

#[test]
fn a_subset_session_ahead_of_a_restored_room_snapshots_each_stream_it_holds() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[w].session().fetch_stream(doc(2), 0).unwrap();
    ws.pump();
    ws.run(500);
    let backup = ws.store.clone();
    let backup_head = head(&ws);
    ws.edit(a, doc(2), 3);
    ws.edit(w, doc(2), 2);
    ws.run(500);
    assert_eq!(ws.devs[w].json(&[doc(2)]), ws.devs[a].json(&[doc(2)]));
    let cursor = ws.devs[w].s().stored_stream_cursor(doc(2)).unwrap();
    assert!(cursor > backup_head, "the browser is ahead of the backup");
    ws.devs[w].events.clear();
    restore(&mut ws, backup, &[a, w]);
    ws.run(15_000);
    assert!(ws.devs[w].s().is_online() && ws.devs[a].s().is_online());
    assert!(
        ws.devs[w].events.iter().any(
            |e| matches!(e, SessionEvent::StreamSnapshotDue { stream, .. } if *stream == doc(2))
        ),
        "the browser asked for a snapshot of the stream it holds"
    );
    assert!(
        ws.devs[w]
            .events
            .iter()
            .all(|e| !matches!(e, SessionEvent::SnapshotDue { .. })),
        "never a whole snapshot in subset mode"
    );
    ws.edit(a, doc(2), 1);
    ws.edit(w, doc(2), 1);
    ws.run(2_000);
    assert_eq!(
        ws.devs[w].json(&[doc(2)]),
        ws.devs[a].json(&[doc(2)]),
        "both sides converge after the restore"
    );
}
