//! Which acts the pages offer on a connector's machines, with the words of a greyed one
//! (`specs/0177` UX notes 2.5, 2.6, 3.3, 4 and 6).

use serde::{Deserialize, Serialize};

use crate::config::{
    BusyCause, ConfigEdit, ConnectorConfig, ConnectorMachine, DeviceKey, MAX_LABEL, busy_state,
    check_text, device_key,
};
use crate::local_settings::LocalSettings;
use crate::machine_id::MachineId;
use crate::machine_kind::MachineKind;
use crate::machine_list_view::Listed;
use crate::message::State;
use crate::setup_edits::SetupRead;
use crate::setup_form::OWNER_NEEDED;

const NOT_CONNECTED: &str = "Not connected";
const LOCAL_ONLY: &str = "Use the local network for this";
const JOB_RUNNING: &str = "A job is running";

/// Who looks at a connector's list, and the way he reaches it.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListFacts {
    /// This app's role: `Some(false)` is a member, `None` an app without a pairing.
    #[serde(default)]
    pub owner: Option<bool>,
    /// The page runs in a browser.
    #[serde(default)]
    pub browser: bool,
    /// The path is the cloud, over which the connector takes no setup.
    #[serde(default)]
    pub cloud: bool,
    /// The connector answers, or it is this computer's and stopped, where its file takes the edit.
    #[serde(default)]
    pub reachable: bool,
}

/// What a row's right slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Slot {
    /// The trash.
    Trash,
    /// The lock of a fixed machine.
    Lock,
    /// Nothing.
    Empty,
}

/// The acts of one machine row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowControls {
    /// The right slot.
    pub slot: Slot,
    /// Why the trash is greyed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<&'static str>,
    /// The name can be edited.
    pub rename: bool,
}

/// The acts of a machine list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListControls {
    /// The Machine button is there.
    pub add: bool,
    /// Why it is greyed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub add_cause: Option<&'static str>,
    /// The line under the list in its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<&'static str>,
    /// One entry for each machine.
    pub rows: Vec<RowControls>,
}

/// The acts `facts` allow on `machines` (UX notes 2.5): absent for whom they never come, greyed
/// with the cause while a state stands in their way.
#[must_use]
pub fn controls(machines: &[Listed], facts: ListFacts) -> ListControls {
    let editor = facts.owner == Some(true) && !facts.browser;
    let path = if facts.cloud {
        Some(LOCAL_ONLY)
    } else {
        (!facts.reachable).then_some(NOT_CONNECTED)
    };
    let rows = machines.iter().map(|machine| RowControls {
        slot: match (machine.fixed, editor) {
            (true, _) => Slot::Lock,
            (false, true) => Slot::Trash,
            (false, false) => Slot::Empty,
        },
        cause: path
            .or_else(|| removal_cause(machine).map(BusyCause::text))
            .filter(|_| editor && !machine.fixed),
        rename: editor && !machine.fixed && path.is_none(),
    });
    ListControls {
        add: editor,
        add_cause: path.filter(|_| editor),
        line: (facts.owner == Some(false) && !facts.browser).then_some(OWNER_NEEDED),
        rows: rows.collect(),
    }
}

fn removal_cause(machine: &Listed) -> Option<BusyCause> {
    machine
        .state
        .and_then(busy_state)
        .or((machine.waiting > 0).then_some(BusyCause::Waiting))
}

/// What is wrong with the machine name `name` beside the `others` of the connector, in the words
/// of its field (criterion 27).
#[must_use]
pub fn name_fault(name: &str, others: &[String]) -> Option<&'static str> {
    if check_text(name, MAX_LABEL).is_err() {
        return Some("1 to 64 characters");
    }
    if MachineId::has_id_form(name) {
        return Some("A machine id is not a name");
    }
    let taken = name.to_lowercase();
    others
        .iter()
        .any(|other| other.to_lowercase() == taken)
        .then_some("Another machine has this name")
}

/// The preset name of a new machine beside `others`: `wanted`, numbered from 2 when it is taken,
/// or "Machine" with the lowest free number (UX notes 4.2).
#[must_use]
pub fn free_name(wanted: Option<&str>, others: &[String]) -> String {
    let free = |name: &String| name_fault(name, others).is_none();
    let wanted = wanted.map(|name| name.chars().filter(|c| !c.is_control()).collect::<String>());
    let wanted = wanted.map(|name| name.trim().chars().take(MAX_LABEL).collect::<String>());
    if let Some(name) = wanted.as_ref().filter(|name| free(name)) {
        return name.clone();
    }
    let (base, first) = match wanted.filter(|name| !name.is_empty()) {
        Some(name) => (name, 2),
        None => ("Machine".to_owned(), 1),
    };
    // Among one more number than there are other names, one is free.
    (first..=first + others.len())
        .map(|n| {
            let end = format!(" {n}");
            let kept: String = base.chars().take(MAX_LABEL - end.len()).collect();
            format!("{kept}{end}")
        })
        .find(free)
        .unwrap_or(base)
}

/// The device of a machine, as a controller pick needs it to say "Used by".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenDevice {
    /// The machine's id.
    #[serde(default)]
    pub id: String,
    /// Its name.
    pub name: String,
    /// The names of its serial port; empty for a network machine.
    #[serde(default)]
    pub ports: Vec<String>,
    /// Its host and port; `None` for a serial one.
    #[serde(default)]
    pub network: Option<(String, u32)>,
}

/// The devices the machines of `config` drive; the fake controller has none, and a USB cutter is
/// nothing a form picks. `names` gives every name a serial port is listed under.
#[must_use]
pub fn taken_devices(
    config: &ConnectorConfig,
    names: impl Fn(&str) -> Vec<String>,
) -> Vec<TakenDevice> {
    let taken = |machine: &ConnectorMachine| {
        let (ports, network) = match device_key(&machine.controller)? {
            DeviceKey::Serial(port) => {
                let mut ports = names(&port);
                if !ports.contains(&port) {
                    ports.push(port);
                }
                (ports, None)
            }
            DeviceKey::Net(host, port) => (Vec::new(), Some((host, port))),
            DeviceKey::Usb(_) => return None,
        };
        Some(TakenDevice {
            id: machine.id.map(|id| id.to_string()).unwrap_or_default(),
            name: machine.name.clone(),
            ports,
            network,
        })
    };
    config.machines.iter().filter_map(taken).collect()
}

/// "Used by Router" when a machine other than `own` drives the serial port `port`, or the network
/// machine `network` (criterion 15).
#[must_use]
pub fn used_by(
    taken: &[TakenDevice],
    own: &str,
    port: &str,
    network: Option<(&str, u32)>,
) -> Option<String> {
    let wanted = network.map(|(host, port)| DeviceKey::net(host.trim(), port));
    taken
        .iter()
        .filter(|machine| own.is_empty() || machine.id != own)
        .find(|machine| match (&wanted, &machine.network) {
            (Some(wanted), Some((host, port))) => DeviceKey::net(host, *port) == *wanted,
            (None, None) => machine.ports.iter().any(|p| p == port),
            _ => false,
        })
        .map(|machine| format!("Used by {}", machine.name))
}

/// Why an Apply from what the form read to `wanted` must wait: only a change of the machine's
/// rows disturbs its job (UX notes 6.2). `several` machines are told apart.
#[must_use]
pub fn apply_cause(
    from: &SetupRead,
    wanted: &LocalSettings,
    state: State,
    several: bool,
) -> Option<&'static str> {
    from.edits(wanted)
        .iter()
        .find_map(ConfigEdit::disturbs)
        .and_then(|_| busy_state(state))
        .map(|cause| match cause {
            BusyCause::Job if !several => JOB_RUNNING,
            cause => cause.text(),
        })
}

/// What the app knows of its own machines on one connector.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MineFacts {
    /// The machine ids its machines are bound to.
    #[serde(default)]
    pub bound: Vec<String>,
    /// One of them is set to this connector and holds no id.
    #[serde(default)]
    pub open: bool,
    /// The families that are switched on.
    #[serde(default)]
    pub families: Vec<String>,
}

/// The family of the app's own machine for a machine of `kind`.
#[must_use]
pub const fn family_word(kind: MachineKind) -> &'static str {
    match kind {
        MachineKind::Laser => "laser",
        MachineKind::Mill => "cnc",
        MachineKind::Plotter => "plotter",
    }
}

/// Which of `machines` show "Add to my machines" (criterion 61).
#[must_use]
pub fn addable(machines: &[Listed], facts: &MineFacts) -> Vec<bool> {
    // An own machine without an id takes the only one the connector has (criterion 41).
    let taken = facts.open && machines.len() == 1 && facts.bound.is_empty();
    let shows = |machine: &Listed| {
        let family = family_word(MachineKind::of(&machine.kind, machine.spindle));
        !taken
            && !machine.id.is_empty()
            && !facts.bound.contains(&machine.id)
            && facts.families.iter().any(|on| on == family)
    };
    machines.iter().map(shows).collect()
}

/// Where the rows of the Connector program form stand (criterion 48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormParts {
    /// The connector's Name row shows.
    pub name: bool,
    /// Log level is a row of the connector part; otherwise it stands in Advanced.
    pub log_level: bool,
    /// The rows of the machine show.
    pub machine: bool,
}

/// The parts of the form for a connector `here` on this computer, with the Machine pick shown or
/// not, and for a profile whose machine is `unbound`.
#[must_use]
pub const fn form_parts(here: bool, pick: bool, unbound: bool) -> FormParts {
    FormParts {
        name: !here || pick,
        log_level: pick,
        machine: !unbound,
    }
}

#[cfg(test)]
#[path = "machine_list_controls_tests.rs"]
mod tests;
