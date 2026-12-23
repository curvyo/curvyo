//! The marker's `room-tagged` file of a synced workspace: this device knows the workspace's room
//! is tagged (relay protocol 5; architect review 1 of c2, should 7). Local sync state: never in
//! `share.json`, never in a document or container; absent means unknown. The file is empty;
//! its presence is the whole fact. A wrong or stale file is harmless (the session's
//! `assume_tagged`), so a damaged one is read as present and nothing here fails a workspace.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::filesystem::write_atomic;
use crate::workspace::{MARKER_DIR, WorkspaceError, io_error};

/// The marker's file that says the workspace's room is tagged.
pub const MARKER_TAGGED_FILE: &str = "room-tagged";

/// Whether the workspace at `root` keeps the fact that its room is tagged.
#[must_use]
pub fn read_room_tagged(root: &Path) -> bool {
    root.join(MARKER_DIR).join(MARKER_TAGGED_FILE).is_file()
}

/// Keeps the fact that the workspace's room at `root` is tagged (an empty file, written
/// atomically; again does no harm). The marker folder must exist.
///
/// # Errors
/// [`WorkspaceError::Io`], also when `root` holds no marker folder.
pub fn mark_room_tagged(root: &Path) -> Result<(), WorkspaceError> {
    let dir = root.join(MARKER_DIR);
    if !dir.is_dir() {
        return Err(io_error(&dir, std::io::Error::from(ErrorKind::NotFound)));
    }
    let path = dir.join(MARKER_TAGGED_FILE);
    write_atomic(&path, b"")
        .map_err(|error| io_error(&path, std::io::Error::other(error.to_string())))
}

/// Forgets the fact (the share ended: a later share is another room).
///
/// # Errors
/// [`WorkspaceError::Io`].
pub(crate) fn forget_room_tagged(root: &Path) -> Result<(), WorkspaceError> {
    let path = root.join(MARKER_DIR).join(MARKER_TAGGED_FILE);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(&path, error)),
    }
}
