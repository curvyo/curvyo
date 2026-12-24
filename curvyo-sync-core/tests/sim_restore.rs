//! The client rule after a restore (`specs/yccg-cloud` criterion 101, adrs.md §e.6): a server
//! started on a backup welcomes a device with a head below the device's cursor; the device reads
//! on from that head and uploads a fresh snapshot of what it holds, so every record the backup
//! lacks but a returning device holds is back, and a device that reads the room from its start
//! afterwards gets all of it. All mode here; the subset mode is in `sim_restore_subset.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds};
use curvyo_sync_core::SessionEvent;
use support::ROOM;
use support::sim::{Net, shared};

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

fn head(net: &Net) -> u64 {
    net.relay.room(&ROOM).unwrap().head_seq()
}

fn all_online(net: &Net, clients: &[usize]) -> bool {
    clients.iter().all(|&i| {
        let s = net.clients[i].session();
        s.is_online() && s.waiting() == 0
    })
}

#[test]
fn devices_ahead_of_a_restored_room_read_on_from_its_head_and_upload_what_it_lacks() {
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let (mut net, c) = shared(7, ROOM, doc, &[2]);
    let (a, b) = (c[0], c[1]);
    for x in 1..=3 {
        net.edit(a, |d| rect(d, f64::from(x)));
    }
    assert!(net.run_until(10_000, |n| n.converged(&[a, b])).is_some());
    net.run(500);
    // The backup: the relay's store at this moment.
    let backup = net.store.clone();
    let backup_head = head(&net);
    // Written after the backup: acknowledged by the old server, missing from the copy.
    for x in 10..=14 {
        net.edit(a, |d| rect(d, f64::from(x)));
        net.edit(b, |d| rect(d, f64::from(x) + 0.5));
    }
    assert!(
        net.run_until(10_000, |n| n.converged(&[a, b]) && all_online(n, &[a, b]))
            .is_some()
    );
    net.run(500);
    assert!(head(&net) > backup_head + 5);
    // Device b is closed while the server is replaced; a stays connected.
    net.close_app(b);
    net.store = backup;
    net.restart_relay();
    assert_eq!(head(&net), backup_head);
    net.run(2_000);
    net.reopen(b);
    assert!(
        net.run_until(30_000, |n| all_online(n, &[a, b])).is_some(),
        "both devices are members again: no pairing"
    );
    // The restored room holds the lost records again through the devices' snapshot.
    assert!(
        net.clients[a].saw(&SessionEvent::SnapshotDue {
            covers_seq: backup_head
        }) || net.clients[b].saw(&SessionEvent::SnapshotDue {
            covers_seq: backup_head
        }),
        "a snapshot at the restored head was asked of the app"
    );
    // New edits on both sides reach the other.
    net.edit(a, |d| rect(d, 40.0));
    net.edit(b, |d| rect(d, 41.0));
    assert!(
        net.run_until(30_000, |n| n.converged(&[a, b]) && all_online(n, &[a, b]))
            .is_some(),
        "a and b converge after the restore"
    );
    let json = net.clients[a].doc().export_json().unwrap();
    // A third device reads the room from its start: everything is there.
    let secret = net.invite(a, 24 * 3600);
    let w = net.add_client(3);
    net.join(w, secret);
    assert!(
        net.run_until(30_000, |n| n.converged(&[a, b, w])).is_some(),
        "a device joining after the restore gets every record a device held"
    );
    assert_eq!(net.clients[w].doc().export_json().unwrap(), json);
}
