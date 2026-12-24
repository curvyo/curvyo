//! What a client sends on its own account: pushes through the outbox, snapshots, invites and
//! removals.

use curvyo_crypto_core::keyring::{Entry, Keyring, Payload, Role};
use curvyo_crypto_core::{EnvelopeKind, HEADER_LEN, Identity, InviteKey, MemberId, NONCE_LEN};

use super::{ClientSession, Deletion, InviteSecret, SessionError, SessionEvent, State};
use crate::frame::{ClientFrame, MAX_MESSAGE_LEN, PROTOCOL_CLOUD, RecordKind};

/// A push waiting for the relay's answer.
pub(super) struct OutItem {
    pub(super) kind: RecordKind,
    pub(super) plaintext: Vec<u8>,
    pub(super) sent: bool,
    /// The nonce of every envelope sent for it: a catch-up record carrying one of them is this
    /// push stored with its `Ack` lost (ADR 0031 note 2026-12-17).
    pub(super) nonces: Vec<[u8; NONCE_LEN]>,
    /// The cursor when it was sent and may have been stored; `None` while no send of it can be
    /// in the room (not sent yet, or refused by a `Nack`).
    pub(super) sent_at: Option<u64>,
    /// The workspace stream it belongs to, for a tagged push (`push_stream`).
    pub(super) stream: Option<[u8; 16]>,
    /// The tag its last send carried; `None` for an untagged send.
    pub(super) tag_sent: Option<crate::frame::StreamTag>,
}

impl ClientSession {
    /// Queues an update (`Document::export_updates`) and returns its number; it is sealed under
    /// the then current epoch when it is sent (ADR 0031 decision 6a).
    ///
    /// # Errors
    /// `TooLarge` over the message limit; `SnapshotPushed`; `Ended`.
    pub fn push(&mut self, kind: RecordKind, plaintext: Vec<u8>) -> Result<u64, SessionError> {
        self.push_item(kind, None, plaintext)
    }

    pub(super) fn push_item(
        &mut self,
        kind: RecordKind,
        stream: Option<[u8; 16]>,
        plaintext: Vec<u8>,
    ) -> Result<u64, SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if kind == RecordKind::Snapshot {
            return Err(SessionError::SnapshotPushed);
        }
        // Envelope and frame overhead stay far below this margin.
        if plaintext.len() + 1024 > MAX_MESSAGE_LEN {
            return Err(SessionError::TooLarge);
        }
        let client_id = self.next_client_id;
        self.next_client_id += 1;
        self.outbox.insert(
            client_id,
            OutItem {
                kind,
                plaintext,
                sent: false,
                nonces: Vec::new(),
                sent_at: None,
                stream,
                tag_sent: None,
            },
        );
        self.flush()?;
        Ok(client_id)
    }

    /// Seals the replica's state (`container::pack`) as a signed snapshot covering every
    /// record up to `covers_seq`, and uploads it now or on the next connection.
    ///
    /// # Errors
    /// `NoKey` without the current key; `TooLarge`; `NotWhole` in subset mode; `Ended`.
    pub fn upload_snapshot(
        &mut self,
        plaintext: &[u8],
        covers_seq: u64,
    ) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if plaintext.len() + 1024 > MAX_MESSAGE_LEN {
            return Err(SessionError::TooLarge);
        }
        if !self.may_snapshot_whole() {
            return Err(SessionError::NotWhole);
        }
        let envelope = self
            .keys
            .seal(EnvelopeKind::Snapshot, plaintext)?
            .ok_or(SessionError::NoKey)?;
        self.since_snapshot = (0, 0);
        self.snapshot_asked = false;
        self.snapshot_refused = None;
        self.snapshot_len = envelope.len() as u64;
        if self.is_online() {
            self.send(&ClientFrame::Snapshot {
                covers_seq,
                envelope,
            });
            self.snapshot_sent();
        } else {
            self.pending_snapshot = Some((covers_seq, envelope));
        }
        Ok(())
    }

    /// Seals the plaintexts of a workspace snapshot's parts (`split_snapshot`) as signed
    /// snapshot envelopes covering every record up to `covers_seq`, and uploads them as
    /// `SnapshotPart` frames now or on the next connection (ADR 0037 decision 7).
    ///
    /// # Errors
    /// `NoKey` without the current key; `TooLarge` for a part over the message limit;
    /// `NotWhole` in subset mode; `Ended`.
    pub fn upload_snapshot_parts(
        &mut self,
        parts: &[Vec<u8>],
        covers_seq: u64,
    ) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if !self.may_snapshot_whole() {
            return Err(SessionError::NotWhole);
        }
        let envelopes = self.seal_parts(parts)?;
        self.since_snapshot = (0, 0);
        self.snapshot_asked = false;
        self.snapshot_refused = None;
        self.workspace_snapshot = Some(parts.iter().map(|p| p.len() as u64).sum());
        self.snapshot_len = envelopes.iter().map(|e| e.len() as u64).sum();
        if self.is_online() {
            self.send_parts(covers_seq, envelopes);
            self.snapshot_sent();
        } else {
            self.pending_parts = Some((covers_seq, envelopes));
        }
        Ok(())
    }

    /// Seals snapshot parts as signed snapshot envelopes.
    pub(super) fn seal_parts(&mut self, parts: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, SessionError> {
        if parts.iter().any(|part| part.len() + 1024 > MAX_MESSAGE_LEN) {
            return Err(SessionError::TooLarge);
        }
        let mut envelopes = Vec::with_capacity(parts.len());
        for part in parts {
            let envelope = self
                .keys
                .seal(EnvelopeKind::Snapshot, part)?
                .ok_or(SessionError::NoKey)?;
            envelopes.push(envelope);
        }
        Ok(envelopes)
    }

    pub(super) fn send_parts(&mut self, covers_seq: u64, envelopes: Vec<Vec<u8>>) {
        let count = envelopes.len();
        for (index, envelope) in (0_u32..).zip(envelopes) {
            self.send(&ClientFrame::SnapshotPart {
                covers_seq,
                index,
                last: index as usize + 1 == count,
                envelope,
            });
        }
    }

    /// Writes a one-time invite valid until `expires` (seconds since the Unix epoch) and
    /// returns the link's secret (criterion 2). Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline`, `Ended`, `Crypto`.
    pub fn invite(&mut self, expires: u64) -> Result<InviteSecret, SessionError> {
        self.require_admin()?;
        let seed = self.entropy.secret();
        let key = InviteKey::from_seed(&seed)?;
        let entry = self.keys.write(Payload::AddPendingInvite {
            invite_id: key.invite_id(),
            role: Role::Member,
            expires,
        })?;
        self.send_entries(&[entry])?;
        self.event(SessionEvent::KeyringChanged);
        Ok(InviteSecret {
            room: self.room,
            seed,
        })
    }

    /// Adds `identity` as a member with `role` and every epoch key this device holds (ADR 0040
    /// decisions 1 and 5: a paired device, full history). Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember` (this device), `AlreadyMember`, `Offline`, `Ended`, `Crypto`.
    pub fn add_member(&mut self, identity: Identity, role: Role) -> Result<(), SessionError> {
        self.add(identity, role, false)
    }

    /// Adds a device of the maker's `group` like [`add_member`](Self::add_member), also one a
    /// device that ever was in the group removed before (a switch-off, ADR 0040 decision 6),
    /// never one an admin who never was in the group removed ([`may_readmit`](crate::may_readmit), decision 5). The
    /// caller makes sure it is a current group member ([`reconcile`](crate::reconcile)). Admin
    /// only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember` (this device), `AlreadyMember` (also for a device withheld by
    /// that rule), `Offline`, `Ended`, `Crypto`.
    pub fn admit_device(
        &mut self,
        group: &Keyring,
        identity: Identity,
        role: Role,
    ) -> Result<(), SessionError> {
        let readmit = self
            .keys
            .keyring()
            .is_some_and(|keyring| crate::may_readmit(group, keyring, &identity.member));
        self.add(identity, role, readmit)
    }

    fn add(&mut self, identity: Identity, role: Role, readmit: bool) -> Result<(), SessionError> {
        self.require_admin()?;
        let entry = self
            .keys
            .write_addition(identity, role, readmit, &mut self.entropy)?;
        self.send_entries(&[entry])?;
        self.event(SessionEvent::KeyringChanged);
        Ok(())
    }

    /// Removes `member` with a key rotation, then asks for a snapshot under the new epoch
    /// (criterion 32, ADR 0031 decision 6a). Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline`, `Ended`, `Crypto`.
    pub fn remove(&mut self, member: MemberId) -> Result<(), SessionError> {
        self.remove_members(&[member])
    }

    /// Removes every one of `members`, then rotates once and asks for a snapshot under the new
    /// epoch (ADR 0040 decision 5). Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember` (also for an empty list), `Offline`, `Ended`, `Crypto`.
    pub fn remove_members(&mut self, members: &[MemberId]) -> Result<(), SessionError> {
        self.require_admin()?;
        let entries = self.keys.write_removal(members, &mut self.entropy)?;
        self.send_entries(&entries)?;
        self.rotated();
        Ok(())
    }

    /// Writes a `NewEpoch` for the current members (a former member still holds the current
    /// key, ADR 0040 decision 5) and asks for a snapshot under it. Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline`, `Ended`, `Crypto`.
    pub fn rotate(&mut self) -> Result<(), SessionError> {
        self.require_admin()?;
        let entry = self.keys.write_rotation(&mut self.entropy)?;
        self.send_entries(&[entry])?;
        self.rotated();
        Ok(())
    }

    /// This device leaves the room by its own `RemoveMember` (criterion 27, ADR 0041 decision
    /// 2); an admin rotates later. Refused while no other admin would remain (decision 1). The
    /// caller then closes the session; the room's keys stay in the credential store.
    ///
    /// # Errors
    /// `NotAMember`, `LastAdmin`, `Offline`, `Ended`, `Crypto`.
    pub fn leave(&mut self) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if !self.is_online() {
            return Err(SessionError::Offline);
        }
        let me = self.keys.me();
        let keyring = self.keys.keyring().ok_or(SessionError::NotAMember)?;
        if keyring.role(&me).is_none() {
            return Err(SessionError::NotAMember);
        }
        if !crate::admin_remains(keyring, &[me]) {
            return Err(SessionError::LastAdmin);
        }
        let entry = self.keys.write(Payload::RemoveMember { member: me })?;
        self.send_entries(&[entry])?;
        Ok(())
    }

    /// Gives `member` the role `role` by `SetRole` (ADR 0041 decision 1): Make admin, Make
    /// member, and Step down as `set_role(me, Member)`. Any admin may change any role; a
    /// demotion is refused while no other admin would remain. Nothing is written when the role
    /// is already `role`. Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember` (this device or `member`), `LastAdmin`, `Offline`, `Ended`,
    /// `Crypto`.
    pub fn set_role(&mut self, member: MemberId, role: Role) -> Result<(), SessionError> {
        self.require_admin()?;
        let keyring = self.keys.keyring().ok_or(SessionError::NotAMember)?;
        let current = keyring.role(&member).ok_or(SessionError::NotAMember)?;
        if current == role {
            return Ok(());
        }
        if role == Role::Member && !crate::admin_remains(keyring, &[member]) {
            return Err(SessionError::LastAdmin);
        }
        let entry = self.keys.write(Payload::SetRole { member, role })?;
        self.send_entries(&[entry])?;
        self.event(SessionEvent::KeyringChanged);
        Ok(())
    }

    /// Adds a former participant back as a member (ADR 0041 decision 5): no invite, the
    /// identity from [`Keyring::former_participants`], every epoch key this device holds
    /// wrapped to it (ADR 0044 decision 4). No rotation, no role but member. Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember` (this device, or `member` never was a participant),
    /// `AlreadyMember`, `Offline`, `Ended`, `Crypto`.
    pub fn add_back(&mut self, member: MemberId) -> Result<(), SessionError> {
        self.require_admin()?;
        let keyring = self.keys.keyring().ok_or(SessionError::NotAMember)?;
        if keyring.role(&member).is_some() {
            return Err(SessionError::AlreadyMember);
        }
        let identity = keyring
            .former_participants()
            .into_iter()
            .find(|identity| identity.member == member)
            .ok_or(SessionError::NotAMember)?;
        let entry = self
            .keys
            .write_addition(identity, Role::Member, true, &mut self.entropy)?;
        self.send_entries(&[entry])?;
        self.event(SessionEvent::KeyringChanged);
        Ok(())
    }

    /// Asks the server to delete this room with all its data (criterion 12): signs
    /// `"curvyo-delete-room-v1" ‖ room ‖ nonce` with the nonce of this connection's `Challenge`.
    /// The answer is [`SessionEvent::Deleted`] (every device of the room, this one first) or
    /// [`SessionEvent::DeleteFailed`]; the local copy is never touched. Admin only.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline` (also on a protocol 3 fallback), `Ended`.
    pub fn delete_room(&mut self) -> Result<(), SessionError> {
        self.require_admin()?;
        // A relay of protocol 3 refuses the frame: no deletion is offered over a fallback.
        if self.protocol < PROTOCOL_CLOUD {
            return Err(SessionError::Offline);
        }
        let nonce = self.nonce.ok_or(SessionError::Offline)?;
        let signature = self
            .keys
            .identity
            .sign(&crate::relay::delete_room_message(self.room, &nonce));
        self.send(&ClientFrame::DeleteRoom { signature });
        self.deletion = Deletion::Asked;
        Ok(())
    }

    /// A rotation: a whole snapshot under the new epoch, or in subset mode one per stream held
    /// whole, each covering its own cursor (ADR 17n3 note 2026-12-22, a removal in a tagged room).
    fn rotated(&mut self) {
        self.event(SessionEvent::KeyringChanged);
        self.snapshot_everything();
    }

    /// Asks the app for a whole snapshot at the cursor, or in subset mode for one per stream held
    /// whole, each at its own cursor.
    pub(super) fn snapshot_everything(&mut self) {
        if !self.may_snapshot_whole() {
            let whole = self.subset_whole_tags();
            for (stream, covers_seq) in self.tagged.book.held(|tag| whole.contains(tag)) {
                self.event(SessionEvent::StreamSnapshotDue { stream, covers_seq });
            }
            return;
        }
        self.snapshot_asked = true;
        let covers_seq = self.cursor();
        self.event(SessionEvent::SnapshotDue { covers_seq });
    }

    pub(super) fn require_admin(&self) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        // Keyring entries go out at once, so these actions need the connection (Proposal).
        if !self.is_online() {
            return Err(SessionError::Offline);
        }
        let keyring = self.keys.keyring().ok_or(SessionError::NotAMember)?;
        match keyring.role(&self.keys.me()) {
            Some(Role::Admin) => Ok(()),
            Some(Role::Member) => Err(SessionError::NotAdmin),
            None => Err(SessionError::NotAMember),
        }
    }

    /// Sends own entries, each confirmed by the `Pong` after them (ADR 0041 decision 11).
    fn send_entries(&mut self, entries: &[Entry]) -> Result<(), SessionError> {
        for entry in entries {
            entry.encode()?;
        }
        self.send_own(entries);
        Ok(())
    }

    /// Sends every queued push that has not gone out on this connection, sealed now.
    pub(super) fn flush(&mut self) -> Result<(), SessionError> {
        if !self.is_online() || self.full_hold.is_some() {
            return Ok(());
        }
        // Thumbnail puts go before every push of this flush: the list push naming one follows it.
        self.send_thumbnails();
        // A picture goes out alone and its answer comes before anything queued after it: the
        // update that shows it must not be stored while the room refuses the picture, or a member
        // would build a document whose picture never arrives (`specs/yccg-cloud` c1 UX finding 15).
        if self
            .outbox
            .values()
            .any(|item| item.sent && item.kind == RecordKind::Asset)
        {
            return Ok(());
        }
        let ids: Vec<u64> = self
            .outbox
            .iter()
            .filter(|(_, item)| !item.sent)
            .map(|(id, _)| *id)
            .collect();
        for client_id in ids {
            let Some(item) = self.outbox.get(&client_id) else {
                continue;
            };
            let envelope_kind = match item.kind {
                RecordKind::Asset => EnvelopeKind::Asset,
                RecordKind::Update | RecordKind::Snapshot => EnvelopeKind::Update,
            };
            let kind = item.kind;
            let plaintext = item.plaintext.clone();
            // Tags go out only once the room is known to be tagged (`tagged`).
            let tag = item
                .stream
                .filter(|_| self.tags_streams() && self.knows_tagged())
                .map(|stream| crate::stream_tag::stream_tag(self.room, stream));
            let Some(envelope) = self.keys.seal(envelope_kind, &plaintext)? else {
                return Ok(());
            };
            let nonce = envelope_nonce(&envelope);
            self.send(&match tag {
                Some(tag) => ClientFrame::TaggedPush {
                    client_id,
                    kind,
                    tag,
                    envelope,
                },
                None => ClientFrame::Push {
                    client_id,
                    kind,
                    envelope,
                },
            });
            let cursor = self.received_cursor();
            if let Some(item) = self.outbox.get_mut(&client_id) {
                item.tag_sent = tag;
                item.sent = true;
                item.nonces.extend(nonce);
                item.sent_at.get_or_insert(cursor);
            }
            if kind == RecordKind::Asset {
                break;
            }
        }
        Ok(())
    }
}

/// The nonce an envelope was sealed with; `None` for bytes too short to be an envelope.
pub(super) fn envelope_nonce(envelope: &[u8]) -> Option<[u8; NONCE_LEN]> {
    envelope
        .get(HEADER_LEN..HEADER_LEN + NONCE_LEN)
        .and_then(|nonce| nonce.try_into().ok())
}
