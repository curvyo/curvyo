//! The relay's login rule at the frame level (plan task B2.1, ADR zway and k68q notes
//! 2026-12-14, criteria 21, 29, 30, 34, 41): tickets, the `Hello` and `Proof` checks in their
//! order, a genesis needing an owner, `Link`, the grace, the owner's quota and `set_gate`. One
//! test per rule, the gate built by hand. The signed bytes of `Link` are spelled out here.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{
    EnvelopeKind, EpochKey, IdentityKeys, InviteKey, Sealing, seal, wrap_epoch_key,
};
use curvyo_sync_core::{
    Bytes, ClientFrame, ConnectionId, FAILED_PROOFS, Gate, LimitConfig, Limits, LinkKind,
    LinkOutcome, Login, MemoryStore, Millis, Owner, PROTOCOL_VERSION, RecordKind, RefusalReason,
    Relay, RelayFrame, RelayOutput, RoomId, RoomLink, Source, StoreOp, TicketBytes,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const GRACE_END: Millis = Millis(NOW.0 + 10_000);
const AFTER_GRACE: Millis = Millis(NOW.0 + 20_000);
const A: Owner = Owner([0xa0; 16]);
const B: Owner = Owner([0xb0; 16]);
const OTHER: RoomId = RoomId([0xd1; 16]);
const THIRD: RoomId = RoomId([0xd2; 16]);

fn open_for(owners: &[Owner]) -> Gate {
    Gate {
        login: Login::Open,
        enabled: owners.iter().copied().collect(),
        ..Gate::default()
    }
}

fn required_for(owners: &[Owner]) -> Gate {
    Gate {
        login: Login::Required {
            grace_end: GRACE_END,
        },
        enabled: owners.iter().copied().collect(),
        ..Gate::default()
    }
}

struct Rig {
    relay: Relay,
    store: MemoryStore,
    nonces: BTreeMap<ConnectionId, [u8; 32]>,
    counter: u8,
}

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

fn genesis(admin: &IdentityKeys, room: RoomId) -> Entry {
    let me = admin.identity();
    Entry::sign(
        Vec::new(),
        admin,
        Payload::Genesis {
            document_id: room.document_id(),
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key(), 0, room.document_id(), &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
}

fn update(room: RoomId, len: usize) -> Vec<u8> {
    let key = key();
    seal(
        &Sealing {
            kind: EnvelopeKind::Update,
            epoch: 0,
            key: &key,
            document_id: room.document_id(),
            sender_peer: 1,
            signer: None,
        },
        [3; 24],
        &vec![7; len],
    )
    .unwrap()
}

fn sends(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

/// What `to` is told besides who joined and left the room.
fn words(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    let mut frames = sends(out, to);
    frames.retain(|f| !matches!(f, RelayFrame::Peer { .. }));
    frames
}

fn stores(out: &[RelayOutput]) -> Vec<StoreOp> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Store(op) => Some(op.clone()),
            _ => None,
        })
        .collect()
}

fn closed(out: &[RelayOutput], conn: ConnectionId) -> bool {
    out.contains(&RelayOutput::Close { connection: conn })
}

fn refused(reason: RefusalReason) -> RelayFrame {
    RelayFrame::Refused { reason }
}

/// `"curvyo-link-v1" ‖ room ‖ account ‖ kind ‖ nonce`, spelled out.
fn link_message(room: RoomId, account: Owner, kind: u8, nonce: &[u8; 32]) -> Vec<u8> {
    let mut message = b"curvyo-link-v1".to_vec();
    message.extend_from_slice(&room.0);
    message.extend_from_slice(&account.0);
    message.push(kind);
    message.extend_from_slice(nonce);
    message
}

impl Rig {
    fn new(gate: Gate) -> Self {
        Self {
            relay: Relay::restore_index(Vec::new()).unwrap().with_gate(gate),
            store: MemoryStore::new(),
            nonces: BTreeMap::new(),
            counter: 0,
        }
    }

    fn at(&mut self, conn: ConnectionId, frame: &ClientFrame, now: Millis) -> Vec<RelayOutput> {
        self.counter += 1;
        let out = self
            .relay
            .receive(conn, &frame.encode(), now, [self.counter; 32]);
        self.store.settle(out)
    }

    /// A connection that presented a ticket of `owner`, as the hub tells the relay.
    fn connect(&mut self, owner: Option<Owner>) -> ConnectionId {
        let conn = self.relay.connect();
        if owner.is_some() {
            let out = self.relay.ticket(conn, owner, NOW);
            assert!(out.is_empty(), "a good ticket says nothing");
        }
        conn
    }

    /// `Hello` and `Proof` of `who` under `protocol`; the proof's outputs.
    fn handshake(
        &mut self,
        conn: ConnectionId,
        who: &IdentityKeys,
        room: RoomId,
        protocol: u16,
        now: Millis,
    ) -> Vec<RelayOutput> {
        let out = self.at(
            conn,
            &ClientFrame::Hello {
                protocol,
                room,
                since_seq: 0,
                identity: who.identity().member,
            },
            now,
        );
        let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
            return out;
        };
        self.nonces.insert(conn, nonce);
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        self.at(
            conn,
            &ClientFrame::Proof {
                signature: who.sign(&message),
            },
            now,
        )
    }

    /// A new connection of `who` to `room` with `owner`'s ticket, proven and, when the room is
    /// new, created with its genesis. Returns the connection and the last outputs.
    fn enter(
        &mut self,
        owner: Option<Owner>,
        who: u8,
        room: RoomId,
        now: Millis,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let conn = self.connect(owner);
        let out = self.handshake(conn, &device(who), room, PROTOCOL_VERSION, now);
        if !sends(&out, conn).is_empty() {
            return (conn, out);
        }
        let entry = genesis(&device(who), room).encode().unwrap();
        let out = self.at(conn, &ClientFrame::Keyring { entry }, now);
        (conn, out)
    }

    /// A connection that names `group` as its device group (no ticket).
    fn connect_named(&mut self, group: RoomId) -> ConnectionId {
        let conn = self.relay.connect();
        let out = self.at(conn, &ClientFrame::DeviceGroup { room: group }, NOW);
        assert_eq!(sends(&out, conn), vec![], "a named group says nothing");
        conn
    }

    /// Like `enter`, for a device without a ticket that names its device group `group`.
    fn enter_named(
        &mut self,
        who: u8,
        room: RoomId,
        group: RoomId,
        now: Millis,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let conn = self.connect_named(group);
        let out = self.handshake(conn, &device(who), room, PROTOCOL_VERSION, now);
        if !sends(&out, conn).is_empty() {
            return (conn, out);
        }
        let entry = genesis(&device(who), room).encode().unwrap();
        let out = self.at(conn, &ClientFrame::Keyring { entry }, now);
        (conn, out)
    }

    /// Device `joiner` becomes a member of `room` by an invite device 1 (the admin, connected as
    /// `admin_conn`) writes: to the relay the keyring then lists it, as after an `AddMember`.
    fn add_member(&mut self, admin_conn: ConnectionId, room: RoomId, joiner: u8) {
        let admin = device(1);
        let g = genesis(&admin, room);
        let invite = InviteKey::from_seed(&[joiner; 32]).unwrap();
        let open = Entry::sign(
            vec![g.try_hash().unwrap()],
            &admin,
            Payload::AddPendingInvite {
                invite_id: invite.invite_id(),
                role: Role::Member,
                expires: NOW.unix_seconds() + 60,
            },
        )
        .unwrap();
        self.at(
            admin_conn,
            &ClientFrame::Keyring {
                entry: open.encode().unwrap(),
            },
            NOW,
        );
        let who = device(joiner);
        let conn = self.relay.connect();
        self.handshake(conn, &who, room, PROTOCOL_VERSION, NOW);
        let claim = Entry::sign(
            vec![open.try_hash().unwrap()],
            &who,
            Payload::ClaimInvite {
                invite_id: invite.invite_id(),
                identity: who.identity(),
                proof: invite.claim_proof(room.document_id(), &who.identity()),
            },
        )
        .unwrap();
        let out = self.at(
            conn,
            &ClientFrame::Keyring {
                entry: claim.encode().unwrap(),
            },
            NOW,
        );
        assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    }

    /// Opens a room created by device `who` with `owner` and returns its admin connection.
    fn room_of(&mut self, owner: Owner, who: u8, room: RoomId) -> ConnectionId {
        let (conn, out) = self.enter(Some(owner), who, room, NOW);
        assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
        conn
    }

    fn link(
        &mut self,
        conn: ConnectionId,
        who: u8,
        room: RoomId,
        account: Owner,
        kind: LinkKind,
    ) -> Vec<RelayOutput> {
        let byte = match kind {
            LinkKind::Group => 1,
            LinkKind::Room => 2,
            LinkKind::Machine => 3,
        };
        let nonce = self.nonces[&conn];
        let signature = device(who).sign(&link_message(room, account, byte, &nonce));
        self.at(conn, &ClientFrame::Link { kind, signature }, NOW)
    }
}

fn link(owner: Owner, group: bool) -> RoomLink {
    RoomLink {
        owner,
        group,
        machine: false,
        old: false,
    }
}

fn done(outcome: LinkOutcome) -> RelayFrame {
    RelayFrame::LinkDone { outcome }
}

/// A ticket the hub could not redeem (unknown, used or expired) is `login-required` and closes;
/// one of an account that may not act is `account-disabled`. Both before any `Hello`.
#[test]
fn a_ticket_that_does_not_redeem_or_whose_owner_may_not_act_is_refused() {
    let mut rig = Rig::new(open_for(&[A]));
    let bad = rig.relay.connect();
    let out = rig.relay.ticket(bad, None, NOW);
    assert_eq!(
        sends(&out, bad),
        vec![refused(RefusalReason::LoginRequired)]
    );
    assert!(closed(&out, bad));
    let disabled = rig.relay.connect();
    let out = rig.relay.ticket(disabled, Some(B), NOW);
    assert_eq!(
        sends(&out, disabled),
        vec![refused(RefusalReason::AccountDisabled)]
    );
    assert!(closed(&out, disabled));
}

/// ADR 17n3 decision 6: a ticket the hub could not redeem counts as a failed proof of its
/// source; enough of them refuse the source's next connection.
#[test]
fn bad_tickets_count_as_failed_proofs_of_the_source() {
    let mut relay = Relay::new()
        .with_limits(Limits::new(LimitConfig::default()))
        .with_gate(open_for(&[A]));
    let source = Source([9; 16]);
    for _ in 0..FAILED_PROOFS {
        let conn = relay.connect_from(source, NOW);
        assert!(!relay.is_refusing(conn));
        relay.ticket(conn, None, NOW);
    }
    let next = relay.connect_from(source, NOW);
    assert!(relay.is_refusing(next), "the source is refused now");
}

/// A `Ticket` is a connection's first frame and at most one: the relay refuses it anywhere
/// else, as a frame of `receive` too (the hub redeems it before the relay routes).
#[test]
fn a_ticket_is_only_ever_the_first_frame() {
    let mut rig = Rig::new(open_for(&[A]));
    let conn = rig.connect(Some(A));
    let out = rig.relay.ticket(conn, Some(A), NOW);
    assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Protocol)]);
    let late = rig.relay.connect();
    rig.handshake(late, &device(1), ROOM, PROTOCOL_VERSION, NOW);
    let out = rig.relay.ticket(late, Some(A), NOW);
    assert_eq!(sends(&out, late), vec![refused(RefusalReason::Protocol)]);
    let stray = rig.relay.connect();
    let out = rig.at(
        stray,
        &ClientFrame::Ticket {
            ticket: TicketBytes([1; 32]),
        },
        NOW,
    );
    assert_eq!(sends(&out, stray), vec![refused(RefusalReason::Protocol)]);
}

/// Criterion 41: a login-required cloud refuses protocol 1 to 3 at the `Hello`, before any
/// `Challenge`, in the grace too; with login open protocol 3 is admitted, but never after a
/// `Ticket`.
#[test]
fn a_required_cloud_refuses_protocol_3_at_once() {
    for now in [NOW, AFTER_GRACE] {
        let mut rig = Rig::new(required_for(&[A]));
        let conn = rig.relay.connect();
        let out = rig.handshake(conn, &device(1), ROOM, 3, now);
        assert_eq!(
            sends(&out, conn),
            vec![refused(RefusalReason::Protocol)],
            "no challenge"
        );
        assert!(closed(&out, conn));
    }
    let mut rig = Rig::new(open_for(&[A]));
    let conn = rig.relay.connect();
    let out = rig.handshake(conn, &device(1), ROOM, 3, NOW);
    assert!(
        sends(&out, conn).is_empty(),
        "challenged, waiting for a genesis"
    );
    let ticketed = rig.connect(Some(A));
    let out = rig.handshake(ticketed, &device(1), OTHER, 3, NOW);
    assert_eq!(
        sends(&out, ticketed),
        vec![refused(RefusalReason::Protocol)]
    );
}

/// Criterion 29: a genesis on a required cloud needs an owner, also during the grace; an owned
/// genesis is linked as a plain room, its link written after the keyring; with login open an
/// owner still links it and no owner leaves it unlinked.
#[test]
fn a_genesis_needs_an_owner_on_a_required_cloud_and_an_owner_links_it() {
    for now in [NOW, AFTER_GRACE] {
        let mut rig = Rig::new(required_for(&[A]));
        let (conn, out) = rig.enter(None, 1, ROOM, now);
        assert_eq!(
            sends(&out, conn),
            vec![refused(RefusalReason::LoginRequired)]
        );
        assert!(rig.relay.room(&ROOM).is_none(), "nothing was created");
        assert_eq!(stores(&out), vec![]);
    }
    let mut rig = Rig::new(required_for(&[A]));
    let (conn, out) = rig.enter(Some(A), 1, ROOM, NOW);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    let ops = stores(&out);
    assert!(matches!(ops[0], StoreOp::Keyring { .. }));
    assert_eq!(ops[1], StoreOp::Links, "the link follows the keyring");
    assert_eq!(rig.relay.links()[&ROOM], link(A, false));
    assert_eq!(rig.relay.owner_rooms(A), vec![ROOM]);

    let mut open = Rig::new(open_for(&[A]));
    let (_, out) = open.enter(None, 1, ROOM, NOW);
    assert!(!stores(&out).contains(&StoreOp::Links));
    assert!(open.relay.links().is_empty(), "no owner, no link");
    let (_, out) = open.enter(Some(A), 2, OTHER, NOW);
    assert!(stores(&out).contains(&StoreOp::Links));
    assert_eq!(open.relay.links()[&OTHER], link(A, false));
}

/// An unlinked room admits a member without a login during the grace, and tells it the grace's
/// end right after `Welcome`, before `Usage`; a ticketed member is told nothing. After the grace
/// the unowned member is `login-required` and the ticketed one is admitted (the rescue).
#[test]
fn an_unlinked_room_admits_without_a_login_during_the_grace_only() {
    let mut rig = Rig::new(open_for(&[A]));
    rig.enter(None, 1, ROOM, NOW);
    rig.relay.set_gate(required_for(&[A]), NOW);

    let (conn, out) = rig.enter(None, 1, ROOM, NOW);
    let frames = sends(&out, conn);
    assert!(matches!(frames[0], RelayFrame::Welcome { .. }));
    assert_eq!(
        frames[1],
        RelayFrame::Grace {
            end: GRACE_END.unix_seconds()
        }
    );
    assert!(matches!(frames[2], RelayFrame::Usage { .. }));

    let (owned, out) = rig.enter(Some(A), 1, ROOM, NOW);
    let frames = sends(&out, owned);
    assert!(matches!(frames[0], RelayFrame::Welcome { .. }));
    assert!(!frames.iter().any(|f| matches!(f, RelayFrame::Grace { .. })));

    let (late, out) = rig.enter(None, 1, ROOM, AFTER_GRACE);
    assert_eq!(
        sends(&out, late),
        vec![refused(RefusalReason::LoginRequired)]
    );
    let (rescued, out) = rig.enter(Some(A), 1, ROOM, AFTER_GRACE);
    assert!(matches!(
        sends(&out, rescued)[0],
        RelayFrame::Welcome { .. }
    ));
}

/// Frage n3zg, answer A (the customer's, 2026-12-14): a device that names its linked device
/// group, whose keyring lists it, acts for the group's account without a ticket, also after the
/// grace, and may create a room; a device that names nothing, or a group that is not linked or
/// does not list it, has no owner and is `login-required`; it cannot link.
#[test]
fn answer_a_a_group_device_acts_for_its_account_without_a_ticket() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let group = rig.room_of(A, 1, ROOM);
    rig.link(group, 1, ROOM, A, LinkKind::Group);
    rig.enter(Some(A), 1, OTHER, NOW);
    rig.relay.set_gate(required_for(&[A, B]), NOW);

    let (conn, out) = rig.enter_named(1, ROOM, ROOM, AFTER_GRACE);
    let frames = sends(&out, conn);
    assert!(matches!(frames[0], RelayFrame::Welcome { .. }));
    assert!(!frames.iter().any(|f| matches!(f, RelayFrame::Grace { .. })));
    let (conn, out) = rig.enter_named(1, OTHER, ROOM, AFTER_GRACE);
    assert!(
        matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }),
        "any room"
    );
    let (conn, out) = rig.enter_named(1, THIRD, ROOM, AFTER_GRACE);
    assert!(
        stores(&out).contains(&StoreOp::Links),
        "it creates a room for the account"
    );
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    assert_eq!(rig.relay.links()[&THIRD], link(A, false));

    // Naming nothing, an unlinked room, or a group that does not list it: no owner.
    let (conn, out) = rig.enter(None, 1, ROOM, AFTER_GRACE);
    assert_eq!(
        sends(&out, conn),
        vec![refused(RefusalReason::LoginRequired)]
    );
    let (conn, out) = rig.enter_named(1, ROOM, THIRD, AFTER_GRACE);
    assert_eq!(
        sends(&out, conn),
        vec![refused(RefusalReason::LoginRequired)]
    );
    let (conn, out) = rig.enter_named(5, RoomId([0xd5; 16]), ROOM, AFTER_GRACE);
    assert_eq!(
        sends(&out, conn),
        vec![refused(RefusalReason::LoginRequired)]
    );
    // Linking stays the signed-in app's consent: no ticket, no `Link`.
    let (conn, _) = rig.enter_named(1, ROOM, ROOM, AFTER_GRACE);
    let out = rig.link(conn, 1, ROOM, A, LinkKind::Room);
    assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Forbidden)]);
}

/// The attack the first reading of answer A allowed: a co-maker adds another maker's device key
/// to his own linked group. That device, naming its own group, is not owned by his account: its
/// genesis is linked to its own account, and disabling the co-maker's account does not refuse it.
#[test]
fn answer_a_a_foreign_key_in_a_comakers_group_is_not_his_accounts_device() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let a_group = rig.room_of(A, 1, ROOM);
    rig.link(a_group, 1, ROOM, A, LinkKind::Group);
    let victim_group = rig.room_of(B, 6, OTHER);
    rig.link(victim_group, 6, OTHER, B, LinkKind::Group);
    rig.add_member(a_group, ROOM, 6);
    rig.relay.set_gate(required_for(&[A, B]), NOW);

    let (conn, out) = rig.enter_named(6, THIRD, OTHER, AFTER_GRACE);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    assert_eq!(
        rig.relay.links()[&THIRD],
        link(B, false),
        "its own account pays"
    );
    let (conn, out) = rig.enter(None, 6, THIRD, AFTER_GRACE);
    assert_eq!(
        sends(&out, conn),
        vec![refused(RefusalReason::LoginRequired)],
        "being listed in his group gives the co-maker nothing"
    );
    rig.relay.set_gate(required_for(&[B]), AFTER_GRACE);
    let (conn, out) = rig.enter_named(6, THIRD, OTHER, AFTER_GRACE);
    assert!(
        matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }),
        "disabling the co-maker does not refuse the victim"
    );
}

/// Answer A: `DeviceGroup` is a connection's first frame, once, never with a `Ticket`, and a
/// `Hello` of protocol under 4 after it is `protocol`.
#[test]
fn a_device_group_is_only_ever_the_first_frame() {
    let mut rig = Rig::new(open_for(&[A]));
    let named = rig.connect_named(ROOM);
    let out = rig.at(named, &ClientFrame::DeviceGroup { room: ROOM }, NOW);
    assert_eq!(sends(&out, named), vec![refused(RefusalReason::Protocol)]);
    let named = rig.connect_named(ROOM);
    let out = rig.relay.ticket(named, Some(A), NOW);
    assert_eq!(sends(&out, named), vec![refused(RefusalReason::Protocol)]);
    let ticketed = rig.connect(Some(A));
    let out = rig.at(ticketed, &ClientFrame::DeviceGroup { room: ROOM }, NOW);
    assert_eq!(
        sends(&out, ticketed),
        vec![refused(RefusalReason::Protocol)]
    );
    let late = rig.relay.connect();
    rig.handshake(late, &device(1), ROOM, PROTOCOL_VERSION, NOW);
    let out = rig.at(late, &ClientFrame::DeviceGroup { room: ROOM }, NOW);
    assert_eq!(sends(&out, late), vec![refused(RefusalReason::Protocol)]);
    let old = rig.connect_named(ROOM);
    let out = rig.handshake(old, &device(1), ROOM, 3, NOW);
    assert_eq!(sends(&out, old), vec![refused(RefusalReason::Protocol)]);
}

/// Answer A: `Link{group}` gives the group's open, unticketed connections an owner without a
/// reconnect (`Grace{end: 0}` during the grace); removing the device from its group takes it
/// away: during the grace `Grace{end}`, after it `login-required` at once.
#[test]
fn answer_a_the_owner_follows_the_groups_link_and_keyring() {
    let mut rig = Rig::new(open_for(&[A]));
    let admin = rig.room_of(A, 1, ROOM);
    rig.add_member(admin, ROOM, 2);
    rig.relay.set_gate(required_for(&[A]), NOW);
    let (desktop, out) = rig.enter_named(2, ROOM, ROOM, NOW);
    assert!(
        sends(&out, desktop)
            .iter()
            .any(|f| matches!(f, RelayFrame::Grace { end } if *end == GRACE_END.unix_seconds())),
        "the group is not linked yet: it has a grace"
    );
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Group);
    assert_eq!(words(&out, desktop), vec![RelayFrame::Grace { end: 0 }]);
    // No frame is sent about an owner it keeps.
    // Remove device 2 from the group: its other connection loses the owner.
    let (other, _) = rig.enter_named(2, OTHER, ROOM, NOW);
    let remove = Entry::sign(
        rig.relay.room(&ROOM).unwrap().keyring().heads(),
        &device(1),
        Payload::RemoveMember {
            member: device(2).identity().member,
        },
    )
    .unwrap();
    let out = rig.at(
        admin,
        &ClientFrame::Keyring {
            entry: remove.encode().unwrap(),
        },
        NOW,
    );
    assert_eq!(
        words(&out, other),
        vec![RelayFrame::Grace {
            end: GRACE_END.unix_seconds()
        }],
        "during the grace it is told the grace again"
    );
    rig.relay.tick(AFTER_GRACE, 100);
    let (late, out) = rig.enter_named(2, OTHER, ROOM, AFTER_GRACE);
    assert_eq!(
        sends(&out, late),
        vec![refused(RefusalReason::LoginRequired)]
    );
}

/// Criterion 34: a room linked to an account that may not act, and a device naming such an
/// account's group in any room, are refused `account-disabled` at the `Proof`, in any login mode and
/// after the tombstone check; another device is admitted.
#[test]
fn a_disabled_accounts_rooms_and_group_devices_are_refused_at_proof() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let group = rig.room_of(A, 1, ROOM);
    rig.link(group, 1, ROOM, A, LinkKind::Group);
    rig.room_of(A, 2, OTHER);
    rig.enter(None, 1, THIRD, NOW); // a room of nobody that device 1 made
    rig.enter(None, 3, RoomId([0xd3; 16]), NOW);
    rig.relay.set_gate(open_for(&[B]), NOW);

    let (own, out) = rig.enter(None, 2, OTHER, NOW);
    assert_eq!(
        sends(&out, own),
        vec![refused(RefusalReason::AccountDisabled)]
    );
    let (device_1, out) = rig.enter_named(1, THIRD, ROOM, NOW);
    assert_eq!(
        sends(&out, device_1),
        vec![refused(RefusalReason::AccountDisabled)],
        "a device naming the disabled account's group"
    );
    let (unnamed, out) = rig.enter(None, 1, THIRD, NOW);
    assert!(
        matches!(sends(&out, unnamed)[0], RelayFrame::Welcome { .. }),
        "naming nothing it acts for nobody (login open)"
    );
    let (stranger, out) = rig.enter(None, 3, RoomId([0xd3; 16]), NOW);
    assert!(matches!(
        sends(&out, stranger)[0],
        RelayFrame::Welcome { .. }
    ));
    // A tombstone is still `deleted`, ahead of the account rule.
    let admin = rig.enter(Some(B), 4, RoomId([0xd4; 16]), NOW).0;
    let nonce = rig.nonces[&admin];
    let mut message = b"curvyo-delete-room-v1".to_vec();
    message.extend_from_slice(&[0xd4; 16]);
    message.extend_from_slice(&nonce);
    rig.at(
        admin,
        &ClientFrame::DeleteRoom {
            signature: device(4).sign(&message),
        },
        NOW,
    );
    let (gone, out) = rig.enter(None, 1, RoomId([0xd4; 16]), NOW);
    assert_eq!(sends(&out, gone), vec![refused(RefusalReason::Deleted)]);
}

/// b2b UX fix M1: a room linked to an account whose deletion has begun is refused `deleted`, at
/// the `Proof` and for the connections that are open when the gate changes, so its devices do
/// not read "account disabled" while the deletion runs. A device of that account in another
/// account's room is only told the account may not act: that room is not going away.
#[test]
fn a_room_of_an_account_being_deleted_is_refused_deleted_and_a_foreign_room_account_disabled() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let group = rig.room_of(A, 1, ROOM);
    rig.link(group, 1, ROOM, A, LinkKind::Group);
    let a_room = rig.room_of(A, 2, OTHER);
    rig.room_of(B, 3, THIRD);
    let (in_group, _) = rig.enter(None, 1, ROOM, NOW);

    let deleting = Gate {
        deleting: [A].into_iter().collect(),
        ..open_for(&[B])
    };
    let out = rig.relay.set_gate(deleting, NOW);
    for conn in [group, in_group, a_room] {
        assert_eq!(words(&out, conn), vec![refused(RefusalReason::Deleted)]);
        assert!(closed(&out, conn));
    }
    // A reconnect of the device group's device meets the same word before the tombstone exists.
    let (again, out) = rig.enter(None, 1, ROOM, NOW);
    assert_eq!(sends(&out, again), vec![refused(RefusalReason::Deleted)]);
    // Her device naming her group in bob's room: the room stays, the account may not act.
    let (foreign, out) = rig.enter_named(1, THIRD, ROOM, NOW);
    assert_eq!(
        sends(&out, foreign),
        vec![refused(RefusalReason::AccountDisabled)]
    );
}

/// Criterion 30: an admin's `Link` of a room to the account of its ticket is `done`, its write
/// following; again it is `done` without a write; a `group` link upgrades a room link and never
/// goes back; the answers are frames, never refusals.
#[test]
fn an_admin_links_a_room_to_the_account_of_its_ticket() {
    let mut rig = Rig::new(open_for(&[A, B]));
    rig.enter(None, 1, ROOM, NOW);
    let admin = rig.enter(Some(A), 1, ROOM, NOW).0;
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Room);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    assert_eq!(sends(&out, admin), vec![done(LinkOutcome::Done)]);
    assert_eq!(rig.relay.links()[&ROOM], link(A, false));
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Room);
    assert!(stores(&out).is_empty(), "unchanged, nothing to write");
    assert_eq!(sends(&out, admin), vec![done(LinkOutcome::Done)]);
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Group);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    assert_eq!(rig.relay.links()[&ROOM], link(A, true));
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Room);
    assert_eq!(stores(&out), vec![]);
    assert_eq!(rig.relay.links()[&ROOM], link(A, true), "never back");
}

/// Criterion 30: a room of another account answers `linked-room`; a second device group of one
/// account answers `linked-account`; neither changes anything or ends the connection.
#[test]
fn a_second_account_or_a_second_group_is_answered_not_refused() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let first = rig.room_of(A, 1, ROOM);
    rig.link(first, 1, ROOM, A, LinkKind::Group);
    let second = rig.room_of(A, 2, OTHER);
    let out = rig.link(second, 2, OTHER, A, LinkKind::Group);
    assert_eq!(sends(&out, second), vec![done(LinkOutcome::LinkedAccount)]);
    assert!(stores(&out).is_empty() && !closed(&out, second));
    assert_eq!(rig.relay.links()[&OTHER], link(A, false));

    let thief = rig.enter(Some(B), 1, ROOM, NOW).0;
    let out = rig.link(thief, 1, ROOM, B, LinkKind::Room);
    assert_eq!(sends(&out, thief), vec![done(LinkOutcome::LinkedRoom)]);
    assert!(!closed(&out, thief));
    assert_eq!(rig.relay.links()[&ROOM], link(A, true));
}

/// A `Link` needs a ticket, a current admin and a signature over this connection's nonce and
/// the ticket's account: anything else is `forbidden`, as a `DeleteRoom` is.
#[test]
fn a_link_without_a_ticket_an_admin_or_the_exact_bytes_is_forbidden() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let admin = rig.room_of(A, 1, ROOM);
    // No ticket: the connection of the same admin without one.
    let plain = rig.enter(None, 1, ROOM, NOW).0;
    let out = rig.link(plain, 1, ROOM, A, LinkKind::Room);
    assert_eq!(sends(&out, plain), vec![refused(RefusalReason::Forbidden)]);
    // Another account's name under this connection's signature.
    let out = rig.link(admin, 1, ROOM, B, LinkKind::Room);
    assert_eq!(sends(&out, admin), vec![refused(RefusalReason::Forbidden)]);
    // Another kind than signed.
    let again = rig.enter(Some(A), 1, ROOM, NOW).0;
    let nonce = rig.nonces[&again];
    let signature = device(1).sign(&link_message(ROOM, A, 2, &nonce));
    let out = rig.at(
        again,
        &ClientFrame::Link {
            kind: LinkKind::Group,
            signature,
        },
        NOW,
    );
    assert_eq!(sends(&out, again), vec![refused(RefusalReason::Forbidden)]);
    // Another connection's nonce.
    let third = rig.enter(Some(A), 1, ROOM, NOW).0;
    let stale = rig.nonces[&again];
    let signature = device(1).sign(&link_message(ROOM, A, 2, &stale));
    let out = rig.at(
        third,
        &ClientFrame::Link {
            kind: LinkKind::Room,
            signature,
        },
        NOW,
    );
    assert_eq!(sends(&out, third), vec![refused(RefusalReason::Forbidden)]);
    assert_eq!(rig.relay.links().get(&ROOM), Some(&link(A, false)));
}

/// A member who is not an admin cannot link, whatever it signs.
#[test]
fn a_member_who_is_not_an_admin_cannot_link() {
    let mut rig = Rig::new(open_for(&[A]));
    let admin = rig.room_of(A, 1, ROOM);
    let g = genesis(&device(1), ROOM);
    let invite = InviteKey::from_seed(&[5; 32]).unwrap();
    let open = Entry::sign(
        vec![g.try_hash().unwrap()],
        &device(1),
        Payload::AddPendingInvite {
            invite_id: invite.invite_id(),
            role: Role::Member,
            expires: NOW.unix_seconds() + 60,
        },
    )
    .unwrap();
    rig.at(
        admin,
        &ClientFrame::Keyring {
            entry: open.encode().unwrap(),
        },
        NOW,
    );
    let joiner = device(2);
    let conn = rig.connect(Some(A));
    rig.handshake(conn, &joiner, ROOM, PROTOCOL_VERSION, NOW);
    let claim = Entry::sign(
        vec![open.try_hash().unwrap()],
        &joiner,
        Payload::ClaimInvite {
            invite_id: invite.invite_id(),
            identity: joiner.identity(),
            proof: invite.claim_proof(ROOM.document_id(), &joiner.identity()),
        },
    )
    .unwrap();
    let out = rig.at(
        conn,
        &ClientFrame::Keyring {
            entry: claim.encode().unwrap(),
        },
        NOW,
    );
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    let out = rig.link(conn, 2, ROOM, A, LinkKind::Room);
    assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Forbidden)]);
}

/// A failed write of the link table takes the change back and tells the requester `store`.
#[test]
fn a_failed_link_write_is_undone_and_told() {
    let mut rig = Rig::new(open_for(&[A]));
    rig.enter(None, 1, ROOM, NOW);
    let admin = rig.enter(Some(A), 1, ROOM, NOW).0;
    let nonce = rig.nonces[&admin];
    let signature = device(1).sign(&link_message(ROOM, A, 2, &nonce));
    let out = rig.relay.receive(
        admin,
        &ClientFrame::Link {
            kind: LinkKind::Room,
            signature,
        }
        .encode(),
        NOW,
        [1; 32],
    );
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    let told = rig.relay.links_failed();
    assert_eq!(sends(&told, admin), vec![done(LinkOutcome::Store)]);
    assert!(rig.relay.links().is_empty());
}

/// Architect review R1: a link write that succeeded leaves nothing for a later failed write to
/// undo: the operator's deletion of another room, whose links write fails, keeps the new link.
#[test]
fn a_failed_links_write_after_a_deletion_does_not_undo_an_earlier_genesis_link() {
    let mut rig = Rig::new(open_for(&[A]));
    rig.room_of(A, 1, OTHER);
    rig.room_of(A, 2, ROOM);
    assert_eq!(rig.relay.links().len(), 2, "both written and settled");
    let (_, out) = rig.relay.delete_room(OTHER).unwrap();
    assert!(stores(&out).contains(&StoreOp::Links));
    let told = rig.relay.links_failed();
    assert!(told.is_empty(), "nothing of the earlier link to undo");
    assert_eq!(
        rig.relay.links()[&ROOM],
        link(A, false),
        "the genesis link stays"
    );
}

/// Architect review S4: a genesis whose links write fails is undone and its creator is closed
/// (its `Welcome` is dropped with the write), not left admitted to an unlinked room.
#[test]
fn a_genesis_whose_links_write_fails_closes_its_creator_and_the_room_stays_unlinked() {
    let mut rig = Rig::new(open_for(&[A]));
    let conn = rig.connect(Some(A));
    rig.handshake(conn, &device(1), ROOM, PROTOCOL_VERSION, NOW);
    let entry = genesis(&device(1), ROOM).encode().unwrap();
    let out = rig
        .relay
        .receive(conn, &ClientFrame::Keyring { entry }.encode(), NOW, [9; 32]);
    assert!(stores(&out).contains(&StoreOp::Links));
    assert_eq!(rig.relay.links()[&ROOM], link(A, false));
    let told = rig.relay.links_failed();
    assert!(closed(&told, conn), "the creator reconnects at once");
    assert!(rig.relay.links().is_empty());
}

/// Architect review S5: a failed deletion of a group's room gives its link back and the devices
/// that named the group get their owner again (told `Grace{end: 0}` while a grace runs).
#[test]
fn a_failed_deletion_of_a_group_gives_its_devices_their_owner_back() {
    let mut rig = Rig::new(open_for(&[A]));
    let group = rig.room_of(A, 1, ROOM);
    rig.link(group, 1, ROOM, A, LinkKind::Group);
    let (device, _) = rig.enter_named(1, OTHER, ROOM, NOW);
    rig.relay.set_gate(required_for(&[A]), NOW);
    rig.relay.delete_room(ROOM).unwrap();
    let out = rig.relay.tick(NOW, 100);
    assert_eq!(
        words(&out, device),
        vec![RelayFrame::Grace {
            end: GRACE_END.unix_seconds()
        }],
        "ownerless while the group is deleted"
    );
    let on_disk = rig
        .store
        .indexes()
        .into_iter()
        .find(|index| index.room == ROOM);
    rig.relay.store_failed(ROOM, on_disk);
    let out = rig.relay.tick(NOW, 100);
    assert_eq!(words(&out, device), vec![RelayFrame::Grace { end: 0 }]);
}

/// Architect review S6: leaving `required` while the grace runs tells the unowned connections
/// `Grace{end: 0}`; a gate that was not in a grace tells nothing.
#[test]
fn leaving_required_during_the_grace_tells_the_unowned_connections_no_end() {
    let mut rig = Rig::new(required_for(&[A]));
    rig.enter(Some(A), 1, ROOM, NOW);
    let (unowned, _) = rig.enter(None, 1, ROOM, NOW);
    let out = rig.relay.set_gate(open_for(&[A]), NOW);
    assert_eq!(words(&out, unowned), vec![RelayFrame::Grace { end: 0 }]);
    let out = rig.relay.set_gate(open_for(&[A]), NOW);
    assert_eq!(out.len(), 0);
    rig.relay.set_gate(required_for(&[A]), AFTER_GRACE);
    let out = rig.relay.set_gate(open_for(&[A]), AFTER_GRACE);
    assert!(words(&out, unowned).is_empty(), "no grace ran at that time");
}

/// A deleted room loses its link in the same handling; a failed deletion gives it back.
#[test]
fn a_deleted_room_loses_its_link_and_a_failed_deletion_restores_it() {
    let mut rig = Rig::new(open_for(&[A]));
    let admin = rig.room_of(A, 1, ROOM);
    let nonce = rig.nonces[&admin];
    let mut message = b"curvyo-delete-room-v1".to_vec();
    message.extend_from_slice(&ROOM.0);
    message.extend_from_slice(&nonce);
    let delete = ClientFrame::DeleteRoom {
        signature: device(1).sign(&message),
    };
    let out = rig.relay.receive(admin, &delete.encode(), NOW, [1; 32]);
    assert_eq!(
        stores(&out),
        vec![StoreOp::Delete { room: ROOM }, StoreOp::Links]
    );
    assert!(rig.relay.links().is_empty());
    rig.relay.store_failed(ROOM, None);
    assert_eq!(
        rig.relay.links()[&ROOM],
        link(A, false),
        "back with the room"
    );
}

/// A restart reads the links back; the link of a room deleted since is dropped at load.
#[test]
fn links_come_back_at_a_restart_without_deleted_rooms() {
    let mut rig = Rig::new(open_for(&[A]));
    rig.room_of(A, 1, ROOM);
    rig.room_of(A, 2, OTHER);
    let links: Vec<(RoomId, RoomLink)> = rig.relay.links().iter().map(|(r, l)| (*r, *l)).collect();
    let relay = Relay::restore_index(rig.store.indexes())
        .unwrap()
        .with_tombstones([OTHER])
        .with_links(links.clone());
    assert_eq!(relay.links().len(), 1);
    assert_eq!(relay.owner_rooms(A), vec![ROOM]);
    let relay = Relay::restore_index(rig.store.indexes())
        .unwrap()
        .with_links(links)
        .with_tombstones([OTHER]);
    assert_eq!(relay.owner_rooms(A), vec![ROOM], "in either order");
}

/// ADR 17n3 decision 6 with accounts: a push needs the owner's linked rooms' sum plus its size
/// within the owner's quota, else `Nack{full}`; a room of nobody is not limited, and `Usage`
/// tells the room's own quota only.
#[test]
fn an_owners_rooms_share_the_owners_quota() {
    let mut rig = Rig::new(open_for(&[A]));
    let first = rig.room_of(A, 1, ROOM);
    let second = rig.room_of(A, 2, OTHER);
    let (free, _) = rig.enter(None, 3, THIRD, NOW);
    let used: u64 = [ROOM, OTHER]
        .iter()
        .map(|r| rig.relay.room(r).unwrap().stored_bytes().0)
        .sum();
    let len = update(ROOM, 100).len() as u64;
    rig.relay
        .set_owner_quotas(BTreeMap::from([(A, Bytes(used + len))]));
    let push = |client_id, room| ClientFrame::Push {
        client_id,
        kind: RecordKind::Update,
        envelope: update(room, 100),
    };
    let out = rig.at(first, &push(1, ROOM), NOW);
    assert!(matches!(sends(&out, first)[0], RelayFrame::Ack { .. }));
    let out = rig.at(second, &push(2, OTHER), NOW);
    assert_eq!(
        sends(&out, second),
        vec![RelayFrame::Nack {
            client_id: 2,
            reason: curvyo_sync_core::NackReason::Full
        }],
        "the owner's other room used it up"
    );
    let out = rig.at(free, &push(3, THIRD), NOW);
    assert!(matches!(sends(&out, free)[0], RelayFrame::Ack { .. }));
    let late = rig.enter(Some(A), 1, ROOM, NOW);
    assert!(sends(&late.1, late.0).iter().any(|f| matches!(
        f,
        RelayFrame::Usage { quota, .. } if *quota == curvyo_sync_core::ROOM_QUOTA_DEFAULT.0
    )));
}

/// Criterion 21: `set_gate` closes at once what the new gate refuses: an account's ticketed
/// connection and its rooms' connections get `account-disabled`, a protocol 3 connection of such
/// a room `protocol`, a handed-over (pairing or backup) connection of the account a close; the
/// others stay.
#[test]
fn disabling_an_account_closes_its_connections_in_one_call() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let a_admin = rig.room_of(A, 1, ROOM);
    let b_admin = rig.room_of(B, 2, OTHER);
    let (a_room_member, _) = rig.enter(None, 1, ROOM, NOW);
    let old = rig.relay.connect();
    rig.handshake(old, &device(1), ROOM, 3, NOW);
    let handed = rig.connect(Some(A));
    rig.relay.hand_over(handed, false);
    let b_handed = rig.connect(Some(B));
    rig.relay.hand_over(b_handed, true);

    let out = rig.relay.set_gate(open_for(&[B]), NOW);
    for conn in [a_admin, a_room_member] {
        // The room's other connections may be told one leave first; the refusal is the last word.
        assert_eq!(
            words(&out, conn),
            vec![refused(RefusalReason::AccountDisabled)]
        );
        assert!(closed(&out, conn));
    }
    assert_eq!(words(&out, old), vec![refused(RefusalReason::Protocol)]);
    assert!(closed(&out, old));
    assert!(closed(&out, handed) && sends(&out, handed).is_empty());
    for conn in [b_admin, b_handed] {
        assert!(!closed(&out, conn) && sends(&out, conn).is_empty());
    }
    let again = rig.relay.set_gate(open_for(&[B]), NOW);
    assert!(again.is_empty(), "nothing left to close");
}

/// Switching to `required` tells the unowned, admitted protocol 4 connections the grace's end;
/// the first tick at or after the end closes them `login-required`, ticketed ones and earlier
/// ticks leave them alone; a protocol 3 connection is `protocol` at once.
#[test]
fn switching_to_required_tells_the_grace_and_the_end_of_it_closes_the_unowned() {
    let mut rig = Rig::new(open_for(&[A]));
    let (unowned, _) = rig.enter(None, 1, ROOM, NOW);
    let (owned, _) = rig.enter(Some(A), 1, ROOM, NOW);
    let old = rig.relay.connect();
    rig.handshake(old, &device(1), ROOM, 3, NOW);

    let out = rig.relay.set_gate(required_for(&[A]), NOW);
    assert_eq!(
        words(&out, unowned),
        vec![RelayFrame::Grace {
            end: GRACE_END.unix_seconds()
        }]
    );
    assert_eq!(words(&out, owned), vec![]);
    assert_eq!(words(&out, old), vec![refused(RefusalReason::Protocol)]);

    assert_eq!(rig.relay.tick(Millis(GRACE_END.0 - 1), 100), vec![]);
    let out = rig.relay.tick(GRACE_END, 100);
    assert_eq!(
        words(&out, unowned),
        vec![refused(RefusalReason::LoginRequired)]
    );
    assert!(closed(&out, unowned) && !closed(&out, owned));
    assert!(rig.relay.tick(AFTER_GRACE, 100).is_empty(), "once");
}

/// Moving the grace's end tells the connections still without an owner the new end.
#[test]
fn moving_the_graces_end_tells_the_unowned_connections() {
    let mut rig = Rig::new(required_for(&[A]));
    let mut gate = required_for(&[A]);
    let (conn, out) = {
        // Admitted during the grace: an unlinked room needs a genesis, so the first room is
        // made with a ticket, then entered without one.
        rig.enter(Some(A), 1, ROOM, NOW);
        rig.enter(None, 1, ROOM, NOW)
    };
    assert!(sends(&out, conn).len() >= 2);
    let later = Millis(GRACE_END.0 + 86_400_000);
    gate.login = Login::Required { grace_end: later };
    let out = rig.relay.set_gate(gate, NOW);
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Grace {
            end: later.unix_seconds()
        }]
    );
    assert!(rig.relay.tick(GRACE_END, 100).is_empty(), "moved, not over");
}

/// A backup write needs an owner after the grace on a required cloud, never before and never
/// with login open; a disabled owner never; a read is not asked about.
#[test]
fn a_backup_write_needs_an_owner_after_the_grace() {
    let mut rig = Rig::new(required_for(&[A]));
    let owned = rig.connect(Some(A));
    let plain = rig.relay.connect();
    assert!(rig.relay.backup_write_allowed(plain, NOW));
    assert!(!rig.relay.backup_write_allowed(plain, AFTER_GRACE));
    assert!(rig.relay.backup_write_allowed(owned, AFTER_GRACE));
    rig.relay.set_gate(open_for(&[B]), NOW);
    assert!(rig.relay.backup_write_allowed(plain, AFTER_GRACE));
}

/// A ticket of an account that was disabled between its issue and its redemption is refused;
/// the set of enabled accounts, not a list of disabled ones, decides.
#[test]
fn an_unknown_account_is_refused_like_a_disabled_one() {
    let mut rig = Rig::new(Gate {
        login: Login::Open,
        enabled: BTreeSet::new(),
        ..Gate::default()
    });
    let conn = rig.relay.connect();
    let out = rig.relay.ticket(conn, Some(A), NOW);
    assert_eq!(
        sends(&out, conn),
        vec![refused(RefusalReason::AccountDisabled)]
    );
}

fn old_link(owner: Owner, group: bool) -> RoomLink {
    RoomLink {
        owner,
        group,
        machine: false,
        old: true,
    }
}

const NEW_GROUP: RoomId = RoomId([0xd7; 16]);

/// Criterion 32d (b4b, architect pass 1.3): Start over marks every current link old; the old
/// group's device still acts for the account after the grace, its room made without a ticket is
/// old, its `Link{group}` is `linked-account`; the browser's new group links as the one current
/// group; a second Start over adds to the same old space.
#[test]
fn start_over_sets_the_links_aside_and_the_old_group_keeps_acting_for_the_account() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let group = rig.room_of(A, 1, ROOM);
    rig.link(group, 1, ROOM, A, LinkKind::Group);
    rig.room_of(A, 1, OTHER);
    rig.relay.set_gate(required_for(&[A, B]), NOW);
    assert_eq!(rig.relay.start_over(A), 2);
    assert_eq!(rig.relay.start_over(A), 0, "a second press marks nothing");
    assert_eq!(rig.relay.links()[&ROOM], old_link(A, true));
    assert_eq!(rig.relay.links()[&OTHER], old_link(A, false));
    assert_eq!(rig.relay.old_rooms(A), vec![ROOM, OTHER]);

    // The old desktop: admitted after the grace, its new room belongs to the old space.
    let (conn, out) = rig.enter_named(1, OTHER, ROOM, AFTER_GRACE);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    let (conn, out) = rig.enter_named(1, THIRD, ROOM, AFTER_GRACE);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    assert_eq!(rig.relay.links()[&THIRD], old_link(A, false));
    // Linking an old room again: the group is `linked-account`, a room `done`, no write.
    let admin = rig.enter(Some(A), 1, ROOM, AFTER_GRACE).0;
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Group);
    assert_eq!(sends(&out, admin), vec![done(LinkOutcome::LinkedAccount)]);
    assert_eq!(stores(&out), vec![]);
    let admin = rig.enter(Some(A), 1, OTHER, AFTER_GRACE).0;
    let out = rig.link(admin, 1, OTHER, A, LinkKind::Room);
    assert_eq!(sends(&out, admin), vec![done(LinkOutcome::Done)]);
    assert_eq!(stores(&out), vec![]);
    assert_eq!(rig.relay.links()[&OTHER], old_link(A, false));
    // Another account cannot take an old room.
    let thief = rig.enter(Some(B), 1, OTHER, AFTER_GRACE).0;
    let out = rig.link(thief, 1, OTHER, B, LinkKind::Room);
    assert_eq!(sends(&out, thief), vec![done(LinkOutcome::LinkedRoom)]);

    // The browser founds its new group with the session's ticket, then links it.
    let (browser, out) = rig.enter(Some(A), 7, NEW_GROUP, AFTER_GRACE);
    assert!(matches!(
        sends(&out, browser)[0],
        RelayFrame::Welcome { .. }
    ));
    assert_eq!(rig.relay.links()[&NEW_GROUP], link(A, false));
    let out = rig.link(browser, 7, NEW_GROUP, A, LinkKind::Group);
    assert_eq!(sends(&out, browser), vec![done(LinkOutcome::Done)]);
    assert_eq!(rig.relay.links()[&NEW_GROUP], link(A, true));
    // The old group's device still names the account; it never becomes current again.
    let (conn, out) = rig.enter_named(1, OTHER, ROOM, AFTER_GRACE);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));

    // A second Start over: the new group joins the one old space.
    assert_eq!(rig.relay.start_over(A), 1);
    assert_eq!(rig.relay.old_rooms(A), vec![ROOM, OTHER, THIRD, NEW_GROUP]);
    // The deletion takes the old device groups first (architect b4b S1).
    assert_eq!(
        rig.relay.old_rooms_groups_first(A),
        vec![ROOM, NEW_GROUP, OTHER, THIRD]
    );
    assert_eq!(rig.relay.owner_rooms(A).len(), 4);
}

/// The old space still counts against the owner's quota (criterion 32d point 2), and the
/// server's undo after a failed write puts the table back exactly.
#[test]
fn old_rooms_keep_counting_and_replace_links_undoes_a_start_over() {
    let mut rig = Rig::new(open_for(&[A]));
    rig.room_of(A, 1, ROOM);
    let second = rig.room_of(A, 2, OTHER);
    let before = rig.relay.links().clone();
    rig.relay.start_over(A);
    let used = rig.relay.room(&ROOM).unwrap().stored_bytes().0
        + rig.relay.room(&OTHER).unwrap().stored_bytes().0;
    rig.relay
        .set_owner_quotas(BTreeMap::from([(A, Bytes(used + 10))]));
    let (fresh, _) = rig.enter(Some(A), 3, THIRD, NOW);
    let out = rig.at(
        fresh,
        &ClientFrame::Push {
            client_id: 1,
            kind: RecordKind::Update,
            envelope: update(THIRD, 100),
        },
        NOW,
    );
    assert!(
        matches!(sends(&out, fresh)[0], RelayFrame::Nack { .. }),
        "the old rooms use up the quota"
    );
    let _ = second;
    rig.relay.replace_links(before.clone());
    assert_eq!(rig.relay.links(), &before);
}

/// Architect review 1 of c2, must 1: protocol 4 (every app of a1 to c1b) is the cloud's first
/// protocol; with a `Ticket` on a login cloud, or after `DeviceGroup`, its `Hello` is admitted to an
/// untagged room as before protocol 5 existed, and refused `protocol` only in a tagged room, after
/// its `Proof`.
#[test]
fn protocol_4_with_a_ticket_or_a_device_group_is_admitted_to_an_untagged_room() {
    let welcomed = |out: &[RelayOutput], conn| {
        sends(out, conn)
            .iter()
            .any(|f| matches!(f, RelayFrame::Welcome { .. }))
    };
    let mut rig = Rig::new(required_for(&[A]));
    let (founder, _) = rig.enter(Some(A), 1, ROOM, NOW);
    let conn = rig.connect(Some(A));
    let out = rig.handshake(conn, &device(1), ROOM, 4, NOW);
    assert!(welcomed(&out, conn), "{out:?}");

    let mut open = Rig::new(open_for(&[A]));
    open.enter_named(1, ROOM, OTHER, NOW);
    let named = open.connect_named(OTHER);
    let out = open.handshake(named, &device(1), ROOM, 4, NOW);
    assert!(welcomed(&out, named), "{out:?}");

    // The room becomes tagged: a protocol 4 `Hello` is challenged, then refused after its proof.
    rig.at(
        founder,
        &ClientFrame::TaggedPush {
            client_id: 1,
            kind: curvyo_sync_core::RecordKind::Update,
            tag: [7; 16],
            envelope: update(ROOM, 40),
        },
        NOW,
    );
    let late = rig.connect(Some(A));
    let hello = rig.at(
        late,
        &ClientFrame::Hello {
            protocol: 4,
            room: ROOM,
            since_seq: 0,
            identity: device(1).identity().member,
        },
        NOW,
    );
    assert!(matches!(
        sends(&hello, late).first(),
        Some(RelayFrame::Challenge { .. })
    ));
    let late = rig.connect(Some(A));
    let out = rig.handshake(late, &device(1), ROOM, 4, NOW);
    assert_eq!(
        sends(&out, late),
        vec![refused(RefusalReason::Protocol)],
        "{out:?}"
    );
}

fn machine_link(owner: Owner) -> RoomLink {
    RoomLink {
        machine: true,
        ..link(owner, false)
    }
}

fn owner_frames(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    let mut frames = sends(out, to);
    frames.retain(|f| matches!(f, RelayFrame::Owner { .. }));
    frames
}

fn named(owners: &[(Owner, &str)], gate: Gate) -> Gate {
    Gate {
        names: owners.iter().map(|(o, n)| (*o, (*n).to_owned())).collect(),
        ..gate
    }
}

/// yccg-cloud adrs.md §d.2.1 (task D2a.4): `Link{machine}` links an unlinked room or turns the
/// owner's `room` link into `machine`; a group, another account's room and an old link answer
/// `linked-room`; a machine link never goes back to `room` and never becomes a group. Below
/// protocol 6 the kind is out of place.
#[test]
fn a_machine_link_is_made_from_an_unlinked_or_plain_room_only() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let admin = rig.room_of(A, 1, ROOM);
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Machine);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    assert_eq!(sends(&out, admin)[0], done(LinkOutcome::Done));
    assert_eq!(rig.relay.links()[&ROOM], machine_link(A));
    for kind in [LinkKind::Machine, LinkKind::Room] {
        let out = rig.link(admin, 1, ROOM, A, kind);
        assert!(stores(&out).is_empty(), "{kind:?}");
        assert_eq!(sends(&out, admin), vec![done(LinkOutcome::Done)]);
    }
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Group);
    assert_eq!(sends(&out, admin), vec![done(LinkOutcome::LinkedRoom)]);
    assert_eq!(rig.relay.links()[&ROOM], machine_link(A), "never back");

    let plain = rig.room_of(A, 2, OTHER);
    rig.link(plain, 2, OTHER, A, LinkKind::Room);
    let out = rig.link(plain, 2, OTHER, A, LinkKind::Machine);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    assert_eq!(rig.relay.links()[&OTHER], machine_link(A));

    let group = rig.room_of(A, 3, THIRD);
    rig.link(group, 3, THIRD, A, LinkKind::Group);
    let out = rig.link(group, 3, THIRD, A, LinkKind::Machine);
    assert_eq!(sends(&out, group), vec![done(LinkOutcome::LinkedRoom)]);
    assert_eq!(rig.relay.links()[&THIRD], link(A, true));
    let thief = rig.enter(Some(B), 1, ROOM, NOW).0;
    let out = rig.link(thief, 1, ROOM, B, LinkKind::Machine);
    assert_eq!(sends(&out, thief), vec![done(LinkOutcome::LinkedRoom)]);

    let fourth = RoomId([0xd3; 16]);
    rig.room_of(A, 4, fourth);
    let old = rig.connect(Some(A));
    rig.handshake(old, &device(4), fourth, 5, NOW);
    let out = rig.link(old, 4, fourth, A, LinkKind::Machine);
    assert_eq!(sends(&out, old), vec![refused(RefusalReason::Protocol)]);
}

/// UX review S1: a machine room founded without a link is linked by its admin's later session
/// (a new connection with a ticket and the same `Link{machine}`); a second link of the same
/// session is `done` without a write; another account's session, even with a valid ticket and
/// its own signature, is `linked-room` and the room stays the first account's.
#[test]
fn a_later_owner_session_links_an_unlinked_machine_room_once() {
    let mut rig = Rig::new(open_for(&[A, B]));
    let (first, out) = rig.enter(None, 1, ROOM, NOW);
    assert!(matches!(sends(&out, first)[0], RelayFrame::Welcome { .. }));
    assert!(rig.relay.links().get(&ROOM).is_none(), "founded unlinked");
    rig.relay.disconnect(first);

    let later = rig.connect(Some(A));
    let out = rig.handshake(later, &device(1), ROOM, PROTOCOL_VERSION, NOW);
    assert!(matches!(sends(&out, later)[0], RelayFrame::Welcome { .. }));
    let out = rig.link(later, 1, ROOM, A, LinkKind::Machine);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    assert_eq!(sends(&out, later)[0], done(LinkOutcome::Done));
    assert_eq!(rig.relay.links()[&ROOM], machine_link(A));

    let again = rig.link(later, 1, ROOM, A, LinkKind::Machine);
    assert!(stores(&again).is_empty(), "linked already: no write");
    assert_eq!(sends(&again, later), vec![done(LinkOutcome::Done)]);

    let other = rig.connect(Some(B));
    let out = rig.handshake(other, &device(1), ROOM, PROTOCOL_VERSION, NOW);
    assert!(matches!(sends(&out, other)[0], RelayFrame::Welcome { .. }));
    let out = rig.link(other, 1, ROOM, B, LinkKind::Machine);
    assert!(stores(&out).is_empty(), "no write");
    assert_eq!(sends(&out, other), vec![done(LinkOutcome::LinkedRoom)]);
    assert_eq!(rig.relay.links()[&ROOM], machine_link(A), "not re-linked");
}

/// Criterion 86 (task D2a.4): on a cloud that requires a login, a current member of a machine
/// room acts for the link's account without a ticket, after the grace too, and is told the
/// owner's name by `Owner`; a member of the same room linked as `room`, and a stranger, are
/// `login-required` after the grace; a disabled owner refuses the room.
#[test]
fn a_member_of_a_machine_room_is_admitted_for_its_owner_after_the_grace() {
    let mut rig = Rig::new(named(&[(A, "Marc")], open_for(&[A])));
    let admin = rig.room_of(A, 1, ROOM);
    rig.add_member(admin, ROOM, 2);
    rig.relay
        .set_gate(named(&[(A, "Marc")], required_for(&[A])), NOW);
    let plain = rig.room_of(A, 1, OTHER);
    rig.link(plain, 1, OTHER, A, LinkKind::Room);
    rig.add_member(plain, OTHER, 2);
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Machine);
    assert_eq!(
        owner_frames(&out, admin),
        vec![RelayFrame::Owner {
            name: "Marc".into()
        }],
        "the room's connections are told at the link"
    );

    let connector = rig.relay.connect();
    let out = rig.handshake(connector, &device(2), ROOM, PROTOCOL_VERSION, AFTER_GRACE);
    let frames = sends(&out, connector);
    assert!(
        matches!(frames[0], RelayFrame::Welcome { .. }),
        "{frames:?}"
    );
    assert!(!frames.iter().any(|f| matches!(f, RelayFrame::Grace { .. })));
    assert_eq!(
        owner_frames(&out, connector),
        vec![RelayFrame::Owner {
            name: "Marc".into()
        }]
    );
    let in_plain = rig.relay.connect();
    let out = rig.handshake(in_plain, &device(2), OTHER, PROTOCOL_VERSION, AFTER_GRACE);
    assert_eq!(
        sends(&out, in_plain),
        vec![refused(RefusalReason::LoginRequired)],
        "a room link is no machine link"
    );
    let stranger = rig.relay.connect();
    let out = rig.handshake(stranger, &device(5), ROOM, PROTOCOL_VERSION, AFTER_GRACE);
    assert_eq!(
        sends(&out, stranger),
        vec![refused(RefusalReason::LoginRequired)]
    );
    // The owner disabled: the room is refused, the open connector closed.
    let out = rig.relay.set_gate(required_for(&[]), AFTER_GRACE);
    assert_eq!(
        words(&out, connector),
        vec![refused(RefusalReason::AccountDisabled)]
    );
    let again = rig.relay.connect();
    let out = rig.handshake(again, &device(2), ROOM, PROTOCOL_VERSION, AFTER_GRACE);
    assert_eq!(
        sends(&out, again),
        vec![refused(RefusalReason::AccountDisabled)]
    );
}

/// yccg-cloud adrs.md §d.2.1 (amends ADR m3wr decision 3): `Owner` goes only to machine-linked
/// rooms, right after `Welcome` and again when the account's name changes; the empty name when
/// the gate names nobody (login `off`); never in a plain or unlinked room.
#[test]
fn owner_is_sent_only_in_machine_rooms_and_again_when_the_name_changes() {
    let mut rig = Rig::new(open_for(&[A]));
    let admin = rig.room_of(A, 1, ROOM);
    let (unlinked, out) = rig.enter(Some(A), 1, ROOM, NOW);
    assert_eq!(owner_frames(&out, unlinked), vec![]);
    rig.link(admin, 1, ROOM, A, LinkKind::Machine);
    let plain = rig.room_of(A, 2, OTHER);
    rig.link(plain, 2, OTHER, A, LinkKind::Room);
    let (in_plain, out) = rig.enter(Some(A), 2, OTHER, NOW);
    assert_eq!(owner_frames(&out, in_plain), vec![]);
    let (member, out) = rig.enter(Some(A), 1, ROOM, NOW);
    assert_eq!(
        owner_frames(&out, member),
        vec![RelayFrame::Owner {
            name: String::new()
        }],
        "no name while the gate names nobody"
    );
    let out = rig
        .relay
        .set_gate(named(&[(A, "Marc")], open_for(&[A])), NOW);
    let told = RelayFrame::Owner {
        name: "Marc".into(),
    };
    assert_eq!(owner_frames(&out, member), vec![told]);
    assert_eq!(owner_frames(&out, in_plain), vec![]);
    let out = rig
        .relay
        .set_gate(named(&[(A, "Marc")], open_for(&[A])), NOW);
    assert_eq!(
        owner_frames(&out, member),
        vec![],
        "an unchanged name is not sent again"
    );
}

/// d2b's known gap (plan D2a.4 build note): a machine link whose write fails takes back the
/// owner it gave the room's connections, so an unticketed connector is `login-required` once the
/// grace ends, as it was before the link.
#[test]
fn a_failed_machine_link_write_takes_back_the_owners_it_gave() {
    let mut rig = Rig::new(required_for(&[A]));
    let admin = rig.room_of(A, 1, ROOM);
    rig.add_member(admin, ROOM, 2);
    let connector = rig.relay.connect();
    let out = rig.handshake(connector, &device(2), ROOM, PROTOCOL_VERSION, NOW);
    assert!(
        matches!(sends(&out, connector)[0], RelayFrame::Welcome { .. }),
        "{out:?}"
    );
    let out = rig.link(admin, 1, ROOM, A, LinkKind::Machine);
    assert_eq!(stores(&out), vec![StoreOp::Links]);
    let told = rig.relay.links_failed();
    assert_eq!(sends(&told, admin), vec![done(LinkOutcome::Store)]);
    assert!(!rig.relay.links()[&ROOM].machine, "the link went back");
    let out = rig.relay.tick(AFTER_GRACE, 0);
    assert_eq!(
        words(&out, connector),
        vec![refused(RefusalReason::LoginRequired)],
        "the owner the failed link gave is taken back"
    );
}
