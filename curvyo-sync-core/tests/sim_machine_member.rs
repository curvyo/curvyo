//! The connector's member session in its machine room over the real relay state machine
//! (yccg-cloud adrs.md §d.2.5, plan D2b.2; criteria 73 connector rule, 84, 88, 115 J7): admission
//! with `Serving`, the opener's key and role from the connector's own replay, the handshake and
//! place limits with the last place kept for an admin, a removed member's channels ended, the
//! keepalive and the dead link, all with the time passed in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap, Role};
use curvyo_crypto_core::noise::Prologue;
use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::{EpochKey, IdentityKeys, MemberId, wrap_epoch_key};
use curvyo_sync_core::channel::{ChannelEnd, ChannelEvent};
use curvyo_sync_core::machine_member::{
    CHANNELS_MAX, CHANNELS_PENDING, MEMBER_ADMISSION_MS, MEMBER_DEAD_MS, MEMBER_PING_MS,
    MachineMember, MemberKeyring, MemberOutput,
};
use curvyo_sync_core::{
    ChannelReason, ClientFrame, ConnectionId, MemoryStore, Millis, PROTOCOL_MACHINE, Relay,
    RelayFrame, RelayOutput,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const URL: &str = "wss://cloud.example.org";
/// The connector.
const K: u8 = 2;
/// The owner's app (an admin of the machine room).
const OWNER: u8 = 1;

fn genesis() -> Entry {
    let key = EpochKey::from_bytes([0x41; 32]);
    let admins = vec![device(OWNER).identity(), device(K).identity()];
    let epoch0_wraps = admins
        .iter()
        .map(|me| RecipientWrap {
            member: me.member,
            wrap: wrap_epoch_key(&key, 0, ROOM.document_id(), me, [7; 32]).unwrap(),
        })
        .collect();
    Entry::sign(
        Vec::new(),
        &device(OWNER),
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins,
            epoch0_wraps,
        },
    )
    .unwrap()
}

struct App {
    conn: ConnectionId,
    number: u32,
    end: Option<ChannelEnd>,
    got: Vec<ChannelEvent>,
}

struct Sim {
    relay: Relay,
    store: MemoryStore,
    connector: ConnectionId,
    member: MachineMember,
    /// What the connector's session produced (its bytes for the relay left out), in order.
    at_connector: Vec<MemberOutput>,
    /// What the relay sent each other connection and nobody read yet.
    inbox: BTreeMap<ConnectionId, Vec<RelayFrame>>,
    heads: Vec<curvyo_crypto_core::keyring::EntryHash>,
    entropy: u8,
    now: Millis,
}

impl Sim {
    /// Carries the relay's outputs: the connector's frames into its session and its bytes back
    /// into the relay, everyone else's into their inbox.
    fn pump(&mut self, out: Vec<RelayOutput>) {
        let mut queue: VecDeque<RelayOutput> = out.into();
        while let Some(output) = queue.pop_front() {
            let RelayOutput::Send { connection, frame } = output else {
                continue;
            };
            if connection == self.connector {
                self.entropy = self.entropy.wrapping_add(1);
                let produced = self
                    .member
                    .receive(&frame.encode(), self.now, [self.entropy; 32]);
                queue.extend(self.connector_out(produced));
            } else {
                self.inbox.entry(connection).or_default().push(frame);
            }
        }
    }

    /// The connector's outputs: its bytes go to the relay, the rest is recorded.
    fn connector_out(&mut self, produced: Vec<MemberOutput>) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        for output in produced {
            match output {
                MemberOutput::Send(bytes) => out.extend(self.store.settle(self.relay.receive(
                    self.connector,
                    &bytes,
                    self.now,
                    [9; 32],
                ))),
                other => self.at_connector.push(other),
            }
        }
        out
    }

    fn connector_does(&mut self, produced: Vec<MemberOutput>) {
        let out = self.connector_out(produced);
        self.pump(out);
    }

    fn from(&mut self, conn: ConnectionId, frame: &ClientFrame) {
        let out = self
            .store
            .settle(self.relay.receive(conn, &frame.encode(), self.now, [9; 32]));
        self.pump(out);
    }

    fn take(&mut self, conn: ConnectionId) -> Vec<RelayFrame> {
        self.inbox.remove(&conn).unwrap_or_default()
    }

    fn enter(&mut self, who: &IdentityKeys) -> ConnectionId {
        let conn = self.relay.connect();
        self.from(
            conn,
            &ClientFrame::Hello {
                protocol: PROTOCOL_MACHINE,
                room: ROOM,
                since_seq: 0,
                identity: who.identity().member,
            },
        );
        let Some(RelayFrame::Challenge { nonce }) = self.take(conn).first().cloned() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&ROOM.0);
        message.extend_from_slice(&nonce);
        self.from(
            conn,
            &ClientFrame::Proof {
                signature: who.sign(&message),
            },
        );
        self.take(conn);
        conn
    }

    /// The machine room founded by the owner's app; the connector admitted with `Serving`.
    fn new() -> Self {
        Self::with_ring(MemberKeyring::default())
    }

    /// [`Self::new`] with the connector holding `ring` from its `keyring.bin`.
    fn with_ring(ring: MemberKeyring) -> Self {
        let (member, hello) = MachineMember::start_with(device(K), ROOM, URL, ring, NOW);
        let mut sim = Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            connector: ConnectionId(u64::MAX),
            member,
            at_connector: Vec::new(),
            inbox: BTreeMap::new(),
            heads: Vec::new(),
            entropy: 0,
            now: NOW,
        };
        let founder = sim.enter(&device(OWNER));
        let g = genesis();
        sim.heads = vec![g.try_hash().unwrap()];
        sim.from(
            founder,
            &ClientFrame::Keyring {
                entry: g.encode().unwrap(),
            },
        );
        sim.relay.disconnect(founder);
        sim.inbox.clear();
        sim.connector = sim.relay.connect();
        sim.connector_does(hello);
        sim
    }

    /// The owner writes `payload` into the keyring on its connection `admin`.
    fn write(&mut self, admin: ConnectionId, payload: Payload) {
        let entry = Entry::sign(self.heads.clone(), &device(OWNER), payload).unwrap();
        self.heads = vec![entry.try_hash().unwrap()];
        self.from(
            admin,
            &ClientFrame::Keyring {
                entry: entry.encode().unwrap(),
            },
        );
        self.take(admin);
    }

    fn add(&mut self, admin: ConnectionId, who: u8, role: Role) {
        self.write(
            admin,
            Payload::AddMember {
                identity: device(who).identity(),
                role,
                wraps: Vec::new(),
            },
        );
    }

    /// App `who` opens channel `number` on its connection `conn` and reads what comes back.
    fn open(&mut self, conn: ConnectionId, who: u8, number: u32) -> App {
        let (end, first) = ChannelEnd::initiate(
            &device(who),
            &device(K).identity(),
            &Prologue::new(&ROOM.document_id(), URL),
            [who; 32],
            self.now,
        )
        .unwrap();
        let mut app = App {
            conn,
            number,
            end: Some(end),
            got: Vec::new(),
        };
        self.from(
            conn,
            &ClientFrame::ChannelOpen {
                channel: number,
                target: device(K).identity().member,
                handshake: first,
            },
        );
        self.app_reads(&mut app);
        app
    }

    /// `app` handles everything the relay sent it, sending what its channel answers, until
    /// nothing is left.
    fn app_reads(&mut self, app: &mut App) {
        loop {
            let frames = self.take(app.conn);
            if frames.is_empty() {
                return;
            }
            for frame in frames {
                match frame {
                    RelayFrame::ChannelData { bytes, .. } => {
                        let Some(end) = app.end.as_mut() else {
                            continue;
                        };
                        let events = end.receive(&bytes, self.now);
                        for event in events {
                            match event {
                                ChannelEvent::Send(message) => self.from(
                                    app.conn,
                                    &ClientFrame::ChannelMsg {
                                        channel: app.number,
                                        bytes: message,
                                    },
                                ),
                                other => app.got.push(other),
                            }
                        }
                    }
                    RelayFrame::ChannelEnded { reason, .. } => {
                        app.end = None;
                        app.got
                            .push(ChannelEvent::Frame(format!("ended {reason:?}")));
                    }
                    _ => {}
                }
            }
        }
    }

    fn app_sends(&mut self, app: &mut App, text: &str, priority: bool) {
        let end = app.end.as_mut().unwrap();
        let messages = if priority {
            end.send_priority(text).unwrap()
        } else {
            end.send(text).unwrap()
        };
        for message in messages {
            self.from(
                app.conn,
                &ClientFrame::ChannelMsg {
                    channel: app.number,
                    bytes: message,
                },
            );
        }
    }

    fn ready(&self) -> Vec<(u32, MemberId, Role)> {
        self.at_connector
            .iter()
            .filter_map(|o| match o {
                MemberOutput::ChannelReady {
                    channel,
                    identity,
                    role,
                } => Some((*channel, identity.member, *role)),
                _ => None,
            })
            .collect()
    }

    fn refused(&self) -> Vec<&'static str> {
        self.at_connector
            .iter()
            .filter_map(|o| match o {
                MemberOutput::ChannelRefused { reason, .. } => Some(*reason),
                _ => None,
            })
            .collect()
    }

    fn frames(&self) -> Vec<(bool, String)> {
        self.at_connector
            .iter()
            .filter_map(|o| match o {
                MemberOutput::Frame { text, .. } => Some((false, text.clone())),
                MemberOutput::Priority { text, .. } => Some((true, text.clone())),
                _ => None,
            })
            .collect()
    }
}

/// Plan D2b.2: the connector is admitted with protocol 6 and marks its room `Serving`; the
/// owner's app opens a channel, which is ready at both ends with the role from the connector's
/// own replay; frames pass both ways, a priority frame before the queued ones.
#[test]
fn an_owner_opens_a_channel_and_frames_pass_both_ways() {
    let mut sim = Sim::new();
    assert!(sim.member.is_admitted());
    assert!(sim.at_connector.contains(&MemberOutput::Admitted));
    let owner = sim.enter(&device(OWNER));
    let mut app = sim.open(owner, OWNER, 5);
    assert!(app.got.contains(&ChannelEvent::Ready));
    let ready = sim.ready();
    assert_eq!(ready.len(), 1);
    let (channel, member, role) = ready[0];
    assert_eq!(
        (member, role),
        (device(OWNER).identity().member, Role::Admin)
    );
    sim.app_sends(&mut app, "{\"type\":\"GetStatus\"}", false);
    sim.app_sends(&mut app, "{\"type\":\"Stop\"}", true);
    assert_eq!(
        sim.frames(),
        vec![
            (false, "{\"type\":\"GetStatus\"}".to_owned()),
            (true, "{\"type\":\"Stop\"}".to_owned())
        ]
    );
    let produced = sim.member.send(channel, "{\"type\":\"Status\"}");
    sim.connector_does(produced);
    sim.app_reads(&mut app);
    assert!(
        app.got
            .contains(&ChannelEvent::Frame("{\"type\":\"Status\"}".into()))
    );
}

/// Criterion 73 (the connector's rule, ADR m3wr decision 4): a `ChannelIncoming` from an
/// identity the connector's replay does not list is closed `protocol` and logged
/// `not-a-member`, whatever the relay says; a member's role comes from the same replay.
#[test]
fn an_opener_the_replay_does_not_list_is_refused_and_a_member_is_a_member() {
    let mut sim = Sim::new();
    let stranger = device(9).identity().member;
    let out = sim.member.receive(
        &RelayFrame::ChannelIncoming {
            channel: 40,
            from: stranger,
            handshake: vec![1; 49],
        }
        .encode(),
        NOW,
        [3; 32],
    );
    assert_eq!(
        out,
        vec![
            MemberOutput::Send(
                ClientFrame::ChannelClose {
                    channel: 40,
                    reason: ChannelReason::Protocol
                }
                .encode()
            ),
            MemberOutput::ChannelRefused {
                member: stranger,
                reason: "not-a-member"
            }
        ]
    );
    let owner = sim.enter(&device(OWNER));
    sim.add(owner, 3, Role::Member);
    let tablet = sim.enter(&device(3));
    sim.open(tablet, 3, 1);
    assert_eq!(sim.ready()[0].2, Role::Member);
}

/// Plan D2b.2, ADR m3wr J7 (criterion 115): at most `CHANNELS_PENDING` channels wait in their
/// handshake; of `CHANNELS_MAX` authenticated channels the last is an admin's: a member's
/// eighth is refused `limit`, an owner's is ready.
#[test]
fn the_last_place_is_kept_for_an_owner_and_handshakes_are_limited() {
    let mut sim = Sim::new();
    let owner = sim.enter(&device(OWNER));
    sim.add(owner, 3, Role::Member);
    let tablet = sim.enter(&device(3));
    let mut apps = Vec::new();
    for number in 0..u32::try_from(CHANNELS_MAX - 1).unwrap() {
        apps.push(sim.open(tablet, 3, number + 1));
    }
    assert_eq!(sim.member.ready_channels(), CHANNELS_MAX - 1);
    let refused = sim.open(tablet, 3, 50);
    assert!(refused.end.is_none(), "{:?}", refused.got);
    assert_eq!(sim.refused(), vec!["limit"]);
    sim.open(owner, OWNER, 51);
    assert_eq!(sim.member.ready_channels(), CHANNELS_MAX);
    assert_eq!(sim.ready().last().unwrap().2, Role::Admin);

    // Handshakes: the connector holds at most four that never finish.
    let mut fresh = Sim::new();
    let owner = fresh.enter(&device(OWNER));
    for number in 0..u32::try_from(CHANNELS_PENDING + 1).unwrap() {
        let (_, first) = ChannelEnd::initiate(
            &device(OWNER),
            &device(K).identity(),
            &Prologue::new(&ROOM.document_id(), URL),
            [7; 32],
            NOW,
        )
        .unwrap();
        fresh.from(
            owner,
            &ClientFrame::ChannelOpen {
                channel: number + 1,
                target: device(K).identity().member,
                handshake: first,
            },
        );
    }
    assert_eq!(fresh.refused(), vec!["limit"]);
}

/// Criterion 74's connector half: a member the relay's keyring no longer lists loses its
/// channel at once (`ChannelEnded` at the connector, the app's channel closed).
#[test]
fn a_removed_member_loses_its_channel_at_once() {
    let mut sim = Sim::new();
    let owner = sim.enter(&device(OWNER));
    sim.add(owner, 3, Role::Member);
    let tablet = sim.enter(&device(3));
    let mut app = sim.open(tablet, 3, 1);
    let (channel, ..) = sim.ready()[0];
    sim.write(
        owner,
        Payload::RemoveMember {
            member: device(3).identity().member,
        },
    );
    assert!(
        sim.at_connector
            .contains(&MemberOutput::ChannelEnded { channel })
    );
    assert_eq!(sim.member.ready_channels(), 0);
    sim.app_reads(&mut app);
}

/// The keepalive from the connector's side (criterion 84): a ping every 20 s, a link silent for
/// 50 s is dead; a relay that neither admits nor refuses within 10 s is given up.
#[test]
fn pings_go_out_every_20_s_and_a_silent_link_is_dead_after_50_s() {
    let mut sim = Sim::new();
    assert_eq!(sim.member.tick(NOW.plus(MEMBER_PING_MS - 1)), vec![]);
    assert_eq!(
        sim.member.tick(NOW.plus(MEMBER_PING_MS)),
        vec![MemberOutput::Send(ClientFrame::Ping.encode())]
    );
    assert_eq!(
        sim.member.tick(NOW.plus(MEMBER_DEAD_MS)),
        vec![MemberOutput::Dead]
    );
    assert!(sim.member.is_over());

    let (mut silent, _) = MachineMember::start(device(K), ROOM, URL, NOW);
    assert_eq!(silent.tick(NOW.plus(MEMBER_ADMISSION_MS - 1)), vec![]);
    assert_eq!(
        silent.tick(NOW.plus(MEMBER_ADMISSION_MS)),
        vec![MemberOutput::NotAdmitted]
    );
}

fn persisted(outputs: &[MemberOutput]) -> usize {
    outputs
        .iter()
        .map(|o| match o {
            MemberOutput::Persist(entries) => entries.len(),
            _ => 0,
        })
        .sum()
}

/// Criterion 75 (task D2c.3): the entries the relay serves are persisted once, at `Welcome`,
/// before the connector takes a channel; a later entry is persisted when it arrives; the heads
/// are the room's.
#[test]
fn the_served_keyring_is_persisted_at_welcome_and_extended_live() {
    let mut sim = Sim::new();
    let admitted = sim
        .at_connector
        .iter()
        .position(|o| *o == MemberOutput::Admitted)
        .unwrap();
    assert_eq!(
        persisted(&sim.at_connector[..admitted]),
        1,
        "the genesis, before Admitted"
    );
    let admin = sim.enter(&device(OWNER));
    sim.at_connector.clear();
    sim.add(admin, 3, Role::Member);
    assert_eq!(persisted(&sim.at_connector), 1);
    assert_eq!(sim.member.keyring().heads(), sim.heads);
    assert!(sim.member.keyring().holds(&sim.heads));
    assert!(
        !sim.member
            .keyring()
            .holds(&[curvyo_crypto_core::keyring::EntryHash([1; 32])])
    );
}

/// Criterion 75: a cloud that serves an older keyring than `keyring.bin` holds (here: without the
/// member added last) is a rollback: the connection is over and no channel is taken.
#[test]
fn an_older_keyring_than_the_stored_one_is_a_rollback() {
    let mut sim = Sim::new();
    let admin = sim.enter(&device(OWNER));
    sim.add(admin, 3, Role::Member);
    let stored: Vec<Entry> = sim
        .member
        .keyring()
        .keyring()
        .unwrap()
        .accepted_entries()
        .into_iter()
        .cloned()
        .collect();
    // A cloud that knows only the genesis.
    let older = Sim::with_ring(MemberKeyring::from_stored(stored));
    assert!(
        older.at_connector.contains(&MemberOutput::Rollback),
        "{:?}",
        older.at_connector
    );
    assert!(!older.at_connector.contains(&MemberOutput::Admitted));
    assert!(older.member.is_over());
}

/// Criteria 74 and 75 (withholding cloud): a removal an owner hands the connector itself
/// (`KeyringEntries`, on the LAN or another channel) takes effect at once: the removed member's
/// channel ends and it is named for its LAN pairing; an entry that is not valid is refused whole.
#[test]
fn a_removal_handed_over_by_an_owner_ends_the_members_channel_at_once() {
    let mut sim = Sim::new();
    let admin = sim.enter(&device(OWNER));
    sim.add(admin, 3, Role::Member);
    let tablet_conn = sim.enter(&device(3));
    let mut tablet = sim.open(tablet_conn, 3, 1);
    sim.app_reads(&mut tablet);
    assert_eq!(sim.ready().len(), 1);
    // The owner signs the removal; the cloud never forwards it.
    let removal = Entry::sign(
        sim.heads.clone(),
        &device(OWNER),
        Payload::RemoveMember {
            member: device(3).identity().member,
        },
    )
    .unwrap();
    let forged = Entry::sign(
        sim.heads.clone(),
        &device(3),
        Payload::RemoveMember {
            member: device(OWNER).identity().member,
        },
    )
    .unwrap();
    assert!(
        sim.member.learn(&[forged.encode().unwrap()]).is_err(),
        "a member removes no admin"
    );
    assert!(sim.member.learn(&[vec![1, 2, 3]]).is_err());
    sim.at_connector.clear();
    let out = sim.member.learn(&[removal.encode().unwrap()]).unwrap();
    assert!(out.contains(&MemberOutput::Removed(device(3).identity().member)));
    assert_eq!(persisted(&out), 1);
    assert!(
        out.iter()
            .any(|o| matches!(o, MemberOutput::ChannelEnded { .. })),
        "{out:?}"
    );
    sim.connector_does(out);
    sim.app_reads(&mut tablet);
    let _again = sim.open(tablet_conn, 3, 2);
    assert!(sim.refused().contains(&"not-a-member"));
}

/// Criterion 80 (cloud half, task D2c.5): while a rotation waits only an admin's channel is
/// taken, and a member's open channel ends.
#[test]
fn while_a_rotation_waits_only_an_admin_opens_a_channel() {
    let mut sim = Sim::new();
    let admin = sim.enter(&device(OWNER));
    sim.add(admin, 3, Role::Member);
    let tablet_conn = sim.enter(&device(3));
    let mut tablet = sim.open(tablet_conn, 3, 1);
    sim.app_reads(&mut tablet);
    let out = sim.member.set_admins_only(true);
    assert!(
        out.iter()
            .any(|o| matches!(o, MemberOutput::ChannelEnded { .. }))
    );
    sim.connector_does(out);
    sim.app_reads(&mut tablet);
    let mut again = sim.open(tablet_conn, 3, 2);
    sim.app_reads(&mut again);
    assert!(sim.refused().contains(&"rotation"), "{:?}", sim.ready());
    let mut owner = sim.open(admin, OWNER, 3);
    sim.app_reads(&mut owner);
    assert!(
        sim.ready()
            .iter()
            .any(|(_, m, r)| *m == device(OWNER).identity().member && *r == Role::Admin)
    );
}

/// Plan D2c.4, criterion 77: before it moves to another owner the connector writes its own
/// removal into the machine room; the relay takes it, refuses the connector `removed` and the
/// session ends with `Left`; the owner's connection sees the entry. Before the admission there
/// is nothing to leave.
#[test]
fn the_connector_leaves_its_room_by_its_own_removal() {
    let (mut fresh, _) = MachineMember::start(device(K), ROOM, URL, NOW);
    assert!(fresh.leave().is_none(), "not admitted yet");
    let mut sim = Sim::new();
    assert!(sim.member.is_admitted());
    let owner = sim.enter(&device(OWNER));
    sim.take(owner);
    let leave = sim.member.leave().expect("admitted");
    sim.connector_does(leave);
    assert!(sim.at_connector.contains(&MemberOutput::Left));
    assert!(sim.member.is_over());
    let seen = sim.take(owner);
    assert!(
        seen.iter()
            .any(|f| matches!(f, RelayFrame::Keyring { entry }
            if matches!(Entry::decode(entry).unwrap().payload,
                Payload::RemoveMember { member } if member == device(K).identity().member))),
        "{seen:?}"
    );
    assert!(
        !sim.relay
            .room(&ROOM)
            .unwrap()
            .online()
            .contains(&device(K).identity().member)
    );
}

/// Review S2 (2026-12-24): a keyring pinned to the enrolment's genesis takes no other root: a
/// relay that serves another genesis is a mismatch before anything is persisted or applied, and
/// an app's hand-over of a foreign genesis is refused; pinned to the room's own genesis the
/// connector is admitted as before.
#[test]
fn s2_a_pinned_keyring_takes_no_other_root() {
    let foreign = curvyo_crypto_core::keyring::EntryHash([0x5a; 32]);
    let other = Sim::with_ring(MemberKeyring::default().pinned(foreign));
    assert!(
        other.at_connector.contains(&MemberOutput::Mismatch),
        "{:?}",
        other.at_connector
    );
    assert!(!other.at_connector.contains(&MemberOutput::Admitted));
    assert_eq!(persisted(&other.at_connector), 0, "nothing of it is stored");
    assert!(other.member.is_over());

    let mut own = Sim::with_ring(MemberKeyring::default().pinned(genesis().try_hash().unwrap()));
    assert!(own.at_connector.contains(&MemberOutput::Admitted));
    let stranger_root = Entry::sign(
        Vec::new(),
        &device(9),
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins: vec![device(9).identity()],
            epoch0_wraps: vec![RecipientWrap {
                member: device(9).identity().member,
                wrap: wrap_epoch_key(
                    &EpochKey::from_bytes([3; 32]),
                    0,
                    ROOM.document_id(),
                    &device(9).identity(),
                    [5; 32],
                )
                .unwrap(),
            }],
        },
    )
    .unwrap();
    assert!(
        own.member
            .learn(&[stranger_root.encode().unwrap()])
            .is_err()
    );
}

/// Review S3 (2026-12-24): an admin whom the keyring demotes to member loses its open channel at
/// once (it was opened with owner rights); the app opens again as a member.
#[test]
fn s3_a_demoted_admin_loses_its_channel() {
    let mut sim = Sim::new();
    let owner = sim.enter(&device(OWNER));
    sim.add(owner, 3, Role::Admin);
    let tablet = sim.enter(&device(3));
    let mut app = sim.open(tablet, 3, 1);
    let (channel, _, role) = sim.ready()[0];
    assert_eq!(role, Role::Admin);
    sim.write(
        owner,
        Payload::SetRole {
            member: device(3).identity().member,
            role: Role::Member,
        },
    );
    assert!(
        sim.at_connector
            .contains(&MemberOutput::ChannelEnded { channel }),
        "{:?}",
        sim.at_connector
    );
    sim.app_reads(&mut app);
    sim.open(tablet, 3, 2);
    assert_eq!(sim.ready().last().unwrap().2, Role::Member);
}
