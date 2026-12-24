//! The login rule through the simulator (plan task B2.1, criteria 21, 29, 30, 34, 42): sessions
//! with real replicas against a relay whose gate is built by hand. A ticket is presented on every
//! connection, a room is linked by an admin's `Link`, the grace runs on the simulated clock, and
//! local work goes on whatever the relay says.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeSet;

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, Gate, LinkKind, LinkOutcome, Login, Millis, Owner,
    RefusalReason, RelayFrame, RoomId, RoomLink, SessionConfig, SessionEvent, SessionStart,
};
use support::sim::{Net, shared};
use support::{OTHER_ROOM, ROOM, device, seed};

const A: Owner = Owner([0xa0; 16]);
const B: Owner = Owner([0xb0; 16]);

fn doc() -> Document {
    let doc = Document::new(100);
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
    doc
}

fn open_for(owners: &[Owner]) -> Gate {
    Gate {
        login: Login::Open,
        enabled: owners.iter().copied().collect::<BTreeSet<_>>(),
        ..Gate::default()
    }
}

/// A login-required gate whose grace ends `ms` after the simulator's clock now.
fn required_in(net: &Net, ms: u64, owners: &[Owner]) -> Gate {
    Gate {
        login: Login::Required {
            grace_end: net.now.plus(ms),
        },
        enabled: owners.iter().copied().collect(),
        ..Gate::default()
    }
}

fn refused(reason: RefusalReason) -> SessionEvent {
    SessionEvent::Refused(reason)
}

/// With login open an app signed in to an account presents a ticket on every connection and its
/// room is linked as a plain room; one that is not signed in is admitted as before.
#[test]
fn a_ticketed_share_is_linked_and_an_unticketed_join_is_admitted() {
    let mut net = Net::new(21);
    net.set_gate(open_for(&[A]));
    let a = net.add_client(1);
    net.clients[a].account = Some(A);
    net.share(a, ROOM, doc());
    net.run(500);
    assert!(net.clients[a].session().is_online());
    assert_eq!(
        net.relay.links()[&ROOM],
        RoomLink {
            owner: A,
            group: false,
            machine: false,
            old: false
        }
    );
    let secret = net.invite(a, 3600);
    let b = net.add_client(2);
    net.join(b, secret);
    assert!(net.run_until(5_000, |n| n.converged(&[a, b])).is_some());
    assert!(
        !net.clients[b]
            .events
            .iter()
            .any(|e| matches!(e, SessionEvent::Grace { .. } | SessionEvent::Refused(_)))
    );
}

/// Each connection of a signed-in app presents a new ticket: after the network drops and comes
/// back, the reconnect is ticketed again and the session is online.
#[test]
fn a_reconnect_presents_a_new_ticket() {
    let mut net = Net::new(22);
    net.set_gate(open_for(&[A]));
    let a = net.add_client(1);
    net.clients[a].account = Some(A);
    net.share(a, ROOM, doc());
    net.run(500);
    // The app notices the cut by its missing pongs, then the network is back.
    net.set_link(a, false);
    net.run(40_000);
    net.set_link(a, true);
    net.network_back(a);
    assert!(
        net.run_until(15_000, |n| n.clients[a].session().is_online())
            .is_some()
    );
    let tickets = net.clients[a]
        .sent
        .iter()
        .filter(|bytes| matches!(ClientFrame::decode(bytes), Ok(ClientFrame::Ticket { .. })))
        .count();
    assert!(tickets >= 2, "a new ticket for the reconnect");
}

/// Criterion 29: a required cloud creates no room without a login, also in the grace; the app
/// learns `login-required`, its session ends and its document stays; signed in, it shares.
#[test]
fn a_required_cloud_creates_rooms_only_with_a_login() {
    let mut net = Net::new(23);
    let gate = required_in(&net, 86_400_000, &[A]);
    net.set_gate(gate);
    let plain = net.add_client(1);
    net.share(plain, ROOM, doc());
    net.run(500);
    assert!(net.clients[plain].saw(&refused(RefusalReason::LoginRequired)));
    assert!(net.clients[plain].session().has_ended());
    assert!(net.relay.room(&ROOM).is_none());
    assert_eq!(
        net.clients[plain].doc().object_ids().len(),
        1,
        "local work stays"
    );

    let signed_in = net.add_client(2);
    net.clients[signed_in].account = Some(A);
    net.share(signed_in, OTHER_ROOM, doc());
    net.run(500);
    assert!(net.clients[signed_in].session().is_online());
    assert_eq!(net.relay.owner_rooms(A), vec![OTHER_ROOM]);
}

/// Criteria 29 and 42: switching to required leaves an existing room syncing for an unticketed
/// device during the grace, which is told the grace's end; at the end the relay closes it
/// `login-required`, and the signed-in device carries on.
#[test]
fn the_grace_keeps_an_unticketed_device_syncing_until_it_ends() {
    let mut net = Net::new(24);
    net.set_gate(open_for(&[A]));
    let a = net.add_client(1);
    net.clients[a].account = Some(A);
    net.share(a, ROOM, doc());
    net.run(500);
    let secret = net.invite(a, 3600);
    let b = net.add_client(2);
    net.join(b, secret);
    assert!(net.run_until(5_000, |n| n.converged(&[a, b])).is_some());

    let gate = required_in(&net, 60_000, &[A]);
    let Login::Required { grace_end } = gate.login else {
        unreachable!()
    };
    net.set_gate(gate);
    net.run(500);
    assert!(net.clients[b].saw(&SessionEvent::Grace {
        end: grace_end.unix_seconds()
    }));
    assert!(
        !net.clients[a]
            .events
            .iter()
            .any(|e| matches!(e, SessionEvent::Grace { .. })),
        "a ticketed device is told nothing"
    );
    net.edit(b, |d| {
        let _ = d.create_rect(RectBounds {
            origin: Point::new(9.0, 9.0),
            width: Length::from_mm(1.0),
            height: Length::from_mm(1.0),
        });
    });
    assert!(net.run_until(5_000, |n| n.converged(&[a, b])).is_some());

    net.run(70_000);
    assert!(net.clients[b].saw(&refused(RefusalReason::LoginRequired)));
    assert!(net.clients[b].session().has_ended());
    assert_eq!(net.clients[b].doc().object_ids().len(), 2, "the copy stays");
    assert!(
        net.clients[a].session().is_online(),
        "the account's device goes on"
    );
}

/// Criterion 30: after the grace a signed-in admin links a room that was never linked: the
/// unticketed device is refused, signs in (a new session with a ticket), and its `Link` is
/// answered `done`; the room is then the account's.
#[test]
fn a_signed_in_admin_links_an_unlinked_room_after_the_grace() {
    let mut net = Net::new(25);
    net.set_gate(open_for(&[A]));
    let a = net.add_client(1);
    net.share(a, ROOM, doc());
    net.run(500);
    assert!(net.relay.links().is_empty());
    let gate = required_in(&net, 5_000, &[A]);
    net.set_gate(gate);
    net.run(6_000);
    assert!(net.clients[a].saw(&refused(RefusalReason::LoginRequired)));

    let session = net.clients[a].session();
    let (keyring, epoch_keys, cursor) = (
        session.keyring_entries(),
        session.epoch_keys(),
        session.cursor(),
    );
    net.clients[a].account = Some(A);
    net.clients[a].link_goal = Some(LinkKind::Room);
    net.start(
        a,
        ROOM,
        cursor,
        SessionStart::Member {
            keyring,
            epoch_keys,
        },
    );
    assert!(
        net.run_until(5_000, |n| n.clients[a]
            .saw(&SessionEvent::LinkDone(LinkOutcome::Done)))
            .is_some()
    );
    assert_eq!(net.relay.owner_rooms(A), vec![ROOM]);
    assert!(net.clients[a].session().is_online());
}

/// Criterion 30: another account's `Link` of a linked room is `linked-room`; a second device
/// group of one account is `linked-account`; the sessions stay online, nothing changes.
#[test]
fn link_answers_are_events_and_the_session_goes_on() {
    let mut net = Net::new(26);
    net.set_gate(open_for(&[A, B]));
    let first = net.add_client(1);
    net.clients[first].account = Some(A);
    net.clients[first].link_goal = Some(LinkKind::Group);
    net.share(first, ROOM, doc());
    assert!(
        net.run_until(5_000, |n| n.clients[first]
            .saw(&SessionEvent::LinkDone(LinkOutcome::Done)))
            .is_some()
    );
    assert_eq!(
        net.relay.links()[&ROOM],
        RoomLink {
            owner: A,
            group: true,
            machine: false,
            old: false
        }
    );

    let second = net.add_client(2);
    net.clients[second].account = Some(A);
    net.clients[second].link_goal = Some(LinkKind::Group);
    net.share(second, OTHER_ROOM, doc());
    assert!(
        net.run_until(5_000, |n| n.clients[second]
            .saw(&SessionEvent::LinkDone(LinkOutcome::LinkedAccount)))
            .is_some()
    );
    assert_eq!(
        net.relay.links()[&OTHER_ROOM],
        RoomLink {
            owner: A,
            group: false,
            machine: false,
            old: false
        }
    );

    // The same admin identity on another app, signed in as B, asks for ROOM.
    let session = net.clients[first].session();
    let (keyring, epoch_keys) = (session.keyring_entries(), session.epoch_keys());
    let intruder = net.add_client(1);
    net.clients[intruder].account = Some(B);
    net.clients[intruder].link_goal = Some(LinkKind::Room);
    net.start(
        intruder,
        ROOM,
        0,
        SessionStart::Member {
            keyring,
            epoch_keys,
        },
    );
    assert!(
        net.run_until(5_000, |n| n.clients[intruder]
            .saw(&SessionEvent::LinkDone(LinkOutcome::LinkedRoom)))
            .is_some()
    );
    assert!(net.clients[intruder].session().is_online());
    assert_eq!(net.relay.links()[&ROOM].owner, A);
}

/// Criteria 21 and 34: disabling an account closes its ticketed connections and its rooms'
/// connections within a second of the call; a device of another account stays online.
#[test]
fn disabling_an_account_closes_its_devices_within_a_second() {
    let (mut net, c) = shared(27, ROOM, doc(), &[2]);
    let (a, b) = (c[0], c[1]);
    // An account linked to ROOM after the fact, as the admin's app would.
    net.set_gate(open_for(&[A, B]));
    net.close_app(a);
    net.clients[a].account = Some(A);
    net.clients[a].link_goal = Some(LinkKind::Room);
    net.reopen(a);
    assert!(
        net.run_until(5_000, |n| n.relay.links().contains_key(&ROOM))
            .is_some()
    );
    let other = net.add_client(3);
    net.clients[other].account = Some(B);
    net.share(other, OTHER_ROOM, doc());
    net.run(500);
    assert!(net.clients[b].session().is_online());

    net.set_gate(open_for(&[B]));
    assert!(
        net.run_until(1_000, |n| {
            n.clients[a].saw(&refused(RefusalReason::AccountDisabled))
                && n.clients[b].saw(&refused(RefusalReason::AccountDisabled))
        })
        .is_some(),
        "the account's device and its room's other device are closed"
    );
    assert!(net.clients[other].session().is_online());
    assert_eq!(
        net.clients[b].doc().object_ids().len(),
        1,
        "local work stays on both"
    );
}

/// A session that sent a ticket never asks again in protocol 3: a `Protocol` refusal ends it
/// (the app shows "needs a newer Curvyo"); without a ticket the fallback of plan task A6 stays.
#[test]
fn a_ticketed_session_does_not_fall_back_to_protocol_3() {
    let start = |ticket: bool| {
        let mut session = ClientSession::new(
            SessionConfig {
                room: ROOM,
                identity: device(1),
                peer_id: 1,
                nonce_seed: seed(1, 1),
                entropy_seed: seed(1, 2),
                since_seq: 0,
                start: SessionStart::Share,
            },
            Millis(1_800_000_000_000),
        )
        .unwrap();
        if ticket {
            session.present_ticket(A.0, [7; 32], None);
        }
        session.drain();
        session.connected(Millis(1_800_000_000_000));
        let sent: Vec<ClientFrame> = session
            .drain()
            .into_iter()
            .filter_map(|o| match o {
                ClientOutput::Send(bytes) => Some(ClientFrame::decode(&bytes).unwrap()),
                _ => None,
            })
            .collect();
        (session, sent)
    };
    let (mut session, sent) = start(true);
    assert!(matches!(sent[0], ClientFrame::Ticket { ticket } if ticket.0 == [7; 32]));
    assert!(matches!(sent[1], ClientFrame::Hello { protocol: 5, .. }));
    // Protocol 5 refused: asked again in 4, with a fresh ticket (ADR 0031 note 2026-12-22).
    session.received(
        &RelayFrame::Refused {
            reason: RefusalReason::Protocol,
        }
        .encode(),
        Millis(1_800_000_000_010),
    );
    assert!(!session.has_ended(), "a refused 5 asks again in 4");
    let sent = reconnect(&mut session, true);
    assert!(matches!(sent[0], ClientFrame::Ticket { ticket } if ticket.0 == [7; 32]));
    assert!(matches!(sent[1], ClientFrame::Hello { protocol: 4, .. }));
    session.received(
        &RelayFrame::Refused {
            reason: RefusalReason::Protocol,
        }
        .encode(),
        Millis(1_800_000_000_010),
    );
    assert!(session.has_ended());
    assert!(
        !session
            .drain()
            .iter()
            .any(|o| matches!(o, ClientOutput::Connect)),
        "no second attempt"
    );

    let (mut plain, sent) = start(false);
    assert!(matches!(sent[0], ClientFrame::Hello { protocol: 5, .. }));
    let refuse = |plain: &mut ClientSession| {
        plain.received(
            &RelayFrame::Refused {
                reason: RefusalReason::Protocol,
            }
            .encode(),
            Millis(1_800_000_000_010),
        );
    };
    refuse(&mut plain);
    assert!(!plain.has_ended(), "it asks again in protocol 4");
    let sent = reconnect(&mut plain, false);
    assert!(matches!(sent[0], ClientFrame::Hello { protocol: 4, .. }));
    refuse(&mut plain);
    assert!(!plain.has_ended(), "it asks again in protocol 3");
}

/// Ticks a refused session until it connects again (presenting a fresh ticket first when
/// `ticket`); returns the frames it sends then.
fn reconnect(session: &mut ClientSession, ticket: bool) -> Vec<ClientFrame> {
    let mut now = Millis(1_800_000_000_010);
    for _ in 0..400 {
        now = now.plus(50);
        session.tick(now);
        if session
            .drain()
            .iter()
            .any(|o| matches!(o, ClientOutput::Connect))
        {
            if ticket {
                session.present_ticket(A.0, [7; 32], None);
                session.drain();
            }
            session.connected(now);
            return session
                .drain()
                .into_iter()
                .filter_map(|o| match o {
                    ClientOutput::Send(bytes) => Some(ClientFrame::decode(&bytes).unwrap()),
                    _ => None,
                })
                .collect();
        }
    }
    panic!("no reconnect");
}

/// Architect review S2: after a `DeviceGroup` and a refused `Hello`, the retry in protocol 3 sends a
/// `Hello` only.
#[test]
fn a_device_group_naming_session_retries_in_protocol_3_without_naming_it() {
    let mut session = ClientSession::new(
        SessionConfig {
            room: ROOM,
            identity: device(1),
            peer_id: 1,
            nonce_seed: seed(1, 1),
            entropy_seed: seed(1, 2),
            since_seq: 0,
            start: SessionStart::Share,
        },
        Millis(1_800_000_000_000),
    )
    .unwrap();
    session.name_device_group(ROOM);
    session.drain();
    let sent_of = |session: &mut ClientSession| -> Vec<ClientFrame> {
        session
            .drain()
            .into_iter()
            .filter_map(|o| match o {
                ClientOutput::Send(bytes) => Some(ClientFrame::decode(&bytes).unwrap()),
                _ => None,
            })
            .collect()
    };
    session.connected(Millis(1_800_000_000_000));
    let first = sent_of(&mut session);
    assert!(matches!(first[0], ClientFrame::DeviceGroup { .. }));
    assert!(matches!(first[1], ClientFrame::Hello { protocol: 5, .. }));
    let refuse = |session: &mut ClientSession| {
        session.received(
            &RelayFrame::Refused {
                reason: RefusalReason::Protocol,
            }
            .encode(),
            Millis(1_800_000_000_010),
        );
        assert!(!session.has_ended());
    };
    refuse(&mut session);
    // Protocol 4 still names the device group.
    let second = reconnect(&mut session, false);
    assert!(matches!(second[0], ClientFrame::DeviceGroup { .. }));
    assert!(matches!(second[1], ClientFrame::Hello { protocol: 4, .. }));
    refuse(&mut session);
    let retry = reconnect(&mut session, false);
    assert_eq!(retry.len(), 1, "{retry:?}");
    assert!(matches!(retry[0], ClientFrame::Hello { protocol: 3, .. }));
}

/// A group of account A: device 1 signed in founds it and links it, device 2 joins unticketed.
/// Returns the simulator and both clients, converged, with the grace over.
fn linked_group(seed: u64) -> (Net, usize, usize) {
    let mut net = Net::new(seed);
    net.set_gate(open_for(&[A, B]));
    let a = net.add_client(1);
    net.clients[a].account = Some(A);
    net.clients[a].link_goal = Some(LinkKind::Group);
    net.share(a, ROOM, doc());
    assert!(
        net.run_until(5_000, |n| n.clients[a]
            .saw(&SessionEvent::LinkDone(LinkOutcome::Done)))
            .is_some()
    );
    let secret = net.invite(a, 3600);
    let b = net.add_client(2);
    net.clients[b].device_group = Some(ROOM);
    net.join(b, secret);
    assert!(net.run_until(5_000, |n| n.converged(&[a, b])).is_some());
    let gate = required_in(&net, 5_000, &[A, B]);
    net.set_gate(gate);
    net.run(6_000);
    (net, a, b)
}

/// Frage n3zg, answer A: after the grace a device of a linked group syncs without a ticket (also
/// after it reconnects) and creates a room for its account; a device of an unlinked group is
/// `login-required`.
#[test]
fn a_linked_groups_device_works_without_a_ticket_after_the_grace() {
    let (mut net, a, b) = linked_group(31);
    assert!(
        net.clients[b].session().is_online(),
        "admitted before, kept"
    );
    net.close_app(b);
    net.reopen(b);
    assert!(
        net.run_until(5_000, |n| n.clients[b].session().is_online())
            .is_some(),
        "a new connection without a ticket is admitted"
    );
    assert!(net.clients[a].session().is_online());

    let desktop = net.add_client(2);
    net.clients[desktop].device_group = Some(ROOM);
    net.share(desktop, OTHER_ROOM, doc());
    net.run(500);
    assert!(net.clients[desktop].session().is_online());
    assert_eq!(
        net.relay.links()[&OTHER_ROOM],
        RoomLink {
            owner: A,
            group: false,
            machine: false,
            old: false
        }
    );

    let stranger = net.add_client(3);
    net.clients[stranger].device_group = Some(ROOM);
    net.share(stranger, RoomId([0xd7; 16]), doc());
    net.run(500);
    assert!(net.clients[stranger].saw(&refused(RefusalReason::LoginRequired)));
}

/// Criterion 21 and 34 with answer A: disabling the account closes its group's unticketed
/// devices within a second.
#[test]
fn disabling_the_account_closes_the_groups_unticketed_devices() {
    let (mut net, a, b) = linked_group(32);
    net.set_gate(open_for(&[B]));
    assert!(
        net.run_until(1_000, |n| {
            n.clients[a].saw(&refused(RefusalReason::AccountDisabled))
                && n.clients[b].saw(&refused(RefusalReason::AccountDisabled))
        })
        .is_some()
    );
}

/// Answer A: a device removed from the group acts for no account: after the grace its
/// unticketed connection is `login-required`, never admitted.
#[test]
fn a_removed_device_is_not_admitted_without_a_ticket() {
    let (mut net, a, b) = linked_group(33);
    let removed = net.clients[b].session().me();
    net.clients[a]
        .session
        .as_mut()
        .unwrap()
        .remove(removed)
        .unwrap();
    net.pump(a);
    net.run(1_000);
    let session = net.clients[b].session();
    let (keyring, epoch_keys, cursor) = (
        session.keyring_entries(),
        session.epoch_keys(),
        session.cursor(),
    );
    net.start(
        b,
        ROOM,
        cursor,
        SessionStart::Member {
            keyring,
            epoch_keys,
        },
    );
    net.run(1_000);
    assert!(!net.clients[b].session().is_online());
    assert!(net.clients[b].saw(&refused(RefusalReason::LoginRequired)));
}

/// Answer A: removing a device from the group closes its other connections `login-required` at
/// once after the grace.
#[test]
fn removing_a_device_closes_its_other_connections_after_the_grace() {
    let (mut net, a, b) = linked_group(34);
    let other = net.add_client(2);
    net.clients[other].device_group = Some(ROOM);
    net.share(other, OTHER_ROOM, doc());
    net.run(500);
    assert!(net.clients[other].session().is_online());
    let removed = net.clients[b].session().me();
    net.clients[a]
        .session
        .as_mut()
        .unwrap()
        .remove(removed)
        .unwrap();
    net.pump(a);
    assert!(
        net.run_until(1_000, |n| n.clients[other]
            .saw(&refused(RefusalReason::LoginRequired)))
            .is_some()
    );
}
