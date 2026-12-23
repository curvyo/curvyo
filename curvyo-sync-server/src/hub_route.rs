//! Which way the hub sends a message: a connection by its first frame, a store write by its room.

use curvyo_sync_core::{ClientFrame, RoomId, StoreOp};

/// What a connection is, by its first message.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Room,
    Pairing,
    Backup,
}

/// The room a write is for; `None` for a backup write.
pub(super) fn op_room(op: &StoreOp) -> Option<RoomId> {
    match op {
        StoreOp::Keyring { room, .. }
        | StoreOp::Record { room, .. }
        | StoreOp::Snapshot { room, .. }
        | StoreOp::SnapshotPart { room, .. }
        | StoreOp::SnapshotParts { room, .. }
        | StoreOp::DropStagedParts { room }
        | StoreOp::TaggedRecord { room, .. }
        | StoreOp::TaggedSnapshotPart { room, .. }
        | StoreOp::TaggedSnapshotParts { room, .. }
        | StoreOp::DropTaggedStagedParts { room, .. }
        | StoreOp::Blob { room, .. }
        | StoreOp::Delete { room }
        | StoreOp::Read { room, .. } => Some(*room),
        StoreOp::Backup(_) | StoreOp::DropBackup { .. } | StoreOp::BackupLinks | StoreOp::Links => {
            None
        }
    }
}

/// What a connection's first message makes it.
pub(super) fn route(bytes: &[u8]) -> Route {
    match ClientFrame::decode(bytes) {
        Ok(ClientFrame::PairOpen | ClientFrame::PairJoin { .. }) => Route::Pairing,
        Ok(ClientFrame::BackupGet { .. } | ClientFrame::BackupBegin { .. }) => Route::Backup,
        _ => Route::Room,
    }
}
