//! A protocol 4 client against a relay of protocol 3 (plan task A6): the `Hello` refused with
//! `Protocol` before any `Welcome` makes the session ask again in protocol 3, and it syncs; a
//! protocol 4 relay admits it at once.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, MemoryStore, Millis, PROTOCOL_VERSION, RecordKind,
    RefusalReason, Relay, RelayFrame, RelayOutput, SessionConfig, SessionError, SessionEvent,
    SessionStart,
};
use support::{ROOM, device};

/// A relay that, like one before protocol 4, refuses a `Hello` naming a newer protocol.
struct Relay3 {
    relay: Relay,
    store: MemoryStore,
    old: bool,
    /// Refuses the next connection with this reason before its `Hello` (the limits).
    refuse_next: Vec<RefusalReason>,
}

/// Runs the session against the relay for `ms` virtual milliseconds; returns every `Hello`
/// protocol it sent and its events.
fn run(session: &mut ClientSession, relay: &mut Relay3, ms: u64) -> (Vec<u16>, Vec<SessionEvent>) {
    let mut hellos = Vec::new();
    let mut events = Vec::new();
    let mut conn = None;
    let mut now = Millis(1_800_000_000_000);
    for _ in 0..ms / 10 {
        now = now.plus(10);
        session.tick(now);
        let mut inbox: Vec<Vec<u8>> = Vec::new();
        loop {
            let outputs = session.drain();
            if outputs.is_empty() && inbox.is_empty() {
                break;
            }
            for output in outputs {
                match output {
                    ClientOutput::Connect => {
                        conn = Some(relay.relay.connect());
                        session.connected(now);
                        if let Some(reason) = relay.refuse_next.pop() {
                            inbox.push(RelayFrame::Refused { reason }.encode());
                        }
                    }
                    ClientOutput::Send(bytes) => {
                        let Some(c) = conn else { continue };
                        let refused = inbox.iter().any(|b| {
                            matches!(RelayFrame::decode(b), Ok(RelayFrame::Refused { .. }))
                        });
                        if refused {
                            continue;
                        }
                        if let Ok(ClientFrame::Hello { protocol, .. }) = ClientFrame::decode(&bytes)
                        {
                            hellos.push(protocol);
                            if relay.old && protocol > 3 {
                                let refused = RelayFrame::Refused {
                                    reason: RefusalReason::Protocol,
                                };
                                inbox.push(refused.encode());
                                continue;
                            }
                        }
                        let answered = relay.relay.receive(c, &bytes, now, [3; 32]);
                        for out in relay.store.settle(answered) {
                            if let RelayOutput::Send { connection, frame } = out
                                && connection == c
                            {
                                inbox.push(frame.encode());
                            }
                        }
                    }
                    ClientOutput::Close => {
                        if let Some(c) = conn.take() {
                            relay.relay.disconnect(c);
                        }
                        session.disconnected(now);
                    }
                    ClientOutput::Event(event) => events.push(event),
                }
            }
            for bytes in std::mem::take(&mut inbox) {
                session.received(&bytes, now);
            }
        }
    }
    (hellos, events)
}

fn session() -> ClientSession {
    let config = SessionConfig {
        room: ROOM,
        identity: device(1),
        peer_id: 1,
        nonce_seed: [4; 32],
        entropy_seed: [5; 32],
        since_seq: 0,
        start: SessionStart::Share,
    };
    ClientSession::new(config, Millis(1_800_000_000_000)).unwrap()
}

#[test]
fn an_older_relay_is_asked_again_in_protocol_3() {
    let mut relay = Relay3 {
        relay: Relay::new(),
        store: MemoryStore::new(),
        old: true,
        refuse_next: Vec::new(),
    };
    let mut client = session();
    client.push(RecordKind::Update, vec![1, 2, 3]).unwrap();
    let (hellos, events) = run(&mut client, &mut relay, 20_000);
    // Protocol 5 first, then 4 (ADR 0031 note 2026-12-22), then 3 for good.
    assert_eq!(hellos.first(), Some(&PROTOCOL_VERSION));
    assert_eq!(hellos.get(1), Some(&4), "{hellos:?}");
    assert!(hellos[2..].iter().all(|p| *p == 3), "{hellos:?}");
    assert!(hellos.len() >= 3);
    assert!(!events.iter().any(|e| matches!(e, SessionEvent::Refused(_))));
    assert!(events.contains(&SessionEvent::Online));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SessionEvent::Acked { .. }))
    );
    assert!(!client.has_ended());
    // Review S3: a relay of protocol 3 does not know `DeleteRoom`; none is sent.
    assert_eq!(client.delete_room(), Err(SessionError::Offline));
}

#[test]
fn a_protocol_4_relay_admits_at_once() {
    let mut relay = Relay3 {
        relay: Relay::new(),
        store: MemoryStore::new(),
        old: false,
        refuse_next: Vec::new(),
    };
    let mut client = session();
    let (hellos, events) = run(&mut client, &mut relay, 5_000);
    assert_eq!(hellos, vec![PROTOCOL_VERSION]);
    assert!(events.contains(&SessionEvent::Online));
}

/// Architect review B1: a limit refusal before admission (`Rate`, then `Busy`) is temporary; the
/// session reconnects with its backoff, is admitted and its push is stored.
#[test]
fn a_limit_refusal_is_retried_and_then_admitted() {
    let mut relay = Relay3 {
        relay: Relay::new(),
        store: MemoryStore::new(),
        old: false,
        refuse_next: vec![RefusalReason::Busy, RefusalReason::Rate],
    };
    let mut client = session();
    client.push(RecordKind::Update, vec![1, 2, 3]).unwrap();
    let (hellos, events) = run(&mut client, &mut relay, 30_000);
    assert!(hellos.len() >= 3, "{hellos:?}");
    assert!(!events.iter().any(|e| matches!(e, SessionEvent::Refused(_))));
    assert!(events.contains(&SessionEvent::Online));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SessionEvent::Acked { .. }))
    );
    assert!(!client.has_ended());
}

/// Architect review 1 of c2, should 6: a protocol 4 relay that refuses `protocol` after the
/// `Challenge` (here every `Proof`) makes a fallen-back session ask again in protocol 5 once, not
/// forever: 5, 4, 5, 4, then the refusal is shown and the session ends.
#[test]
fn the_retry_in_protocol_5_after_a_challenge_happens_once() {
    let mut s = session();
    let mut now = Millis(1_800_000_000_000);
    let mut hellos = Vec::new();
    let mut events = Vec::new();
    for _ in 0..20_000 {
        now = now.plus(10);
        s.tick(now);
        let mut inbox = Vec::new();
        for output in s.drain() {
            match output {
                ClientOutput::Connect => s.connected(now),
                ClientOutput::Send(bytes) => match ClientFrame::decode(&bytes) {
                    Ok(ClientFrame::Hello { protocol, .. }) => {
                        hellos.push(protocol);
                        inbox.push(if protocol > 4 {
                            RelayFrame::Refused {
                                reason: RefusalReason::Protocol,
                            }
                        } else {
                            RelayFrame::Challenge { nonce: [1; 32] }
                        });
                    }
                    Ok(ClientFrame::Proof { .. }) => inbox.push(RelayFrame::Refused {
                        reason: RefusalReason::Protocol,
                    }),
                    _ => {}
                },
                ClientOutput::Close => s.disconnected(now),
                ClientOutput::Event(event) => events.push(event),
            }
        }
        for frame in inbox {
            s.received(&frame.encode(), now);
        }
        if s.has_ended() {
            for output in s.drain() {
                if let ClientOutput::Event(event) = output {
                    events.push(event);
                }
            }
            break;
        }
    }
    assert_eq!(hellos, vec![PROTOCOL_VERSION, 4, PROTOCOL_VERSION, 4]);
    assert!(s.has_ended());
    assert!(events.contains(&SessionEvent::Refused(RefusalReason::Protocol)));
}

/// A reconnect from an open connection (`use_all`, `use_subset`, `cancel_stream`) forgets the
/// old connection's `Challenge`: a relay now older that refuses the new `Hello` before any
/// `Challenge` makes the session ask again in a lower protocol, it does not end it. The host
/// reports no `disconnected` for a `Close` the session asked for (as the browser's transport).
#[test]
fn a_hello_refused_after_a_reconnect_falls_back() {
    let mut s = session();
    let mut now = Millis(1_800_000_000_000);
    let mut hellos = Vec::new();
    let mut events = Vec::new();
    let mut older = false;
    for step in 0..2_000 {
        now = now.plus(10);
        if step == 100 {
            older = true;
            s.use_all(0);
        }
        s.tick(now);
        let mut inbox = Vec::new();
        for output in s.drain() {
            match output {
                ClientOutput::Connect => s.connected(now),
                ClientOutput::Send(bytes) => {
                    if let Ok(ClientFrame::Hello { protocol, .. }) = ClientFrame::decode(&bytes) {
                        hellos.push(protocol);
                        inbox.push(if older && protocol > 4 {
                            RelayFrame::Refused {
                                reason: RefusalReason::Protocol,
                            }
                        } else {
                            RelayFrame::Challenge { nonce: [1; 32] }
                        });
                    }
                }
                ClientOutput::Close => {}
                ClientOutput::Event(event) => events.push(event),
            }
        }
        for frame in inbox {
            s.received(&frame.encode(), now);
        }
    }
    assert_eq!(hellos.first(), Some(&PROTOCOL_VERSION), "{hellos:?}");
    assert!(hellos.len() >= 3, "{hellos:?}");
    assert_eq!(hellos.last(), Some(&4), "{hellos:?}");
    assert!(
        !events.iter().any(|e| matches!(e, SessionEvent::Refused(_))),
        "{events:?}"
    );
    assert!(!s.has_ended());
}
