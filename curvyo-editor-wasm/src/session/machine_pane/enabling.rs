//! When Read and Write are offered, and the cause in words when they are not (S1-C8, UX 1.2).

use serde::Deserialize;

/// What the panel knows of the link and the connector: the cause its own link state gives
/// ("Not paired", "Connection lost", ...), the job machine's state name and the role.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Link {
    /// Why the link cannot be used, `None` when it can.
    #[serde(default)]
    pub cause: Option<String>,
    /// The connector's state name (`Idle`, `Running`, ...), `None` before the first status.
    #[serde(default)]
    pub state: Option<String>,
    /// This client is an owner of the connector.
    #[serde(default)]
    pub owner: bool,
    /// The connector's name, for the lock line; `None` when not known.
    #[serde(default)]
    pub connector: Option<String>,
    /// The machine's name there, when the connector has several (`specs/0177` UX notes 6.4).
    #[serde(default)]
    pub machine: Option<String>,
    /// The connector drives a machine Curvyo does not move (`LinuxCNC`, Smoothieware, Duet): only its
    /// Settings tab is built (`specs/bkdk` UX 1.2, 8.2).
    #[serde(default)]
    pub settings_only: bool,
}

/// The cause the machine's state gives for refusing a settings read, `None` when it is taken.
/// A read is taken wherever the connector takes it (`Idle`, `Receiving`, `Ready`, `Done`,
/// `Alarm`: GRBL answers `$$` in an alarm).
pub(super) fn read_cause(link: &Link) -> Option<String> {
    link.cause.clone().or_else(|| match link.state.as_deref() {
        Some("NoController") => Some("No controller found".to_owned()),
        Some("Running" | "Paused" | "AwaitingLocalStart") => Some("A job is running".to_owned()),
        Some("Homing" | "Jogging" | "Framing" | "Focusing" | "Pulsing") => {
            Some("The machine is moving".to_owned())
        }
        _ => None,
    })
}

/// The cause for refusing a write: the read's, and in addition `Receiving` and `Alarm`.
pub(super) fn write_cause(link: &Link) -> Option<String> {
    read_cause(link).or_else(|| match link.state.as_deref() {
        Some("Receiving") => Some("A job is being received".to_owned()),
        Some("Alarm") => Some("The machine is in Alarm".to_owned()),
        _ => None,
    })
}
