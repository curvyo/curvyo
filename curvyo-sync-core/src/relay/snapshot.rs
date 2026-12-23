//! One stream's newest snapshot in a room, kept as one or more parts, and the parts staged for
//! the next one (ADR 0031 decision 10, ADR 0037 decision 7, ADR 17n3 note 2026-12-22: one per
//! stream tag, the zero tag being the untagged part).

use crate::frame::{ConnectionId, RefusalReason, RoomId};

use super::StoreOp;
use super::bodies::{SnapshotIndex, StreamTag, length_of};

/// The most bytes one room's staged snapshot parts may hold; a part past it is refused with
/// `Protocol` and the staging dropped (Proposal: the room quota default of ADR 17n3 decision 6).
pub const STAGED_BYTES_MAX: u64 = 2 * 1024 * 1024 * 1024;

/// What a room keeps of one stream's snapshots.
#[derive(Debug, Default)]
pub(super) struct Snapshots {
    /// The stream; zero for the untagged part.
    tag: StreamTag,
    /// The newest complete snapshot: the sequence it covers and its parts in order.
    current: Option<(u64, Vec<u32>)>,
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
    parts: Vec<u32>,
}

/// What a staged part led to.
pub(super) enum Staged {
    /// Staged; more parts follow.
    Waiting,
    /// The last part completed a snapshot that replaces the stored one: prune up to `covers`.
    Swapped { covers: u64 },
    /// The last part completed a snapshot older than the stored one; it was dropped.
    Dropped,
    /// The last part completed a snapshot the quotas do not admit; the staged parts were dropped.
    Full,
    /// The part belongs to an upload that started while another connection's was under way;
    /// it was dropped.
    Ignored,
}

impl Snapshots {
    fn restored(tag: StreamTag, current: Option<(u64, Vec<u32>)>) -> Self {
        Self {
            tag,
            current,
            staged: None,
            dropping: Vec::new(),
        }
    }

    /// The stored untagged snapshot of the server's startup scan: the part lengths only.
    pub(super) fn from_index(index: Option<SnapshotIndex>) -> Self {
        Self::restored(StreamTag::default(), index.map(|s| (s.covers_seq, s.parts)))
    }

    /// A tagged stream's stored snapshot of the server's startup scan.
    pub(super) fn tagged(tag: StreamTag, index: SnapshotIndex) -> Self {
        Self::restored(tag, Some((index.covers_seq, index.parts)))
    }

    /// A tagged stream with nothing stored yet.
    pub(super) fn empty(tag: StreamTag) -> Self {
        Self::restored(tag, None)
    }

    /// The bytes `owner` has staged, 0 when another connection (or none) stages.
    pub(super) fn staged_by(&self, owner: ConnectionId) -> u64 {
        self.staged
            .as_ref()
            .filter(|s| s.owner == owner)
            .map_or(0, |s| s.parts.iter().map(|len| u64::from(*len)).sum())
    }

    /// Whether nobody or `owner` stages: a room-wide refusal may then drop the staging.
    pub(super) fn free_or_owned_by(&self, owner: ConnectionId) -> bool {
        self.staged.as_ref().is_none_or(|s| s.owner == owner)
    }

    /// The bytes staged by whoever stages.
    pub(super) fn staged_bytes(&self) -> u64 {
        self.staged
            .as_ref()
            .map_or(0, |s| s.parts.iter().map(|len| u64::from(*len)).sum())
    }

    /// Drops the staging (a room-wide ceiling refused the next part).
    pub(super) fn drop_staging(&mut self, room: RoomId, out: &mut Vec<StoreOp>) {
        self.staged = None;
        out.push(self.drop_op(room));
    }

    fn drop_op(&self, room: RoomId) -> StoreOp {
        if self.tag == StreamTag::default() {
            StoreOp::DropStagedParts { room }
        } else {
            StoreOp::DropTaggedStagedParts {
                room,
                tag: self.tag,
            }
        }
    }

    fn part_op(&self, room: RoomId, covers_seq: u64, index: u32, envelope: Vec<u8>) -> StoreOp {
        if self.tag == StreamTag::default() {
            StoreOp::SnapshotPart {
                room,
                covers_seq,
                index,
                envelope,
            }
        } else {
            StoreOp::TaggedSnapshotPart {
                room,
                tag: self.tag,
                covers_seq,
                index,
                envelope,
            }
        }
    }

    fn parts_op(&self, room: RoomId, covers_seq: u64, count: u32) -> StoreOp {
        if self.tag == StreamTag::default() {
            StoreOp::SnapshotParts {
                room,
                covers_seq,
                count,
            }
        } else {
            StoreOp::TaggedSnapshotParts {
                room,
                tag: self.tag,
                covers_seq,
                count,
            }
        }
    }

    /// The stored snapshot as an index.
    pub(super) fn index(&self) -> Option<SnapshotIndex> {
        self.current.as_ref().map(|(seq, parts)| SnapshotIndex {
            covers_seq: *seq,
            parts: parts.clone(),
        })
    }

    /// The sequence the stored snapshot covers, 0 without one.
    pub(super) fn covers(&self) -> u64 {
        self.current.as_ref().map_or(0, |(seq, _)| *seq)
    }

    /// The bytes of the stored snapshot's parts.
    pub(super) fn bytes(&self) -> u64 {
        self.current.as_ref().map_or(0, |(_, parts)| {
            parts.iter().map(|len| u64::from(*len)).sum()
        })
    }

    /// The stored snapshot.
    pub(super) fn current(&self) -> Option<&(u64, Vec<u32>)> {
        self.current.as_ref()
    }

    /// A single-envelope snapshot (`ClientFrame::Snapshot`): kept when it covers at least the
    /// stored one's records, since a rotation re-seals the same state under a new key (ADR 0031
    /// decision 6a). Returns whether it was kept.
    pub(super) fn replace(&mut self, covers_seq: u64, envelope: &[u8]) -> bool {
        if covers_seq < self.covers() {
            return false;
        }
        self.current = Some((covers_seq, vec![length_of(envelope)]));
        true
    }

    /// One part of a multi-part snapshot from `owner`: its part 0 starts its staging over; the
    /// others must follow in order for the same `covers_seq`; the last swaps the parts in. While
    /// another connection stages, the part is dropped without a refusal: two members may reach
    /// the threshold at once, and the one that loses uploads again at its next threshold. A part
    /// that would take the staged bytes past [`STAGED_BYTES_MAX`] drops the staging and is
    /// refused with `Protocol`. When the last part completes a snapshot that replaces the stored
    /// one, `admits(covers, parts_bytes)` decides whether the quotas admit it; if not, the staged
    /// parts are dropped (ADR 17n3 decision 6).
    pub(super) fn stage(
        &mut self,
        room: RoomId,
        owner: ConnectionId,
        (covers_seq, index, last): (u64, u32, bool),
        envelope: Vec<u8>,
        admits: impl FnOnce(u64, u64) -> bool,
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
        let staged: u64 = staging.parts.iter().map(|len| u64::from(*len)).sum();
        let too_many = staged + envelope.len() as u64 > STAGED_BYTES_MAX;
        if staging.covers != covers_seq || next != index || too_many {
            self.staged = None;
            out.push(self.drop_op(room));
            return Err(RefusalReason::Protocol);
        }
        let length = length_of(&envelope);
        staging.parts.push(length);
        out.push(self.part_op(room, covers_seq, index, envelope));
        if !last {
            return Ok(Staged::Waiting);
        }
        self.finish(room, index, admits, out)
    }

    /// The last part arrived: the staged snapshot is dropped when an older or a quota-refused
    /// one, else swapped in.
    fn finish(
        &mut self,
        room: RoomId,
        index: u32,
        admits: impl FnOnce(u64, u64) -> bool,
        out: &mut Vec<StoreOp>,
    ) -> Result<Staged, RefusalReason> {
        let Some(Staging { covers, parts, .. }) = self.staged.take() else {
            return Err(RefusalReason::Protocol);
        };
        if covers < self.covers() {
            out.push(self.drop_op(room));
            return Ok(Staged::Dropped);
        }
        let bytes: u64 = parts.iter().map(|len| u64::from(*len)).sum();
        if !admits(covers, bytes) {
            out.push(self.drop_op(room));
            return Ok(Staged::Full);
        }
        out.push(self.parts_op(room, covers, index + 1));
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
            out.push(self.drop_op(room));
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
        let staged = snapshots.stage(
            ROOM,
            OWNER,
            (5, 0, false),
            vec![0; 10],
            |_, _| true,
            &mut out,
        );
        assert!(matches!(staged, Ok(Staged::Waiting)));
        // Stand-ins for parts already on disk, up to the ceiling's last byte.
        let near = u32::try_from(STAGED_BYTES_MAX / 2).unwrap();
        let staging = snapshots.staged.as_mut().unwrap();
        staging.parts.push(near);
        staging.parts.push(near - 10);
        out.clear();
        let refused = snapshots.stage(ROOM, OWNER, (5, 3, true), vec![0; 1], |_, _| true, &mut out);
        assert!(matches!(refused, Err(RefusalReason::Protocol)));
        assert_eq!(out, vec![StoreOp::DropStagedParts { room: ROOM }]);
        assert!(snapshots.staged.is_none());
    }

    /// Plan task Q1: a last part the quotas do not admit drops the staged parts and leaves the
    /// stored snapshot as it was; one they admit swaps in with the parts' bytes.
    #[test]
    fn a_last_part_the_quota_refuses_drops_the_staging() {
        let mut snapshots = Snapshots::default();
        let mut out = Vec::new();
        let first = snapshots.stage(
            ROOM,
            OWNER,
            (5, 0, false),
            vec![0; 10],
            |_, _| true,
            &mut out,
        );
        assert!(matches!(first, Ok(Staged::Waiting)));
        out.clear();
        let asked = std::cell::Cell::new((0, 0));
        let last = snapshots.stage(
            ROOM,
            OWNER,
            (5, 1, true),
            vec![0; 5],
            |covers, bytes| {
                asked.set((covers, bytes));
                false
            },
            &mut out,
        );
        assert!(matches!(last, Ok(Staged::Full)));
        assert_eq!(
            asked.get(),
            (5, 15),
            "the covered sequence and all parts' bytes"
        );
        assert_eq!(
            out,
            vec![
                StoreOp::SnapshotPart {
                    room: ROOM,
                    covers_seq: 5,
                    index: 1,
                    envelope: vec![0; 5]
                },
                StoreOp::DropStagedParts { room: ROOM }
            ]
        );
        assert_eq!((snapshots.covers(), snapshots.bytes()), (0, 0));
        assert!(snapshots.staged.is_none());
    }
}
