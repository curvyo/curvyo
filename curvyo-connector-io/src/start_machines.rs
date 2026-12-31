//! The machines a connector starts with, each in its own folder (`specs/0177` MM7, MM10).

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use curvyo_connector_core::{ConnectorConfig, MachineId};

use crate::admin_log::AdminEvent;
use crate::config_file::{self, ConfigFileError};
use crate::connector::common::Common;
use crate::connector::{Connector, HubMode};
use crate::controllers::controller_for;
use crate::grbl::Timing;
use crate::hub::{ControllerChoice, Hub, HubSettings};
use crate::machine_dir::{self, FolderError, MachineDir};
use crate::ports::Devices;
use crate::server::ServerError;
use crate::state_dir::StateDirError;

/// The connector in `mode` with a hub for each of its machines, the controller each starts with
/// and the terminal's lines. The state lock is held.
///
/// # Errors
/// The first folder or file that cannot be made, a file that puts two machines on one device.
#[allow(clippy::type_complexity)] // the three things one start makes
pub(crate) fn machines_of(
    settings: &HubSettings,
    mut mode: HubMode,
    timing: Timing,
    devices: Devices,
    started: Instant,
) -> Result<(Arc<Connector>, Vec<ControllerChoice>, Receiver<String>), ServerError> {
    if let HubMode::Configured(config) = &mode {
        config
            .check_devices(|port| devices.resolve(port))
            .map_err(|e| bad_file(&settings.state_dir, e.into()))?;
    }
    let folders = claim_folders(&settings.state_dir, &mut mode)?;
    let controllers: Vec<ControllerChoice> = match &mode {
        HubMode::Configured(config) => config
            .machines
            .iter()
            .map(|m| controller_for(&m.controller, timing))
            .collect(),
        HubMode::Maintenance(_) => Vec::new(),
        HubMode::Foreground => vec![settings.controller.clone()],
    };
    let (common, notices) = Common::new(settings, devices);
    let common = Arc::new(common);
    if let HubMode::Configured(config) = &mode {
        finish_removals(&common, config)?;
    }
    let hubs = folders
        .into_iter()
        .zip(&controllers)
        .map(|(folder, choice)| Arc::new(Hub::in_folder(&common, choice.clone(), folder, started)))
        .collect();
    let connector = Connector::of(common, hubs, settings.spki);
    connector.set_mode(mode);
    Ok((Arc::new(connector), controllers, notices))
}

fn io(path: &Path, source: std::io::Error) -> ServerError {
    StateDirError::Io {
        path: path.to_owned(),
        source,
    }
    .into()
}

fn bad_file(state_dir: &Path, source: ConfigFileError) -> ServerError {
    ServerError::Config {
        path: state_dir.join(config_file::CONFIG_FILE),
        source,
    }
}

/// The folder of each machine, under the state lock; a file that lacked an id is written with it
/// (MM3, MM10). A connector without a setup has no machine yet.
fn claim_folders(state_dir: &Path, mode: &mut HubMode) -> Result<Vec<MachineDir>, ServerError> {
    let config = match mode {
        HubMode::Configured(config) => config,
        HubMode::Maintenance(_) => {
            machine_dir::finish_reset(state_dir).map_err(|e| io(state_dir, e))?;
            return Ok(Vec::new());
        }
        HubMode::Foreground => {
            let folder = machine_dir::claim(state_dir).map_err(|e| io(state_dir, e))?;
            crate::identity::make_dir(&folder.path).map_err(|e| io(&folder.path, e))?;
            return Ok(vec![folder]);
        }
    };
    let (folders, unwritten) = match machine_dir::claim_all(state_dir, config) {
        Ok(claimed) => claimed,
        Err(FolderError::Io(e)) => return Err(io(state_dir, e)),
        Err(e @ FolderError::Removed { .. }) => return Err(ServerError::Machine(e)),
    };
    if unwritten {
        config_file::store(state_dir, config).map_err(|e| bad_file(state_dir, e))?;
    }
    Ok(folders)
}

/// Finishes the removal of each machine that `config` does not name: a removal that stopped, or an
/// entry deleted by hand, which means the same (MM10, criterion 56). `admin.log` gets its line
/// unless it has it already.
fn finish_removals(common: &Common, config: &ConnectorConfig) -> Result<(), ServerError> {
    let state_dir = &common.state_dir;
    let ids: Vec<MachineId> = config.machines.iter().filter_map(|m| m.id).collect();
    let left = machine_dir::unclaimed_by(state_dir, &ids).map_err(|e| io(state_dir, e))?;
    for folder in left {
        if !common.admin_log.tells_removal(folder.id) {
            let log = folder.path.join(crate::job_log::JOB_LOG_FILE);
            let event = AdminEvent::MachineRemoved {
                id: folder.id,
                name: folder.file().unwrap_or_default().name,
                head: crate::chained_log::head(&log).ok().flatten(),
                local_file: true,
            };
            common.append_admin("", &event);
        }
        machine_dir::set_aside(state_dir, &folder).map_err(|e| io(&folder.path, e))?;
    }
    Ok(())
}
