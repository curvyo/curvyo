//! Add, rename and remove a connector's machines from the app (`specs/0177` criteria 26 to 30 and
//! 53): on another computer and on this one, running or stopped.

use std::path::Path;

use curvyo_connector_core::{
    BusyCause, ConfigEdit, ConnectorConfig, LocalSettings, MachineId, MachineSummary, Message,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::config_file;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::connector::client_name;
use crate::connector_dial::open_connector;
use crate::connector_link::LinkError;
use crate::connector_local::LocalMachine;
use crate::connector_local_setup::{Open, Way, change_here, dir_of, failed};
use crate::connector_setup::{
    APPLY_TIMEOUT, SetupAnswer, ask, ask_within, config_of, name_holder, ports_of, refusal,
};
use crate::connector_setup_view::{DeviceOffer, machine_in};
use crate::connector_shared::NO_PROFILE;
use crate::device_keys::OpenStore;

/// One change of the machine list. Without an id it means the only machine of a file that names
/// none yet (formats 1 to 11).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "act", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum ListEdit {
    /// One more machine, with the machine rows of `settings`.
    Add {
        name: String,
        settings: Box<LocalSettings>,
    },
    /// Another display name.
    Rename {
        id: Option<MachineId>,
        from: String,
        to: String,
    },
    /// The machine goes.
    Remove { id: Option<MachineId> },
}

/// The machine list after an edit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum ListNow {
    /// As the running connector tells it.
    Running(Vec<MachineSummary>),
    /// As the file of a stopped one has it.
    File(Vec<LocalMachine>),
}

impl ListEdit {
    /// The edit for the connector that has `config`, which gives the only machine its id.
    fn in_config(&self, config: Option<&ConnectorConfig>) -> Option<ConfigEdit> {
        let id = |id: Option<MachineId>| id.or_else(|| machine_in(config?, None).ok()?.id);
        Some(match self {
            Self::Add { name, settings } => ConfigEdit::Add {
                machine: settings.new_machine(name),
            },
            Self::Rename { id: of, from, to } => ConfigEdit::Rename {
                id: id(*of)?,
                from: from.clone(),
                to: to.clone(),
            },
            Self::Remove { id: of } => ConfigEdit::Remove { id: id(*of)? },
        })
    }

    /// A value the add form refuses.
    fn refused(&self) -> Option<SetupAnswer> {
        let Self::Add { settings, .. } = self else {
            return None;
        };
        settings.issue().map(|issue| SetupAnswer::Refused {
            field: None,
            text: issue.start_cause().to_owned(),
        })
    }

    /// `answer` in the words of the row (UX notes 3.4): a cause without the machine's name, the
    /// machine that has the device of a new one.
    fn in_row_words(&self, answer: SetupAnswer) -> SetupAnswer {
        match answer {
            SetupAnswer::Busy { text } => SetupAnswer::Busy {
                text: BusyCause::named_in(&text).map_or(text, |cause| cause.text().to_owned()),
            },
            other => name_holder(other, || match self {
                Self::Add { name, .. } => Some(name.clone()),
                _ => None,
            }),
        }
    }
}

/// The edit on an open, logged-in connection.
pub(crate) fn edit(connection: &mut Connection, edit: &ListEdit) -> SetupAnswer {
    let Some(change) = edit.in_config(None) else {
        return SetupAnswer::Changed;
    };
    if let Some(answer) = edit.refused() {
        return answer;
    }
    let edits = vec![change];
    let answer = match ask_within(connection, &Message::EditConfig { edits }, APPLY_TIMEOUT) {
        Ok(Message::ConfigApplied { added, .. }) => SetupAnswer::Edited {
            added: added.first().map(|m| m.id),
            machines: match ask(connection, &Message::GetMachines) {
                Ok(Message::Machines { machines }) => Some(ListNow::Running(machines)),
                _ => None,
            },
        },
        Ok(Message::Error { code, message }) => refusal(code, message),
        Ok(other) => failed(LinkError::other(&format!("{other:?}"))),
        Err(answer) => answer,
    };
    edit.in_row_words(answer)
}

/// The edit on this computer: in the file of a stopped connector, over the wire to a running one.
pub(crate) fn edit_here(
    dir: &Path,
    client_name: &str,
    list: &ListEdit,
    open: Open<'_>,
) -> SetupAnswer {
    if let Some(answer) = list.refused() {
        return answer;
    }
    let mut known = true;
    let edits = |config: &ConnectorConfig| {
        let change = list.in_config(Some(config));
        known = change.is_some();
        change.into_iter().collect()
    };
    match change_here(dir, client_name, edits, open) {
        Ok(Way::Running(mut connection)) => edit(&mut connection, list),
        Ok(Way::File(_)) if !known => SetupAnswer::Changed,
        Ok(Way::File(config)) => SetupAnswer::Edited {
            added: matches!(list, ListEdit::Add { .. })
                .then(|| config.machines.last()?.id)
                .flatten(),
            machines: Some(ListNow::File(LocalMachine::all(dir, &config))),
        },
        Err(answer) => list.in_row_words(answer),
    }
}

/// What the controller pick of a new machine offers on an open connection of an owner.
pub(crate) fn devices(connection: &mut Connection) -> SetupAnswer {
    let read = config_of(connection).and_then(|c| Ok((ports_of(connection)?, c)));
    match read {
        Ok((ports, config)) => SetupAnswer::Devices {
            devices: DeviceOffer::of(&config, ports),
        },
        Err(answer) => answer,
    }
}

/// Edits the machine list of the connector `profile_id` is paired with at `address`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_list_edit(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    change: ListEdit,
) -> SetupAnswer {
    match open_connector(&app, &open, (&profile_id, &address, None)) {
        Ok(mut connection) => edit(&mut connection, &change),
        Err(error) => failed(error),
    }
}

/// Edits the machine list of the connector on this computer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_list_edit(
    app: AppHandle,
    open: State<'_, OpenStore>,
    change: ListEdit,
) -> SetupAnswer {
    let dir = match dir_of(&app) {
        Ok(dir) => dir,
        Err(answer) => return answer,
    };
    edit_here(&dir, &client_name(), &change, &|address| {
        open_connector(&app, &open, (NO_PROFILE, address, None))
    })
}

/// The ports of the computer `address` names and the devices its machines drive.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_devices(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
) -> SetupAnswer {
    match open_connector(&app, &open, (&profile_id, &address, None)) {
        Ok(mut connection) => devices(&mut connection),
        Err(error) => failed(error),
    }
}

/// The ports of this computer, detected afresh, and the devices its connector's machines drive.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_devices(app: AppHandle) -> SetupAnswer {
    match dir_of(&app) {
        Ok(dir) => SetupAnswer::Devices {
            devices: DeviceOffer::here(config_file::load(&dir).ok().flatten().as_ref()),
        },
        Err(answer) => answer,
    }
}

#[cfg(test)]
#[path = "connector_machines_tests.rs"]
mod tests;
