//! The setup form of the connector that runs on this computer (`specs/0177` MM17, criterion 58):
//! the same read and Apply as for another computer, on the port it uses now.

use std::path::Path;

use curvyo_connector_core::{ConfigEdit, ConnectorConfig, LocalSettings, MachineId, SetupRead};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::config_file;
use curvyo_connector_io::local_setup::{self, Edited, LocalSetupError};
use curvyo_connector_io::ports::Devices;
use curvyo_connector_io::state_dir::StateDirError;
use tauri::{AppHandle, State};

use crate::connector::client_name;
use crate::connector_dial::{machine_of, open_connector};
use crate::connector_link::LinkError;
use crate::connector_local::state_dir;
use crate::connector_own::address_in_use;
use crate::connector_setup::{
    self as setup, SetupAnswer, edits_of, follow_name, name_holder, refusal,
};
use crate::connector_setup_view::{DeviceOffer, machine_in, owner_view, text_view};
use crate::device_keys::OpenStore;

/// Opens the connector at an address as this app's stored pairing says.
pub(crate) type Open<'a> = &'a dyn Fn(&str) -> Result<Connection, LinkError>;

pub(crate) fn failed(error: LinkError) -> SetupAnswer {
    SetupAnswer::Failed { error }
}

/// The form of the connector running on `dir` for `machine`. An app it has not paired reads the
/// machine's rows as text from the file (criterion 52).
pub(crate) fn read(dir: &Path, machine: Option<MachineId>, open: Open<'_>) -> SetupAnswer {
    match open(&address_in_use(dir)) {
        Ok(mut connection) => setup::read(&mut connection, machine),
        Err(LinkError::NotPaired | LinkError::NoLongerPaired) if local_setup::is_held(dir) => {
            match config_file::load(dir) {
                Ok(Some(config)) => SetupAnswer::Shown {
                    view: text_view(machine_in(&config, machine).ok()),
                },
                Ok(None) => failed(LinkError::InMaintenance),
                Err(e) => failed(LinkError::other(&e)),
            }
        }
        Err(error) => failed(error),
    }
}

/// The edit was made; that its `admin.log` line is missing goes to the app's own output, as other
/// failures that change nothing for the maker do.
pub(crate) fn tell_log_failure(edited: &Edited) {
    if let Some(e) = &edited.log_failure {
        eprintln!("curvyo connector: admin.log was not written: {e}");
    }
}

/// Who takes a change of the connector on this computer.
pub(crate) enum Way {
    /// It does not run: its file has the edits, and is this now.
    File(Box<ConnectorConfig>),
    /// It runs, and this connection to it takes them as from any owner.
    Running(Box<Connection>),
}

/// Changes the connector on this computer by `edits`. The state lock decides the way: free, they go
/// into its file; held, the caller sends them to the running connector. One that holds the lock and
/// does not answer fails the change, and nothing is written.
///
/// # Errors
/// The answer to give.
pub(crate) fn change_here(
    dir: &Path,
    client_name: &str,
    edits: impl FnOnce(&ConnectorConfig) -> Vec<ConfigEdit>,
    open: Open<'_>,
) -> Result<Way, SetupAnswer> {
    match local_setup::edit_config(dir, &Devices::default(), client_name, edits) {
        Ok(edited) => {
            tell_log_failure(&edited);
            Ok(Way::File(Box::new(edited.config)))
        }
        Err(LocalSetupError::State(StateDirError::Locked(_))) => open(&address_in_use(dir))
            .map(|connection| Way::Running(Box::new(connection)))
            .map_err(failed),
        Err(LocalSetupError::Refused { code, text }) => Err(refusal(code, text)),
        Err(e) => Err(failed(LinkError::other(&e))),
    }
}

/// An Apply on this computer, `from` being what the form read.
pub(crate) fn apply(
    dir: &Path,
    client_name: &str,
    from: &SetupRead,
    settings: &LocalSettings,
    open: Open<'_>,
) -> SetupAnswer {
    let edits = match edits_of(from, settings) {
        Ok(edits) => edits,
        Err(answer) => return answer,
    };
    let machine = from.machine.as_ref().map(|m| m.id);
    match change_here(dir, client_name, |_| edits, open) {
        Ok(Way::File(config)) => SetupAnswer::Shown {
            view: owner_view(&config, machine, DeviceOffer::here(Some(&config))),
        },
        Ok(Way::Running(mut connection)) => setup::apply(&mut connection, from, settings),
        Err(answer) => name_holder(answer, || {
            let config = config_file::load(dir).ok()??;
            Some(config.machine(machine?)?.name.clone())
        }),
    }
}

pub(crate) fn dir_of(app: &AppHandle) -> Result<std::path::PathBuf, SetupAnswer> {
    state_dir(app).map_err(|cause| failed(LinkError::other(&cause.text())))
}

/// Opens the form of the connector running on this computer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_setup_read(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    machine_id: Option<String>,
) -> SetupAnswer {
    let dir = match dir_of(&app) {
        Ok(dir) => dir,
        Err(answer) => return answer,
    };
    let id = machine_id.as_deref();
    read(&dir, machine_of(id), &|address| {
        open_connector(&app, &open, (&profile_id, address, id))
    })
}

/// Apply on this computer: `from` is what [`connector_local_setup_read`] gave with the form.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_setup_apply(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    machine_id: Option<String>,
    from: SetupRead,
    settings: LocalSettings,
) -> SetupAnswer {
    let dir = match dir_of(&app) {
        Ok(dir) => dir,
        Err(answer) => return answer,
    };
    let id = machine_id.as_deref();
    let answer = apply(&dir, &client_name(), &from, &settings, &|address| {
        open_connector(&app, &open, (&profile_id, address, id))
    });
    follow_name(&app, &open, (&profile_id, &address_in_use(&dir)), &answer);
    answer
}

#[cfg(test)]
#[path = "connector_local_setup_tests.rs"]
mod tests;
