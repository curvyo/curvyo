//! What stays of a removed machine, `removed/<id>/`: its config, its tool table and the backups of
//! its controller's files, which no machine ever reads again (`specs/0177` MM10, criterion 55).

use std::path::Path;

use curvyo_connector_core::MachineId;

use super::{MACHINE_FILE, MachineDir, kept};
use crate::config_file::sync_dir;
use crate::identity::make_dir;
use crate::record_store::KEPT;

/// The directory of the removed machines, in the state directory.
pub const REMOVED_DIR: &str = "removed";
/// The backups of a controller's files in a machine's folder.
const BACKUPS: &str = "backups";

/// Whether `id` was a machine that is removed.
pub(super) fn holds(state_dir: &Path, id: MachineId) -> bool {
    state_dir.join(REMOVED_DIR).join(id.to_string()).exists()
}

/// Moves what stays of the machine of `dir` to `removed/<id>/` and deletes the rest: queue, job
/// log, tasks. `machine.json` goes last, so a move that stopped is found and finished.
///
/// # Errors
/// The first I/O error.
pub(crate) fn set_aside(state_dir: &Path, dir: &MachineDir) -> std::io::Result<()> {
    if !dir.path.exists() {
        return Ok(());
    }
    let to = state_dir.join(REMOVED_DIR).join(dir.id.to_string());
    make_dir(&to)?;
    let stays = KEPT.iter().map(|r| r.file).chain([BACKUPS, MACHINE_FILE]);
    for name in stays {
        let from = dir.path.join(name);
        if from.exists() {
            std::fs::rename(from, to.join(name))?;
        }
    }
    sync_dir(&to)?;
    std::fs::remove_dir_all(&dir.path)?;
    sync_dir(state_dir)
}

/// The machine folders that no Reset kept and `ids` does not name: a Remove that did not finish,
/// or a machine dropped by hand from `connector.toml`, which means the same (criterion 56).
pub(crate) fn unclaimed_by(
    state_dir: &Path,
    ids: &[MachineId],
) -> std::io::Result<Vec<MachineDir>> {
    let (_, mut live) = kept::and_live(state_dir, true)?;
    live.retain(|dir| !ids.contains(&dir.id));
    Ok(live)
}
