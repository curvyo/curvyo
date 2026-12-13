//! Deleting a room from the server through the simulator (plan task Q5, criterion 12): an admin
//! deletes, every device learns it at once or on its next connect, every device keeps its local
//! copy and stops reconnecting, and the workspace can be shared again as a new room.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    ClientFrame, NackReason, RelayFrame, SessionError, SessionEvent, SessionStart,
};
use support::sim::shared;
use support::{OTHER_ROOM, ROOM};

fn doc() -> Document {
    let doc = Document::new(100);
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
    doc
}

fn deleted(requested: bool) -> SessionEvent {
    SessionEvent::Deleted { requested }
}

/// An admin deletes: the relay forgets the room, the requester and the other device both end
/// with `Deleted` and do not reconnect, and both keep their documents.
#[test]
fn an_admin_deletes_and_every_device_keeps_its_copy() {
    let (mut net, c) = shared(11, ROOM, doc(), &[2]);
    let (a, b) = (c[0], c[1]);
    net.delete_room(a).unwrap();
    net.run(3_000);
    assert!(net.clients[a].saw(&deleted(true)));
    assert!(net.clients[b].saw(&deleted(false)));
    assert!(net.clients[a].session().has_ended() && net.clients[b].session().has_ended());
    assert!(net.relay.room(&ROOM).is_none());
    assert!(net.relay.tombstoned(&ROOM));
    let connects = net.clients[b].connect_times.len();
    net.run(120_000);
    assert_eq!(net.clients[b].connect_times.len(), connects, "no reconnect");
    assert_eq!(net.clients[a].doc().object_ids().len(), 1);
    assert_eq!(net.clients[b].doc().object_ids().len(), 1);
    // Terminal: a change made afterwards is refused as ended, the file is not touched.
    assert_eq!(
        net.clients[b]
            .session
            .as_mut()
            .unwrap()
            .push(curvyo_sync_core::RecordKind::Update, vec![1]),
        Err(SessionError::Ended)
    );
}

/// Only an admin can ask: a member's call fails at once and sends nothing.
#[test]
fn a_member_cannot_ask_to_delete() {
    let (mut net, c) = shared(12, ROOM, doc(), &[2]);
    let b = c[1];
    assert_eq!(net.delete_room(b), Err(SessionError::NotAdmin));
    net.run(1_000);
    assert!(
        !net.clients[b]
            .sent
            .iter()
            .any(|m| matches!(ClientFrame::decode(m), Ok(ClientFrame::DeleteRoom { .. })))
    );
    assert!(net.relay.room(&ROOM).is_some());
}

/// A device that was offline learns "deleted" on its next connect, also across a relay restart,
/// and keeps its data.
#[test]
fn an_offline_device_learns_it_on_its_next_connect() {
    let (mut net, c) = shared(13, ROOM, doc(), &[2, 3]);
    let (a, b, off) = (c[0], c[1], c[2]);
    net.set_link(off, false);
    net.delete_room(a).unwrap();
    net.run(2_000);
    assert!(net.clients[b].saw(&deleted(false)));
    net.restart_relay();
    net.set_link(off, true);
    net.network_back(off);
    net.run(30_000);
    assert!(net.clients[off].saw(&deleted(false)));
    assert!(net.clients[off].session().has_ended());
    assert_eq!(net.clients[off].doc().object_ids().len(), 1);
    let connects = net.clients[off].connect_times.len();
    net.run(120_000);
    assert_eq!(net.clients[off].connect_times.len(), connects);
}

/// Sharing again after a deletion makes a new room; the old id stays refused.
#[test]
fn sharing_again_makes_a_new_room() {
    let (mut net, c) = shared(14, ROOM, doc(), &[]);
    let a = c[0];
    net.delete_room(a).unwrap();
    net.run(2_000);
    assert!(net.clients[a].saw(&deleted(true)));
    net.start(a, OTHER_ROOM, 0, SessionStart::Share);
    net.run(3_000);
    assert!(net.relay.room(&OTHER_ROOM).is_some());
    assert!(net.clients[a].session().is_online());
    assert!(net.relay.tombstoned(&ROOM));
    assert!(net.relay.room(&ROOM).is_none());
}

/// The server could not store the deletion: the session tells the app nothing was deleted and
/// stays usable.
#[test]
fn a_failed_deletion_is_reported() {
    let (mut net, c) = shared(15, ROOM, doc(), &[]);
    let a = c[0];
    net.delete_room(a).unwrap();
    let now = net.now;
    net.clients[a].session.as_mut().unwrap().received(
        &RelayFrame::Nack {
            client_id: 0,
            reason: NackReason::Store,
        }
        .encode(),
        now,
    );
    net.pump(a);
    assert!(net.clients[a].saw(&SessionEvent::DeleteFailed));
    assert!(!net.clients[a].session().has_ended());
}
