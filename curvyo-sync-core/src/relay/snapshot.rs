//! A room's newest snapshot, kept as one or more parts, and the parts staged for the next one
//! (ADR 0031 decision 10, ADR 0037 decision 7).

use crate::frame::{ConnectionId, RefusalReason, RoomId};

use super::StoreOp;
use super::bodies::{Body, SnapshotIndex};

/// The most bytes one room's staged snapshot parts may hold; a part past it is refused with
/// `Protocol` and the staging dropped (Proposal: the room quota default of ADR 17n3 decision 6).
pub const STAGED_BYTES_MAX: u64 = 2 * 1024 * 1024 * 1024;

/// What a room keeps of its snapshots.
#[derive(Debug, Default)]
pub(super) struct Snapshots {
    /// The newest complete snapshot: the sequence it covers and its parts in order.
    current: Option<(u64, Vec<Body>)>,
    /// The snapshot being uploaded, by one connection at a time.
    staged: Option<Staging>,
    /// Connections whose upload is being dropped because another one staged first.
    dropping: Vec<ConnectionId>,
}

/// The parts of the snapshot being uploaded.
#[derive(Debug)]
struct Staging {
    /// The connection uploading it; parts of other connections are dropped meanwhile.
    owner: ConnectionId,
    /// Its `covers_seq`.
    covers: u64,
    /// The parts so far.
    parts: Vec<Body>,
}

/// What a staged part led to.
pub(super) enum Staged {
    /// Kept; more parts follow.
    Waiting,
    /// The last part completed a snapshot that replaces the stored one: prune up to `covers`.
    Swapped { covers: u64 },
    /// The last part completed a snapshot older than the stored one; it was dropped.
    Dropped,
    /// The part belongs to an upload that started while another connection's was under way;
    /// it was dropped.
    Ignored,
}

impl Snapshots {
    fn restored(current: Option<(u64, Vec<Body>)>) -> Self {
        Self {
            current,
            staged: None,
            dropping: Vec::new(),
        }
    }

    /// The stored snapshot of a simulator's store: the first part and the others.
    pub(super) fn kept(first: Option<(u64, Vec<u8>)>, rest: Vec<Vec<u8>>) -> Self {
        Self::restored(first.map(|(seq, first)| {
            let mut parts = vec![Body::Kept(first)];
            parts.extend(rest.into_iter().map(Body::Kept));
            (seq, parts)
        }))
    }

    /// The stored snapshot of the server's startup scan: the part lengths only.
    pub(super) fn on_disk(index: Option<SnapshotIndex>) -> Self {
        Self::restored(index.map(|s| {
            let parts = s.parts.into_iter().map(Body::OnDisk).collect();
            (s.covers_seq, parts)
        }))
    }

    /// The covered sequence and the first part's kept bytes.
    pub(super) fn first_part(&self) -> Option<(u64, Vec<u8>)> {
        let (seq, parts) = self.current.as_ref()?;
        Some((*seq, parts.first()?.bytes()))
    }

    /// The kept bytes of the parts after the first.
    pub(super) fn other_parts(&self) -> Vec<Vec<u8>> {
        self.current
            .as_ref()
            .map(|(_, parts)| parts.iter().skip(1).map(Body::bytes).collect())
            .unwrap_or_default()
    }

    /// The stored snapshot as an index.
    pub(super) fn index(&self) -> Option<SnapshotIndex> {
        self.current.as_ref().map(|(seq, parts)| SnapshotIndex {
            covers_seq: *seq,
            parts: parts
                .iter()
                .map(|p| u32::try_from(p.len()).unwrap_or(u32::MAX))
                .collect(),
        })
    }

    /// The sequence the stored snapshot covers, 0 without one.
    pub(super) fn covers(&self) -> u64 {
        self.current.as_ref().map_or(0, |(seq, _)| *seq)
    }

    /// The stored snapshot.
    pub(super) fn current(&self) -> Option<&(u64, Vec<Body>)> {
        self.current.as_ref()
    }

    /// The envelope bytes held in memory: kept parts, current and staged.
    pub(super) fn resident(&self) -> u64 {
        let current = self.current.iter().flat_map(|(_, parts)| parts);
        let staged = self.staged.iter().flat_map(|s| &s.parts);
        current.chain(staged).map(Body::resident).sum()
    }

    /// A single-envelope snapshot (`ClientFrame::Snapshot`): kept when it covers at least the
    /// stored one's records, since a rotation re-seals the same state under a new key (ADR 0031
    /// decision 6a). Returns whether it was kept.
    pub(super) fn replace(&mut self, covers_seq: u64, envelope: Body) -> bool {
        if covers_seq < self.covers() {
            return false;
        }
        self.current = Some((covers_seq, vec![envelope]));
        true
    }

    /// One part of a multi-part snapshot from `owner`: its part 0 starts its staging over; the
    /// others must follow in order for the same `covers_seq`; the last swaps the parts in. While
    /// another connection stages, the part is dropped without a refusal: two members may reach
    /// the threshold at once, and the one that loses uploads again at its next threshold. A part
    /// that would take the staged bytes past [`STAGED_BYTES_MAX`] drops the staging and is
    /// refused with `Protocol`.
    #[allow(
        clippy::too_many_arguments,
        reason = "the room, the sender and the fields of one SnapshotPart frame"
    )]
    pub(super) fn stage(
        &mut self,
        room: RoomId,
        owner: ConnectionId,
        covers_seq: u64,
        index: u32,
        last: bool,
        envelope: Vec<u8>,
        keep: bool,
        out: &mut Vec<StoreOp>,
    ) -> Result<Staged, RefusalReason> {
        let busy = self.staged.as_ref().is_some_and(|s| s.owner != owner);
        if busy && index == 0 && !self.dropping.contains(&owner) {
            self.dropping.push(owner);
        }
        if self.dropping.contains(&owner) {
            if last || !busy && index == 0 {
                self.dropping.retain(|c| *c != owner);
            }
            if busy || index != 0 {
                return Ok(Staged::Ignored);
            }
        }
        if index == 0 {
            self.staged = Some(Staging {
                owner,
                covers: covers_seq,
                parts: Vec::new(),
            });
        }
        let Some(staging) = self.staged.as_mut() else {
            return Err(RefusalReason::Protocol);
        };
        let next = u32::try_from(staging.parts.len()).map_err(|_| RefusalReason::Protocol)?;
        let staged: u64 = staging.parts.iter().map(Body::len).sum();
        let too_many = staged + envelope.len() as u64 > STAGED_BYTES_MAX;
        if staging.covers != covers_seq || next != index || too_many {
            self.staged = None;
            out.push(StoreOp::DropStagedParts { room });
            return Err(RefusalReason::Protocol);
        }
        let body = Body::new(&envelope, keep);
        out.push(StoreOp::SnapshotPart {
            room,
            covers_seq,
            index,
            envelope,
        });
        staging.parts.push(body);
        if !last {
            return Ok(Staged::Waiting);
        }
        let Some(Staging { covers, parts, .. }) = self.staged.take() else {
            return Err(RefusalReason::Protocol);
        };
        if covers < self.covers() {
            out.push(StoreOp::DropStagedParts { room });
            return Ok(Staged::Dropped);
        }
        out.push(StoreOp::SnapshotParts {
            room,
            covers_seq: covers,
            count: index + 1,
        });
        self.current = Some((covers, parts));
        Ok(Staged::Swapped { covers })
    }

    /// `connection` left: its unfinished upload is dropped.
    pub(super) fn forget(
        &mut self,
        room: RoomId,
        connection: ConnectionId,
        out: &mut Vec<StoreOp>,
    ) {
        self.dropping.retain(|c| *c != connection);
        if self.staged.as_ref().is_some_and(|s| s.owner == connection) {
            self.staged = None;
            out.push(StoreOp::DropStagedParts { room });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: RoomId = RoomId([1; 16]);
    const OWNER: ConnectionId = ConnectionId(1);

    /// A2: a part that takes the staged bytes past [`STAGED_BYTES_MAX`] is refused and the
    /// staging dropped (closing "staging has no size limit").
    #[test]
    fn staging_past_the_ceiling_is_refused_and_dropped() {
        let mut snapshots = Snapshots::default();
        let mut out = Vec::new();
        let staged = snapshots.stage(ROOM, OWNER, 5, 0, false, vec![0; 10], false, &mut out);
        assert!(matches!(staged, Ok(Staged::Waiting)));
        // Stand-ins for parts already on disk, up to the ceiling's last byte.
        let near = u32::try_from(STAGED_BYTES_MAX / 2).unwrap();
        let staging = snapshots.staged.as_mut().unwrap();
        staging.parts.push(Body::OnDisk(near));
        staging.parts.push(Body::OnDisk(near - 10));
        out.clear();
        let refused = snapshots.stage(ROOM, OWNER, 5, 3, true, vec![0; 1], false, &mut out);
        assert!(matches!(refused, Err(RefusalReason::Protocol)));
        assert_eq!(out, vec![StoreOp::DropStagedParts { room: ROOM }]);
        assert!(snapshots.staged.is_none());
        assert_eq!(snapshots.resident(), 0);
    }
}
