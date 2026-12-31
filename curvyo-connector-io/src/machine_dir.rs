//! The folder of one machine under the state directory, `machines/<id>/` (MM10), found or made.

mod kept;
mod removed;

use std::path::{Path, PathBuf};

use curvyo_connector_core::{ConnectorConfig, ConnectorMachine, MachineId};
use ring::rand::{SecureRandom as _, SystemRandom};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config_file::sync_dir;
use crate::identity::{make_dir, write_private};
use crate::job_log::JOB_LOG_FILE;
use crate::job_store::JOBS_DIR;
use crate::record_store::KEPT;
use crate::service_store;

pub(crate) use kept::{finish_reset, keep_records_only, mark_kept};
pub use removed::REMOVED_DIR;
pub(crate) use removed::{set_aside, unclaimed_by};

/// The directory of all machine folders, in the state directory.
pub const MACHINES_DIR: &str = "machines";
/// What a machine folder says about itself, so that it remembers its id (MM3).
pub const MACHINE_FILE: &str = "machine.json";

/// Which machine gets the records a Reset kept (criterion 47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kept {
    /// The first one of the next setup, whatever its name: the connector had one machine.
    Sole,
    /// One of the same name only, in the next setup or later.
    Named,
}

/// `machine.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineFile {
    /// The machine's name.
    pub name: String,
    /// The controller kind.
    pub kind: String,
    /// Set by a Reset: the folder holds only the records, for a machine to come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<Kept>,
}

impl MachineFile {
    /// What `machine` says about itself.
    #[must_use]
    pub fn of(machine: &ConnectorMachine) -> Self {
        Self {
            name: machine.name.clone(),
            kind: machine.controller.kind().to_owned(),
            kept: None,
        }
    }
}

/// The folder of a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineDir {
    /// The machine's id.
    pub id: MachineId,
    /// `machines/<id>`.
    pub path: PathBuf,
}

impl MachineDir {
    /// The folder of the machine `id`.
    #[must_use]
    pub fn of(state_dir: &Path, id: MachineId) -> Self {
        Self {
            id,
            path: state_dir.join(MACHINES_DIR).join(id.to_string()),
        }
    }

    /// Writes `machine.json`.
    ///
    /// # Errors
    /// The I/O error.
    pub fn describe(&self, file: &MachineFile) -> std::io::Result<()> {
        make_dir(&self.path)?;
        let text = serde_json::to_string(file).map_err(std::io::Error::other)?;
        write_private(&self.path.join(MACHINE_FILE), text.as_bytes())?;
        sync_dir(&self.path)
    }

    /// What `machine.json` says, if it is there and readable.
    #[must_use]
    pub fn file(&self) -> Option<MachineFile> {
        let bytes = std::fs::read(self.path.join(MACHINE_FILE)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Whether no machine had a name here yet.
    fn is_new(&self) -> bool {
        self.file().is_none_or(|f| f.name.is_empty())
    }
}

/// Every machine folder, in the order of their ids.
fn folders(state_dir: &Path) -> std::io::Result<Vec<MachineDir>> {
    let entries = match std::fs::read_dir(state_dir.join(MACHINES_DIR)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut ids: Vec<MachineId> = entries
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    ids.sort_by_key(ToString::to_string);
    Ok(ids
        .into_iter()
        .map(|id| MachineDir::of(state_dir, id))
        .collect())
}

/// Where the file `name` of the state directory is: a file of one machine in the machine's
/// folder while there is exactly one, everything else at the root.
#[must_use]
pub fn path_of(state_dir: &Path, name: &str) -> PathBuf {
    let of_a_machine = root_files().any(|n| n == name);
    match folders(state_dir).as_deref() {
        Ok([only]) if of_a_machine => only.path.join(name),
        _ => state_dir.join(name),
    }
}

/// An id nobody has; `None` without randomness from the system.
pub(crate) fn new_id() -> std::io::Result<MachineId> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| std::io::Error::other("no random numbers from the system"))?;
    Ok(MachineId::new(
        uuid::Builder::from_random_bytes(bytes).into_uuid(),
    ))
}

/// A folder of a new machine.
///
/// # Errors
/// No randomness from the system.
pub fn fresh(state_dir: &Path) -> std::io::Result<MachineDir> {
    Ok(MachineDir::of(state_dir, new_id()?))
}

/// A folder that is made up for a start that cannot make one; it names no machine.
#[must_use]
pub fn unnamed(state_dir: &Path) -> MachineDir {
    MachineDir::of(state_dir, MachineId::new(Uuid::nil()))
}

/// Why the machines' folders could not be found or made.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    /// Reading, writing or moving failed, or the system has no random numbers.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The file names a machine by the id of one that was removed.
    #[error(
        "machines[{name}].id: {id} is the id of a removed machine; leave the id out to get a new one"
    )]
    Removed {
        /// The machine's name in the file.
        name: String,
        /// The id.
        id: MachineId,
    },
}

/// The folder of the machine of a connector in foreground mode, called under the state lock
/// before anything is opened: the only one there is, else a fresh one. It has no name, so of the
/// records a Reset kept it takes only those that go to any machine.
///
/// # Errors
/// The first I/O error; a start that cannot move does not go on.
pub fn claim(state_dir: &Path) -> std::io::Result<MachineDir> {
    kept::finish_reset(state_dir)?;
    let (_, mut live) = kept::and_live(state_dir, false)?;
    let dir = if live.len() == 1 {
        live.remove(0)
    } else {
        fresh(state_dir)?
    };
    move_root_files(state_dir, &dir)?;
    if dir.is_new() {
        kept::take(state_dir, &[(&dir, "")])?;
    }
    Ok(dir)
}

/// The folder of each machine of `config`, in its order, called under the state lock before
/// anything is opened: finds its id, gives it to `config`, moves the files of an older connector
/// into the first one (MM3, MM10) and hands on the records a Reset kept. `true` in the second
/// place when `config` got an id its file does not hold yet and has to be written.
///
/// # Errors
/// [`FolderError`]; a start that cannot move does not go on.
pub fn claim_all(
    state_dir: &Path,
    config: &mut ConnectorConfig,
) -> Result<(Vec<MachineDir>, bool), FolderError> {
    for machine in &config.machines {
        if let Some(id) = machine.id
            && removed::holds(state_dir, id)
        {
            let name = machine.name.clone();
            return Err(FolderError::Removed { name, id });
        }
    }
    let (_, live) = kept::and_live(state_dir, true)?;
    let alone = config.machines.len() == 1;
    let mut taken: Vec<MachineId> = config.machines.iter().filter_map(|m| m.id).collect();
    let mut unwritten = false;
    for machine in config.machines.iter_mut().filter(|m| m.id.is_none()) {
        let id = match unclaimed(&live, &taken, &machine.name, (alone, config.format)) {
            Some(dir) => dir.id,
            None => new_id()?,
        };
        unwritten |= config.format >= 12;
        machine.id = Some(id);
        taken.push(id);
    }
    let dirs = settle(state_dir, &config.machines)?;
    Ok((dirs, unwritten))
}

/// Gives every machine of a first setup its id: what the file says is ignored (MM3). A folder
/// that a connector in foreground mode left without a name goes to the first machine.
///
/// # Errors
/// The I/O error, or no randomness from the system.
pub(crate) fn number_first_setup(
    state_dir: &Path,
    machines: &mut [ConnectorMachine],
) -> std::io::Result<()> {
    let (_, live) = kept::and_live(state_dir, false)?;
    let mut unnamed = match live.as_slice() {
        [only] if only.is_new() => Some(only.id),
        _ => None,
    };
    for machine in machines {
        machine.id = Some(match unnamed.take() {
            Some(id) => id,
            None => new_id()?,
        });
    }
    Ok(())
}

/// Makes the folders of `machines`, which all have an id: files of an older connector move into
/// the first one, a new one gets the records a Reset kept for it, then each says whose it is. It
/// can stop anywhere and run again.
///
/// # Errors
/// The first I/O error.
pub(crate) fn settle(
    state_dir: &Path,
    machines: &[ConnectorMachine],
) -> std::io::Result<Vec<MachineDir>> {
    let found: Vec<(MachineDir, &ConnectorMachine)> = machines
        .iter()
        .filter_map(|m| Some((MachineDir::of(state_dir, m.id?), m)))
        .collect();
    if let Some((first, _)) = found.first() {
        move_root_files(state_dir, first)?;
    }
    let new: Vec<(&MachineDir, &str)> = found
        .iter()
        .filter(|(dir, _)| dir.is_new())
        .map(|(dir, m)| (dir, m.name.as_str()))
        .collect();
    kept::take(state_dir, &new)?;
    for (dir, machine) in &found {
        let file = MachineFile::of(machine);
        if dir.file().as_ref() != Some(&file) {
            dir.describe(&file)?;
        }
    }
    Ok(found.into_iter().map(|(dir, _)| dir).collect())
}

/// The folder in `live`, not in `taken`, of a machine called `name` whose file gives no id.
fn unclaimed<'a>(
    live: &'a [MachineDir],
    taken: &[MachineId],
    name: &str,
    (alone, format): (bool, u32),
) -> Option<&'a MachineDir> {
    if let (true, [only]) = (alone, live) {
        // An older format names no id: the only folder is this machine's. A folder made before
        // any setup says no name yet; records may wait in it.
        if format < 12 || only.is_new() {
            return Some(only);
        }
    }
    live.iter()
        .filter(|d| !taken.contains(&d.id))
        .find(|d| d.file().is_some_and(|f| f.name == name))
}

/// The files of one machine that a connector before 0177 kept at the root.
fn root_files() -> impl Iterator<Item = &'static str> {
    let others = [
        JOBS_DIR,
        JOB_LOG_FILE,
        service_store::SERVICE_FILE,
        service_store::DAMAGED_FILE,
        "backups",
        "linuxcnc",
    ];
    let records = KEPT.iter().flat_map(|r| [r.file, r.damaged]);
    others.into_iter().chain(records)
}

/// Renames each file still at the root and not yet in the folder; it can stop anywhere and run
/// again.
fn move_root_files(state_dir: &Path, dir: &MachineDir) -> std::io::Result<()> {
    let waiting: Vec<&str> = root_files()
        .filter(|name| state_dir.join(name).exists() && !dir.path.join(name).exists())
        .collect();
    if waiting.is_empty() {
        return Ok(());
    }
    // `machine.json` first, so that a stopped move finds this folder again.
    if dir.file().is_none() {
        dir.describe(&MachineFile::default())?;
    }
    for name in waiting {
        std::fs::rename(state_dir.join(name), dir.path.join(name))?;
    }
    sync_dir(&dir.path)?;
    sync_dir(state_dir)
}
