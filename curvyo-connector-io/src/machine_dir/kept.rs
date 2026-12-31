//! The records a Reset leaves for a machine to come (`specs/0177` MM10, criterion 47): marked before
//! the wipe, handed on when a machine gets its folder.

use std::path::Path;
use std::time::SystemTime;

use super::{Kept, MACHINE_FILE, MACHINES_DIR, MachineDir, MachineFile, folders, set_aside};
use crate::identity::make_dir;
use crate::job_log::JOB_LOG_FILE;
use crate::record_store::KEPT;

/// The folders a Reset kept, and the others. On a `configured` connector a marked folder with
/// more than the records in it belongs to a Reset that stopped before it deleted
/// `connector.toml`: it is still the machine's.
pub(super) fn and_live(
    state_dir: &Path,
    configured: bool,
) -> std::io::Result<(Vec<MachineDir>, Vec<MachineDir>)> {
    Ok(folders(state_dir)?.into_iter().partition(|dir| {
        dir.file().is_some_and(|f| f.kept.is_some())
            && !(configured && dir.path.join(JOB_LOG_FILE).exists())
    }))
}

/// Hands the kept records on to the `new` machines, given with their names: to the one of the
/// same name, and those that go to any machine else to the first. Of several folders for one
/// machine only the newest is taken, as a whole; the others go to the removed machines, first, so
/// that a take that stopped goes on with the same one.
pub(super) fn take(state_dir: &Path, new: &[(&MachineDir, &str)]) -> std::io::Result<()> {
    let (mut kept, _) = and_live(state_dir, true)?;
    kept.retain(|old| new.iter().all(|(dir, _)| dir.id != old.id));
    kept.sort_by_key(|old| std::cmp::Reverse(marked_at(old)));
    let mut taken: Vec<(MachineDir, &MachineDir)> = Vec::new();
    for old in kept {
        let Some(dir) = heir(&old, new) else { continue };
        if taken.iter().any(|(_, heir)| heir.id == dir.id) {
            set_aside(state_dir, &old)?;
        } else {
            taken.push((old, dir));
        }
    }
    for (old, dir) in taken {
        for record in KEPT {
            let (from, to) = (old.path.join(record.file), dir.path.join(record.file));
            if from.exists() && !to.exists() {
                make_dir(&dir.path)?;
                std::fs::rename(from, to)?;
            }
        }
        if has_record(&old) {
            set_aside(state_dir, &old)?;
        } else {
            std::fs::remove_dir_all(&old.path)?;
        }
    }
    Ok(())
}

/// Which of the `new` machines the kept folder `old` is for, if any.
fn heir<'a>(old: &MachineDir, new: &[(&'a MachineDir, &str)]) -> Option<&'a MachineDir> {
    let file = old.file().unwrap_or_default();
    let same = |name: &str| name.to_lowercase() == file.name.to_lowercase();
    let of_its_name = new.iter().find(|(_, name)| same(name));
    let any = || new.first().filter(|_| file.kept == Some(Kept::Sole));
    of_its_name.or_else(any).map(|(dir, _)| *dir)
}

fn marked_at(dir: &MachineDir) -> SystemTime {
    std::fs::metadata(dir.path.join(MACHINE_FILE))
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn has_record(dir: &MachineDir) -> bool {
    KEPT.iter().any(|r| dir.path.join(r.file).exists())
}

/// The first step of a Reset, before `connector.toml` goes: every machine's folder with a record
/// says for whom it is kept. Folders kept by an earlier Reset stay as they are.
///
/// # Errors
/// The first I/O error.
pub(crate) fn mark_kept(state_dir: &Path) -> std::io::Result<()> {
    let (kept, live) = and_live(state_dir, false)?;
    let mark = if live.len() == 1 && kept.is_empty() {
        Kept::Sole
    } else {
        Kept::Named
    };
    for dir in live.iter().filter(|dir| has_record(dir)) {
        dir.describe(&MachineFile {
            kept: Some(mark),
            ..dir.file().unwrap_or_default()
        })?;
    }
    Ok(())
}

/// Leaves of the marked folders their `machine.json` and the records: the end of a Reset, also of
/// one that stopped after `connector.toml` was gone.
///
/// # Errors
/// The first I/O error.
pub(crate) fn finish_reset(state_dir: &Path) -> std::io::Result<()> {
    for dir in and_live(state_dir, false)?.0 {
        for entry in std::fs::read_dir(&dir.path)?.filter_map(Result::ok) {
            let name = entry.file_name();
            if name == MACHINE_FILE || KEPT.iter().any(|r| name == r.file) {
                continue;
            }
            if entry.path().is_dir() {
                std::fs::remove_dir_all(entry.path())?;
            } else {
                std::fs::remove_file(entry.path())?;
            }
        }
    }
    Ok(())
}

/// What a Reset leaves of the machines: the marked folders with the records, nothing else.
///
/// # Errors
/// The first I/O error.
pub(crate) fn keep_records_only(state_dir: &Path) -> std::io::Result<()> {
    for dir in and_live(state_dir, false)?.1 {
        std::fs::remove_dir_all(&dir.path)?;
    }
    finish_reset(state_dir)?;
    let machines = state_dir.join(MACHINES_DIR);
    let empty = std::fs::read_dir(&machines).is_ok_and(|mut d| d.next().is_none());
    if empty {
        std::fs::remove_dir(machines)?;
    }
    Ok(())
}
