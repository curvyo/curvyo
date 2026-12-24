//! The app's anchor of a machine room's member list (`specs/yccg-cloud` review M1, 2026-12-24):
//! a hostile cloud that serves its own lower-hash genesis and a record naming its own key gets no
//! channel and no job byte, and one that serves the member list from before a rotation is
//! refused once this device accepted the newer heads.

use curvyo_crypto_core::keyring::{Entry, EntryHash, Payload, RecipientWrap};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, Sealing, seal, wrap_epoch_key};
use curvyo_document_core::DevicesList;
use curvyo_sync_core::machine_record::MachineRecord;
use curvyo_sync_core::{ClientFrame, ConnectionId, RecordKind, RelayFrame, RoomId};

use super::{ChannelEndWord, MachineRoom, Net, ROOM, RoomEvent, RoomPin, T0, URL, enrolled, keys};

/// A genesis of the room by the operator (`keys(9)`) with this app and the operator's
/// "connector" (`keys(8)`) as admins and an epoch 0 wrap to the app, whose hash is lower than
/// `real`'s (the old replay took the lowest root), and the record naming `keys(8)`.
fn forged_root(real: EntryHash) -> (Entry, Vec<u8>) {
    let document = RoomId(ROOM).document_id();
    let key = EpochKey::from_bytes([0x66; 32]);
    let app = keys(1).identity();
    for n in 0..=255u8 {
        let genesis = Entry::sign(
            Vec::new(),
            &keys(9),
            Payload::Genesis {
                document_id: document,
                admins: vec![keys(9).identity(), app, keys(8).identity()],
                epoch0_wraps: [keys(9).identity(), app, keys(8).identity()]
                    .iter()
                    .map(|who| RecipientWrap {
                        member: who.member,
                        wrap: wrap_epoch_key(&key, 0, document, who, [n; 32]).unwrap(),
                    })
                    .collect(),
            },
        )
        .unwrap();
        if genesis.try_hash().unwrap().0 >= real.0 {
            continue;
        }
        let record = MachineRecord {
            name: "Laser PC".into(),
            connector: keys(8).identity(),
            lan_spki_sha256: None,
            workspaces: Vec::new(),
        };
        let sealed = seal(
            &Sealing {
                kind: EnvelopeKind::Asset,
                epoch: 0,
                key: &key,
                document_id: document,
                sender_peer: 0,
                signer: Some(&keys(9)),
            },
            [5; 24],
            &record.encode().unwrap(),
        )
        .unwrap();
        return (genesis, sealed);
    }
    panic!("no lower-hash genesis in 256 tries");
}

/// A hostile relay's session: the challenge, the welcome, then `frames`; the app's events.
fn hostile(pin: RoomPin, frames: &[Vec<u8>]) -> (MachineRoom, Vec<RoomEvent>) {
    let (mut room, mut out) =
        MachineRoom::start(keys(1), RoomId(ROOM), URL, "Marc's laptop", pin, T0);
    out.extend(room.receive(&RelayFrame::Challenge { nonce: [1; 32] }.encode(), T0));
    out.extend(
        room.receive(
            &RelayFrame::Welcome {
                head_seq: 1,
                snapshot_seq: 0,
                connection: ConnectionId(1),
            }
            .encode(),
            T0,
        ),
    );
    for frame in frames {
        out.extend(room.receive(frame, T0));
    }
    (room, out)
}

fn channel_opens(out: &[RoomEvent]) -> bool {
    out.iter().any(|e| {
        matches!(e, RoomEvent::Send(bytes)
            if matches!(ClientFrame::decode(bytes), Ok(ClientFrame::ChannelOpen { .. })))
    })
}

fn channel_bytes(out: &[RoomEvent]) -> bool {
    out.iter().any(|e| {
        matches!(e, RoomEvent::Send(bytes)
            if matches!(ClientFrame::decode(bytes), Ok(ClientFrame::ChannelOpen { .. } | ClientFrame::ChannelMsg { .. })))
    })
}

fn keyring(entry: &Entry) -> Vec<u8> {
    RelayFrame::Keyring {
        entry: entry.encode().unwrap(),
    }
    .encode()
}

fn record(sealed: Vec<u8>) -> Vec<u8> {
    RelayFrame::Record {
        seq: 1,
        kind: RecordKind::Asset,
        envelope: sealed,
    }
    .encode()
}

#[test]
fn m1_a_forged_lower_hash_root_with_a_foreign_connector_opens_no_channel() {
    let (net, _) = enrolled();
    let real = net.genesis.expect("the welcome named the genesis");
    let (forged, sealed) = forged_root(real);
    let frames = vec![keyring(&forged), record(sealed)];

    // Control: a device that would take the forged root (pinned to it) opens a channel to the
    // operator's key, so the attack is real.
    let taken = RoomPin {
        genesis: Some(forged.try_hash().unwrap()),
        heads: Vec::new(),
    };
    let (mut fooled, _) = hostile(taken, &frames);
    assert_eq!(fooled.connector(), Some(keys(8).identity()));
    assert!(channel_opens(&fooled.open_channel(T0, [0x48; 32])));

    // The pinned device: no record, no channel, no job byte; the room could not be verified.
    let (mut room, mut out) = hostile(net.pin(), &frames);
    assert_eq!(room.record(), None, "the forged record is not read");
    out.extend(room.open_channel(T0, [0x48; 32]));
    out.extend(room.send_message(r#"{"type":"Job","name":"cut"}"#, false));
    assert!(!channel_bytes(&out), "{out:?}");
    assert!(
        out.contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{out:?}"
    );
    assert!(!room.has_channel());
}

#[test]
fn m1_an_entry_without_a_pin_opens_no_channel() {
    let (mut net, _) = enrolled();
    net.connector(2);
    let unpinned = RoomPin::default();
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        unpinned,
        net.now,
    );
    net.app_events.clear();
    let ac = net.app(room, out);
    assert!(
        net.app_events
            .contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "the first record says so: {:?}",
        net.app_events
    );
    net.app_events.clear();
    net.act(ac, |r| r.open_channel(T0, [0x49; 32]));
    assert!(!net.room(ac).has_channel());
    assert_eq!(net.room(ac).record(), None);
    assert!(
        net.app_events
            .contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{:?}",
        net.app_events
    );
}

/// The heads the app reported when its channel verified.
fn reported_heads(net: &Net) -> Vec<EntryHash> {
    let heads = net
        .app_events
        .iter()
        .rev()
        .find_map(|e| match e {
            RoomEvent::Heads(heads) => Some(heads.clone()),
            _ => None,
        })
        .expect("the heads at the channel's verification");
    heads
        .iter()
        .map(|h| {
            let bytes: Vec<u8> = (0..32)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                .collect();
            EntryHash(bytes.try_into().unwrap())
        })
        .collect()
}

#[test]
fn m1_a_member_list_from_before_the_rotation_is_refused() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    // A group device opens a channel before the rotation: the relay's frames are kept.
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let before = net.app(room, out);
    net.app_events.clear();
    net.act(before, |r| r.open_channel(T0, [0x4a; 32]));
    assert!(net.room(before).channel_ready());
    let old_heads = reported_heads(&net);
    let old_frames: Vec<Vec<u8>> = net
        .delivered
        .iter()
        .filter(|(c, bytes)| {
            *c == before
                && matches!(
                    RelayFrame::decode(bytes),
                    Ok(RelayFrame::Keyring { .. } | RelayFrame::Record { .. })
                )
        })
        .map(|(_, b)| b.clone())
        .collect();
    net.parties.remove(&before);

    // The owner moves the room to the rotated identity; the device's next channel verifies and
    // it keeps the newer heads.
    net.act(ac, |r| r.move_connector(keys(3).identity(), None, [8; 24]));
    net.connector(3);
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let after = net.app(room, out);
    net.app_events.clear();
    net.act(after, |r| r.open_channel(T0, [0x4b; 32]));
    assert!(net.room(after).channel_ready());
    let new_heads = reported_heads(&net);
    assert_ne!(new_heads, old_heads);

    // A hostile relay replays the old member list and record (the old, maybe stolen, identity).
    let stored = |heads: Vec<EntryHash>| RoomPin {
        genesis: net.genesis,
        heads,
    };
    let (mut fooled, _) = hostile(stored(old_heads), &old_frames);
    assert_eq!(
        fooled.connector(),
        Some(keys(2).identity()),
        "control: the old list reads"
    );
    assert!(channel_opens(&fooled.open_channel(T0, [0x4c; 32])));
    let (mut room, mut out) = hostile(stored(new_heads), &old_frames);
    out.extend(room.open_channel(T0, [0x4c; 32]));
    out.extend(room.send_message(r#"{"type":"Job","name":"cut"}"#, false));
    assert!(!channel_bytes(&out), "the rollback is refused: {out:?}");
    assert!(
        out.contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{out:?}"
    );
}

#[test]
fn s1_a_record_whose_connector_key_differs_from_the_member_list_opens_no_channel() {
    // An admin-signed record names the connector's member id with another X25519 key: the Noise
    // static key comes from the member list, so the mismatch ends as not verified before
    // anything is sent.
    let (mut net, _) = enrolled();
    net.connector(2);
    let listed = keys(2).identity();
    let swapped = curvyo_crypto_core::Identity {
        member: listed.member,
        agreement: [0x5a; 32],
    };
    let sealed = seal(
        &Sealing {
            kind: EnvelopeKind::Asset,
            epoch: 0,
            key: &EpochKey::from_bytes([4; 32]),
            document_id: RoomId(ROOM).document_id(),
            sender_peer: 0,
            signer: Some(&keys(1)),
        },
        [6; 24],
        &MachineRecord {
            name: "Laser PC".into(),
            connector: swapped,
            lan_spki_sha256: None,
            workspaces: Vec::new(),
        }
        .encode()
        .unwrap(),
    )
    .unwrap();
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let fresh = net.app(room, out);
    let _ = net.room(fresh).receive(&record(sealed), T0);
    assert_eq!(net.room(fresh).connector(), Some(swapped));
    assert!(
        net.room(fresh).connector_in_room(),
        "the member id is listed"
    );
    let out = net.room(fresh).open_channel(T0, [0x4d; 32]);
    assert!(!channel_opens(&out), "{out:?}");
    assert!(out.contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)));
}

#[test]
fn m1_the_rotating_device_keeps_the_post_rotation_heads_and_refuses_the_old_list() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    // What the relay serves any device before the rotation (kept for the hostile replay).
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let probe = net.app(room, out);
    let old_frames: Vec<Vec<u8>> = net
        .delivered
        .iter()
        .filter(|(c, bytes)| {
            *c == probe
                && matches!(
                    RelayFrame::decode(bytes),
                    Ok(RelayFrame::Keyring { .. } | RelayFrame::Record { .. })
                )
        })
        .map(|(_, b)| b.clone())
        .collect();
    net.parties.remove(&probe);

    // The owner device that founded the room runs the switch-over; the relay never serves it
    // its own entries, so the heads come at the `Ack` of the record push after them.
    net.app_events.clear();
    net.act(ac, |r| r.move_connector(keys(3).identity(), None, [8; 24]));
    let heads = reported_heads(&net);
    let full = net.room(ac).heads_hex();
    assert_eq!(
        heads
            .iter()
            .map(|h| crate::session::hex(&h.0))
            .collect::<Vec<_>>(),
        full,
        "the full replay, own entries included"
    );

    // At its next connect a hostile relay serves it the old member list and record.
    let (mut room, mut out) = hostile(
        RoomPin {
            genesis: net.genesis,
            heads,
        },
        &old_frames,
    );
    assert_ne!(room.connector(), Some(keys(2).identity()));
    out.extend(room.open_channel(T0, [0x4e; 32]));
    out.extend(room.send_message(r#"{"type":"Job","name":"cut"}"#, false));
    assert!(!channel_bytes(&out), "the rollback is refused: {out:?}");
    assert!(
        out.contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{out:?}"
    );
}

#[test]
fn m1_a_reopen_after_the_rotation_emits_the_post_rotation_heads() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    net.act(ac, |r| r.move_connector(keys(3).identity(), None, [8; 24]));
    net.connector(3);
    // The channel to the rotated connector, ended and opened again on the same room (the page's
    // reopen after Rotate credentials): the relay never serves this device its own entries.
    net.app_events.clear();
    net.act(ac, |r| r.open_channel(T0, [0x50; 32]));
    assert!(net.room(ac).channel_ready());
    net.act(ac, MachineRoom::close_channel);
    assert!(!net.room(ac).has_channel());
    net.app_events.clear();
    net.act(ac, |r| r.open_channel(T0, [0x51; 32]));
    assert!(net.room(ac).channel_ready());
    let full = net.room(ac).heads_hex();
    let emitted: Vec<Vec<String>> = net
        .app_events
        .iter()
        .filter_map(|e| match e {
            RoomEvent::Heads(h) => Some(h.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        emitted,
        vec![full],
        "the reopen emits the post-rotation heads"
    );
}

/// The events of the app for one frame of the relay.
fn app_gets(net: &mut Net, c: ConnectionId, frame: &RelayFrame) -> Vec<RoomEvent> {
    let out = net.room(c).receive(&frame.encode(), T0);
    out.into_iter()
        .filter(|e| !matches!(e, RoomEvent::Send(_)))
        .collect()
}

#[test]
fn m1_a_keepalive_pong_between_the_move_and_the_ack_stores_no_heads() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    let out = net
        .room(ac)
        .move_connector(keys(3).identity(), None, [8; 24]);
    // The record push is the last frame the move sends.
    let last = out
        .iter()
        .rev()
        .find_map(|e| match e {
            RoomEvent::Send(b) => ClientFrame::decode(b).ok(),
            _ => None,
        })
        .expect("a frame");
    assert!(
        matches!(last, ClientFrame::Push { client_id: 2, .. }),
        "{last:?}"
    );
    assert_eq!(app_gets(&mut net, ac, &RelayFrame::Pong), Vec::new());
    let acked = app_gets(
        &mut net,
        ac,
        &RelayFrame::Ack {
            client_id: 2,
            seq: 3,
        },
    );
    assert_eq!(acked, vec![RoomEvent::Heads(net.room(ac).heads_hex())]);
}

#[test]
fn m1_a_refused_record_push_stores_no_heads() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    let _ = net
        .room(ac)
        .move_connector(keys(3).identity(), None, [8; 24]);
    let nack = RelayFrame::Nack {
        client_id: 2,
        reason: curvyo_sync_core::NackReason::Store,
    };
    assert_eq!(app_gets(&mut net, ac, &nack), Vec::new());
    assert_eq!(
        app_gets(
            &mut net,
            ac,
            &RelayFrame::Ack {
                client_id: 2,
                seq: 3
            }
        ),
        Vec::new()
    );
}

/// The page's pin of `room` from a copy of the devices list: the entry's genesis and the union of
/// every group device's carried heads.
fn carried_pin(list: &DevicesList, genesis: Option<EntryHash>) -> RoomPin {
    RoomPin {
        genesis,
        heads: list
            .machine_heads(&ROOM)
            .into_iter()
            .map(EntryHash)
            .collect(),
    }
}

/// What the relay serves any device before a rotation (kept for a hostile replay).
fn frames_before_rotation(net: &mut Net) -> Vec<Vec<u8>> {
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        net.pin(),
        net.now,
    );
    let probe = net.app(room, out);
    let frames = net
        .delivered
        .iter()
        .filter(|(c, bytes)| {
            *c == probe
                && matches!(
                    RelayFrame::decode(bytes),
                    Ok(RelayFrame::Keyring { .. } | RelayFrame::Record { .. })
                )
        })
        .map(|(_, b)| b.clone())
        .collect();
    net.parties.remove(&probe);
    frames
}

#[test]
fn m1_carried_heads_refuse_an_older_list_on_a_new_device() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    let old_frames = frames_before_rotation(&mut net);

    // The rotating device writes the heads of its switch-over into its own slot of the list.
    net.app_events.clear();
    net.act(ac, |r| r.move_connector(keys(3).identity(), None, [8; 24]));
    let heads: Vec<[u8; 32]> = reported_heads(&net).into_iter().map(|h| h.0).collect();
    let mine = DevicesList::new(1);
    assert!(
        mine.set_machine_heads(ROOM, keys(1).identity().member.0, &heads)
            .unwrap()
    );

    // A new device of the group (no localStorage, only the synced list) starts from the union.
    let theirs = DevicesList::from_snapshot(2, &mine.snapshot().unwrap()).unwrap();
    let pin = carried_pin(&theirs, net.genesis);
    assert_ne!(pin.heads, Vec::new());
    let (mut room, mut out) = hostile(pin, &old_frames);
    out.extend(room.open_channel(T0, [0x52; 32]));
    out.extend(room.send_message(r#"{"type":"Job","name":"cut"}"#, false));
    assert!(!channel_bytes(&out), "the older list is refused: {out:?}");
    assert!(
        out.contains(&RoomEvent::ChannelEnded(ChannelEndWord::NotVerified)),
        "{out:?}"
    );
    assert!(
        !out.iter().any(|e| matches!(e, RoomEvent::Heads(_))),
        "no Heads event, so no slot moves back: {out:?}"
    );

    // Control: with no slot in its copy the same device checks only the genesis and takes it.
    let empty = DevicesList::new(3);
    let (mut fooled, _) = hostile(carried_pin(&empty, net.genesis), &old_frames);
    assert!(channel_opens(&fooled.open_channel(T0, [0x53; 32])));
}

#[test]
fn m1_the_rotating_device_carries_the_post_rotation_heads_after_a_reopen() {
    let (mut net, ac) = enrolled();
    net.connector(2);
    let old_frames = frames_before_rotation(&mut net);
    net.app_events.clear();
    net.act(ac, |r| r.move_connector(keys(3).identity(), None, [8; 24]));
    net.connector(3);
    let list = DevicesList::new(1);
    let own = keys(1).identity().member.0;
    let heads: Vec<[u8; 32]> = reported_heads(&net).into_iter().map(|h| h.0).collect();
    assert!(list.set_machine_heads(ROOM, own, &heads).unwrap());

    // The page's reopen (a fresh session of the same device, the relay serves it its own
    // entries now) starts from the carried heads, verifies and reports the same heads again.
    let (room, out) = MachineRoom::start(
        keys(1),
        RoomId(ROOM),
        URL,
        "Marc's laptop",
        carried_pin(&list, net.genesis),
        net.now,
    );
    let reopened = net.app(room, out);
    net.app_events.clear();
    net.act(reopened, |r| r.open_channel(T0, [0x54; 32]));
    assert!(net.room(reopened).channel_ready());
    let again: Vec<[u8; 32]> = reported_heads(&net).into_iter().map(|h| h.0).collect();
    assert_eq!(
        again, heads,
        "the reopen verifies against its carried heads"
    );
    assert!(
        !list.set_machine_heads(ROOM, own, &again).unwrap(),
        "the slot holds the same set, so nothing is written"
    );

    // And a hostile relay's pre-rotation list is refused at the next start.
    let (mut room, mut out) = hostile(carried_pin(&list, net.genesis), &old_frames);
    out.extend(room.open_channel(T0, [0x55; 32]));
    assert!(!channel_bytes(&out), "the rollback is refused: {out:?}");
}
