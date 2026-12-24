//! The relay's admission rule (ADR 0031 decision 5): a connection is admitted if the room's
//! keyring lists its proven identity as a current member, if its first keyring entry is a valid
//! genesis of an unknown room, or a valid, unexpired claim of an open invite after which the
//! keyring lists it. A removed identity is refused as removed unless its claim makes it a member
//! again.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::keyring::{Entry, Keyring, Payload};
use curvyo_crypto_core::{MemberId, verify, verify_claim_proof};

use super::gate::Access;
use super::{RelayOutput, RoomLog, Stage};
use crate::frame::{
    ClientFrame, ConnectionId, OLDEST_PROTOCOL_VERSION, PROTOCOL_CLOUD, PROTOCOL_MACHINE,
    PROTOCOL_TAGS, PROTOCOL_VERSION, RefusalReason, RelayFrame, RoomId,
};
use crate::time::Millis;

const PROOF_TAG: &[u8] = b"curvyo-relay-v1";

/// What a client signs to prove its identity: `"curvyo-relay-v1" ‖ room ‖ nonce`.
pub(crate) fn relay_proof_message(room: RoomId, nonce: &[u8; 32]) -> Vec<u8> {
    let mut message = Vec::with_capacity(PROOF_TAG.len() + 16 + 32);
    message.extend_from_slice(PROOF_TAG);
    message.extend_from_slice(&room.0);
    message.extend_from_slice(nonce);
    message
}

/// Who is asking to be admitted.
pub(super) struct Claimant {
    pub(super) room: RoomId,
    pub(super) member: MemberId,
    pub(super) since_seq: u64,
    /// The nonce of the connection's `Challenge`, kept for the admitted stage.
    pub(super) nonce: [u8; 32],
    /// The protocol of its `Hello`.
    pub(super) protocol: u16,
}

/// A connection of protocol 1 to 4 cannot read a tagged room's streams, and one of 1 to 5 not a
/// machine room's channels: refused `protocol` (criterion 41, ADR 17n3 note 2026-12-22;
/// yccg-cloud adrs.md §d.2.1). Asked only once the identity has proven that it is a member or
/// holds an invite, so nothing of the room's mode reaches anyone else.
fn too_old_for(log: &RoomLog, claimant: &Claimant, access: &Access) -> Result<(), RefusalReason> {
    if log.is_tagged() && claimant.protocol < PROTOCOL_TAGS {
        return Err(RefusalReason::Protocol);
    }
    if claimant.protocol < PROTOCOL_MACHINE && access.is_machine_room(claimant.room) {
        return Err(RefusalReason::Protocol);
    }
    Ok(())
}

/// What the login rule and the clock add to a decision at `Proof` or at a genesis.
pub(super) struct Rules<'a> {
    pub(super) access: &'a mut Access,
    pub(super) tombstones: &'a BTreeSet<RoomId>,
    pub(super) now: Millis,
}

type Verdict = Result<Option<Stage>, RefusalReason>;

/// `Hello` opens the handshake with a `Challenge`.
pub(super) fn hello(
    frame: &ClientFrame,
    nonce: [u8; 32],
    connection: ConnectionId,
    access: &Access,
    out: &mut Vec<RelayOutput>,
) -> Verdict {
    let ClientFrame::Hello {
        protocol,
        room,
        since_seq,
        identity,
    } = *frame
    else {
        return Err(RefusalReason::Protocol);
    };
    if !(OLDEST_PROTOCOL_VERSION..=PROTOCOL_VERSION).contains(&protocol) {
        return Err(RefusalReason::Protocol);
    }
    // A cloud that requires a login refuses protocol 1 to 3 at once, also during the grace
    // (criterion 41), and so is a `Hello` under 4 after a `Ticket`: no old app can link.
    if protocol < PROTOCOL_CLOUD
        && (access.requires_login()
            || access.tickets.contains_key(&connection)
            || access.groups.contains_key(&connection))
    {
        return Err(RefusalReason::Protocol);
    }
    out.push(RelayOutput::Send {
        connection,
        frame: RelayFrame::Challenge { nonce },
    });
    Ok(Some(Stage::Challenged {
        room,
        member: identity,
        since_seq,
        nonce,
    }))
}

/// The signature of a `Proof` over `"curvyo-relay-v1" ‖ room ‖ nonce`.
pub(super) fn verify_proof(frame: &ClientFrame, claimant: &Claimant) -> Result<(), RefusalReason> {
    let ClientFrame::Proof { signature } = frame else {
        return Err(RefusalReason::Protocol);
    };
    verify(
        &claimant.member,
        &relay_proof_message(claimant.room, &claimant.nonce),
        signature,
    )
    .map_err(|_| RefusalReason::NotAMember)
}

/// A verified `Proof` admits a current member at once; anyone else must offer a genesis or a
/// claim next. Before membership: a deleted id, then the login rule (a room linked to an account
/// that may not act, a device of such an account's group, no owner past the grace).
pub(super) fn proof(
    claimant: &Claimant,
    rules: &Rules<'_>,
    rooms: &mut BTreeMap<RoomId, RoomLog>,
    connection: ConnectionId,
    out: &mut Vec<RelayOutput>,
) -> Verdict {
    // A deleted id is refused where membership is decided, once the proof verifies: nothing
    // about the room reaches an unproven connection and no genesis is ever read (ADR 17n3
    // decision 7).
    if rules.tombstones.contains(&claimant.room) {
        return Err(RefusalReason::Deleted);
    }
    let owner = rules.access.owners.get(&connection).copied();
    rules
        .access
        .proof_refusal(claimant.room, owner, rules.now)?;
    let proven = Stage::Proven {
        room: claimant.room,
        member: claimant.member,
        since_seq: claimant.since_seq,
        nonce: claimant.nonce,
    };
    let Some(log) = rooms.get_mut(&claimant.room) else {
        return Ok(Some(proven));
    };
    if log.keyring().role(&claimant.member).is_some() {
        too_old_for(log, claimant, rules.access)?;
        log.admit(
            connection,
            (claimant.member, claimant.protocol),
            claimant.since_seq,
            out,
        );
        return Ok(Some(Stage::Admitted {
            room: claimant.room,
            nonce: claimant.nonce,
        }));
    }
    // A removed identity that knows nothing of the room (`since_seq` 0) may offer a claim of a
    // new invite and join again (customer 2026-11-09); anything else it sends is refused as
    // removed, and so is a reconnect from a cursor at once.
    if log.keyring().was_removed(&claimant.member) && claimant.since_seq != 0 {
        return Err(RefusalReason::Removed);
    }
    Ok(Some(proven))
}

/// A proven non-member's first keyring entry: a genesis creates the room, a claim joins it.
/// A claim without parents is a probe: the relay checks its invite proof and answers with the
/// keyring, so the joiner can build its real claim on the keyring's heads (Proposal). Nothing
/// reaches a connection that proved neither membership nor an invite.
pub(super) fn genesis_or_claim(
    frame: &ClientFrame,
    claimant: &Claimant,
    rules: Rules<'_>,
    rooms: &mut BTreeMap<RoomId, RoomLog>,
    connection: ConnectionId,
    out: &mut Vec<RelayOutput>,
) -> Verdict {
    let Rules {
        access,
        tombstones,
        now,
    } = rules;
    // A connection proven before the deletion must not create the id again: no entry is decoded.
    if tombstones.contains(&claimant.room) {
        return Err(RefusalReason::Deleted);
    }
    let removed = rooms
        .get(&claimant.room)
        .is_some_and(|log| log.keyring().was_removed(&claimant.member));
    let not_member = if removed {
        RefusalReason::Removed
    } else {
        RefusalReason::NotAMember
    };
    let ClientFrame::Keyring { entry: bytes } = frame else {
        return Err(not_member);
    };
    let entry = Entry::decode(bytes).map_err(|_| RefusalReason::Protocol)?;
    if entry.author != claimant.member {
        return Err(RefusalReason::NotAMember);
    }
    let admitted = Ok(Some(Stage::Admitted {
        room: claimant.room,
        nonce: claimant.nonce,
    }));
    let Some(log) = rooms.get_mut(&claimant.room) else {
        let mut log = genesis(&entry, bytes, claimant.room)?;
        // A required cloud creates no room without an owner, also during the grace; an owner
        // links the room, its write following the keyring's.
        let linked = access.link_genesis(connection, claimant.room)?;
        out.push(RelayOutput::Store(super::StoreOp::Keyring {
            room: claimant.room,
            entry: bytes.clone(),
        }));
        if linked {
            out.push(RelayOutput::Store(super::StoreOp::Links));
        }
        log.admit(
            connection,
            (claimant.member, claimant.protocol),
            claimant.since_seq,
            out,
        );
        rooms.insert(claimant.room, log);
        return admitted;
    };
    let Payload::ClaimInvite {
        invite_id,
        identity,
        proof,
    } = &entry.payload
    else {
        return Err(not_member);
    };
    if identity.member != claimant.member {
        return Err(RefusalReason::NotAMember);
    }
    verify_claim_proof(*invite_id, claimant.room.document_id(), identity, proof)
        .map_err(|_| RefusalReason::NotAMember)?;
    let invite = log
        .keyring()
        .invite(invite_id)
        .ok_or(RefusalReason::NotAMember)?;
    if invite.claimed_by.is_some() && removed {
        return Err(RefusalReason::Removed);
    }
    if invite.claimed_by.is_some_and(|m| m != claimant.member) {
        return Err(RefusalReason::Used);
    }
    if invite.expires <= now.unix_seconds() {
        return Err(RefusalReason::Expired);
    }
    too_old_for(log, claimant, access)?;
    if entry.parents.is_empty() {
        log.send_keyring(connection, out);
        return Ok(None);
    }
    // A claim admits only if the keyring then lists the claimant: a removed device's claim
    // built on heads from before its removal is valid but leaves it removed, and is not stored.
    let keyring = log.candidate(&entry).ok_or(RefusalReason::Protocol)?;
    if keyring.role(&claimant.member).is_none() {
        return Err(not_member);
    }
    log.append_replayed(entry, keyring, bytes, Some(connection), out);
    log.admit(
        connection,
        (claimant.member, claimant.protocol),
        claimant.since_seq,
        out,
    );
    admitted
}

/// A new room from a valid genesis naming this room's document.
fn genesis(entry: &Entry, bytes: &[u8], room: RoomId) -> Result<RoomLog, RefusalReason> {
    if !matches!(entry.payload, Payload::Genesis { .. }) {
        return Err(RefusalReason::NotAMember);
    }
    let keyring =
        Keyring::replay(core::slice::from_ref(entry)).map_err(|_| RefusalReason::Protocol)?;
    if keyring.document_id() != room.document_id() {
        return Err(RefusalReason::Protocol);
    }
    Ok(RoomLog::new(room, entry.clone(), bytes.to_vec(), keyring))
}
