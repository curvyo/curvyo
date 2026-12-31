//! What the setup form shows of a connector's configuration for one of its machines
//! (`specs/crx6` criteria 5, 7 and 12, `specs/0177` MM17).

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerInfo, JobMode, LocalSettings, MachineId,
    OWNER_NEEDED, ReadOnlyCause, SetupAccess, SetupRead, Viewer, fixed_line, frozen_rows,
    machine_list_controls::{TakenDevice, taken_devices},
    other_kind_rows, setup_access, with_commas,
};
use curvyo_connector_io::ports::Devices;
use serde::Serialize;

use crate::connector_link::LinkError;

/// One text row of a read-only form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SetupRow {
    pub(crate) label: String,
    pub(crate) value: String,
}

impl SetupView {
    /// The connector's name as the answer shows it.
    pub(crate) fn name(&self) -> Option<&str> {
        match self {
            Self::Form { settings, .. } | Self::Fixed { settings, .. } => settings.name.as_deref(),
            Self::Text { rows, .. } => rows
                .iter()
                .find(|r| r.label == "Name")
                .map(|r| r.value.as_str()),
            Self::Absent => None,
        }
    }
}

pub(crate) fn row(label: &str, value: impl Into<String>) -> SetupRow {
    SetupRow {
        label: label.to_owned(),
        value: value.into(),
    }
}

/// What a controller pick offers: the serial ports of the connector's computer, and which devices
/// its machines drive already (`specs/0177` criterion 15).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct DeviceOffer {
    pub(crate) ports: Vec<String>,
    pub(crate) taken: Vec<TakenDevice>,
}

impl DeviceOffer {
    /// Of another computer, whose `ListPorts` named `ports`.
    pub(crate) fn of(config: &ConnectorConfig, ports: Vec<String>) -> Self {
        let taken = taken_devices(config, |_| Vec::new());
        Self { ports, taken }
    }

    /// Of this computer, where the names of one device are told to be one.
    pub(crate) fn here(config: Option<&ConnectorConfig>) -> Self {
        let devices = Devices::default();
        let ports = devices.list();
        let names = |port: &str| {
            let device = devices.resolve(port);
            let same = ports.iter().filter(|p| devices.resolve(p) == device);
            same.cloned().collect()
        };
        let taken = config.map(|c| taken_devices(c, names)).unwrap_or_default();
        Self { ports, taken }
    }
}

/// What the form shows of a connector's setup.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum SetupView {
    /// The fields: the setup as the connector holds it and what its controller pick offers.
    /// `from` without a machine is the connector's part alone (`specs/0177` UX notes 6.1).
    Form {
        settings: Box<LocalSettings>,
        /// What was read, to hand back with an Apply.
        from: Box<SetupRead>,
        #[serde(flatten)]
        devices: DeviceOffer,
    },
    /// A fixed machine: its frozen values as text rows with the line that says why, and the
    /// settings the other rows edit (`specs/crx6` criterion 12).
    Fixed {
        settings: Box<LocalSettings>,
        /// What was read, to hand back with an Apply.
        from: Box<SetupRead>,
        rows: Vec<SetupRow>,
        line: String,
    },
    /// Text rows and the line of the cause (a member, or a controller the form does not edit).
    Text {
        cause: ReadOnlyCause,
        line: &'static str,
        rows: Vec<SetupRow>,
    },
    /// A connector run with flags has no file to set up.
    Absent,
}

/// A member's rows: what the list of machines says, the name alone when no controller is attached.
/// No port is among them: `GetConfig` is the owner's, and the list names none (`specs/0177`
/// criterion 22).
pub(crate) fn member_view(name: &str, controller: Option<&ControllerInfo>) -> SetupView {
    let mut rows = vec![row("Name", name)];
    if let Some(info) = controller {
        match info.mode {
            Some(JobMode::Laser) => rows.push(row("Machine kind", "Laser")),
            Some(JobMode::Spindle) => rows.push(row("Machine kind", "Mill")),
            None => {}
        }
        if let Some(baud) = info.baud {
            rows.push(row("Baud rate", with_commas(baud)));
        }
    }
    SetupView::Text {
        cause: ReadOnlyCause::OwnerNeeded,
        line: OWNER_NEEDED,
        rows,
    }
}

/// The machine of `config` a form for `machine` is about: that one, without an id the only one. The
/// only machine of a file that gives it no id (formats 1 to 11, until the next change) is the one
/// the running connector lists under an id: it can mean no other.
///
/// # Errors
/// [`LinkError::MachineRemoved`] for an id the connector lost, [`LinkError::NoMachinePicked`]
/// without an id where there is not exactly one machine.
pub(crate) fn machine_in(
    config: &ConnectorConfig,
    machine: Option<MachineId>,
) -> Result<&ConnectorMachine, LinkError> {
    match machine {
        Some(id) => config
            .machine(id)
            .or_else(|| config.sole_machine().filter(|m| m.id.is_none()))
            .ok_or(LinkError::MachineRemoved),
        None => config.sole_machine().ok_or(LinkError::NoMachinePicked),
    }
}

fn rows_of(rows: Vec<(&'static str, String)>) -> impl Iterator<Item = SetupRow> {
    rows.into_iter().map(|(label, value)| row(label, value))
}

/// The rows an app that may not change `machine` reads of its file; none without a machine.
pub(crate) fn text_view(machine: Option<&ConnectorMachine>) -> SetupView {
    SetupView::Text {
        cause: ReadOnlyCause::OwnerNeeded,
        line: OWNER_NEEDED,
        rows: machine
            .map(|m| rows_of(frozen_rows(m)).collect())
            .unwrap_or_default(),
    }
}

/// An owner's view of a configuration for `machine` of it, with what a controller pick offers:
/// the connector's part alone for a profile without a machine there, or with a removed one.
pub(crate) fn owner_view(
    config: &ConnectorConfig,
    machine: Option<MachineId>,
    devices: DeviceOffer,
) -> SetupView {
    let machine = machine_in(config, machine).ok();
    let mut settings = LocalSettings::of_machine(config, machine);
    settings.name = Some(config.name.clone());
    let settings = Box::new(settings);
    let from = Box::new(SetupRead::of(config, machine.and_then(|m| m.id)));
    let form = |settings, from| SetupView::Form {
        settings,
        from,
        devices,
    };
    let Some(machine) = machine else {
        return form(settings, from);
    };
    match setup_access(Viewer::Owner, Some(&machine.controller), machine.fixed) {
        SetupAccess::ReadOnly { cause } => {
            let mut rows = vec![row("Name", config.name.clone())];
            rows.extend(rows_of(other_kind_rows(&machine.controller)));
            SetupView::Text {
                cause,
                line: cause.text(),
                rows,
            }
        }
        SetupAccess::Frozen => {
            let several = config.machines.len() > 1;
            SetupView::Fixed {
                settings,
                from,
                rows: rows_of(frozen_rows(machine)).collect(),
                line: fixed_line(&config.name, several.then_some(&machine.name)),
            }
        }
        SetupAccess::Editable | SetupAccess::Absent => form(settings, from),
    }
}
