//! `accounts/links.json` on disk (ADR k68q note 2026-12-14 (b2), data format 3): which room is
//! linked to which account. The hub owns it: it writes the file after each change of the relay's
//! link table, because the relay decides admission on its own thread and the accounts task must
//! never be waited for there.
//!
//! The text is `curvyo-account-core`'s. The file is created at the first link, with mode `0600`,
//! through the same temporary file, sync and rename as the other account files.

use std::path::Path;

use curvyo_account_core::links_file::{self, LinksFile};

use crate::accounts_store::{
    SettingsStoreError, dir_of, ensure_dir, read_text, remove_leftover, replace_private,
};
use crate::store::StoreError;

/// The file in `accounts/`.
pub const LINKS_FILE: &str = "links.json";

/// The links under `root`, rooms and backups; none when there is no file. A leftover temporary file of a crashed
/// write is removed: the old file or the new one is there, never a mix.
///
/// # Errors
/// `Store` for a read that fails, `InvalidLinks` for a file that is not valid.
pub(crate) fn load_links(root: &Path) -> Result<LinksFile, SettingsStoreError> {
    let dir = dir_of(root);
    remove_leftover(&dir, LINKS_FILE)?;
    match read_text(&dir, LINKS_FILE)? {
        None => Ok(LinksFile::default()),
        Some((path, text)) => links_file::decode_file(&text)
            .map_err(|source| SettingsStoreError::InvalidLinks { path, source }),
    }
}

/// Writes the links, synced before it returns.
///
/// # Errors
/// `Store` for a failing write; the old file is then still there.
pub(crate) fn save_links(root: &Path, links: &LinksFile) -> Result<(), StoreError> {
    let dir = ensure_dir(root)?;
    replace_private(&dir, LINKS_FILE, links_file::encode_file(links).as_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use curvyo_account_core::AccountId;
    use curvyo_account_core::links_file::{Link, LinkKind, RoomRef};

    use super::*;
    use crate::accounts_store::ACCOUNTS_DIR;
    use crate::store::TEMP_SUFFIX;

    fn link(room: u8, kind: LinkKind) -> Link {
        Link {
            room: RoomRef([room; 16]),
            account: AccountId([7; 16]),
            kind,
            old: false,
        }
    }

    fn file(rooms: Vec<Link>) -> LinksFile {
        LinksFile {
            rooms,
            backups: Vec::new(),
        }
    }

    #[test]
    fn no_file_means_no_links_and_a_read_writes_nothing() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(load_links(root.path()).unwrap(), LinksFile::default());
        assert!(!root.path().join(ACCOUNTS_DIR).exists());
    }

    #[test]
    fn links_are_written_as_the_golden_text_and_read_back() {
        let root = tempfile::tempdir().unwrap();
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/links_v1_two.json");
        let text = fs::read_to_string(golden).unwrap();
        let links = links_file::decode_file(&text).unwrap();
        save_links(root.path(), &links).unwrap();
        let path = root.path().join(ACCOUNTS_DIR).join(LINKS_FILE);
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert_eq!(load_links(root.path()).unwrap(), links);
        let more = file(vec![link(1, LinkKind::Room)]);
        save_links(root.path(), &more).unwrap();
        assert_eq!(load_links(root.path()).unwrap(), more, "replaced whole");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [LINKS_FILE], "no temporary file is left");
    }

    #[test]
    fn backup_links_are_written_as_the_golden_text_and_read_back() {
        let root = tempfile::tempdir().unwrap();
        let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-account-core/tests/fixtures/links_v1_backups.json");
        let text = fs::read_to_string(golden).unwrap();
        let links = links_file::decode_file(&text).unwrap();
        assert_eq!(links.backups.len(), 2);
        save_links(root.path(), &links).unwrap();
        let path = root.path().join(ACCOUNTS_DIR).join(LINKS_FILE);
        assert_eq!(fs::read_to_string(path).unwrap(), text);
        assert_eq!(load_links(root.path()).unwrap(), links);
    }

    /// Crash cases: a half-written temporary file next to the old file is removed and the old file
    /// is read; a damaged file stops the start rather than dropping a link.
    #[test]
    fn a_crashed_write_leaves_the_old_file_and_a_damaged_file_stops_the_start() {
        let root = tempfile::tempdir().unwrap();
        save_links(root.path(), &file(vec![link(1, LinkKind::Group)])).unwrap();
        let dir = root.path().join(ACCOUNTS_DIR);
        let temp = dir.join(format!("{LINKS_FILE}{TEMP_SUFFIX}"));
        fs::write(&temp, "{\"format\": 1, \"lin").unwrap();
        assert_eq!(
            load_links(root.path()).unwrap(),
            file(vec![link(1, LinkKind::Group)])
        );
        assert!(!temp.exists());
        fs::write(dir.join(LINKS_FILE), "{").unwrap();
        assert!(matches!(
            load_links(root.path()),
            Err(SettingsStoreError::InvalidLinks { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_private_and_a_wider_leftover_is_not_reused() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(ACCOUNTS_DIR);
        fs::create_dir(&dir).unwrap();
        let leftover = dir.join(format!("{LINKS_FILE}{TEMP_SUFFIX}"));
        fs::write(&leftover, "old").unwrap();
        fs::set_permissions(&leftover, fs::Permissions::from_mode(0o666)).unwrap();
        save_links(root.path(), &file(vec![link(1, LinkKind::Room)])).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(LINKS_FILE)), 0o600);
    }
}
