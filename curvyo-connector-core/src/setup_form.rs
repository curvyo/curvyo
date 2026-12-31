//! The state of a connector's setup form for a viewer: editable, frozen, read-only or absent (`specs/crx6` criterion 10).

use serde::Serialize;

use crate::config::{ConnectorMachine, ControllerConfig, network_address};
use crate::machine_kind::MachineKind;

/// What the member line of a form that only an owner changes says.
pub const OWNER_NEEDED: &str = "Only an owner changes the connector setup.";
/// What the line under the text rows of a controller the form does not edit says.
pub const SET_WITH_CTL: &str = "Set with curvyoctl on this connector";

/// Who looks at the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    /// An app that may change the setup.
    Owner,
    /// An app that may not.
    Member,
    /// An app in front of a connector with no setup yet.
    Maintenance,
    /// An app in front of a connector run with flags: it has no file to set up.
    Foreground,
}

/// Why the form shows text and no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReadOnlyCause {
    /// The viewer is a member.
    OwnerNeeded,
    /// The controller is of a family the form does not edit (HPGL, GP-GL, Smoothieware, Duet,
    /// `LinuxCNC`).
    OtherKind,
}

impl ReadOnlyCause {
    /// The line the form shows for the cause.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::OwnerNeeded => OWNER_NEEDED,
            Self::OtherKind => SET_WITH_CTL,
        }
    }
}

/// What the form is for a viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SetupAccess {
    /// Fields and an Apply.
    Editable,
    /// A fixed machine's owner: name, kind, connection and baud as text, every other row editable
    /// (`specs/crx6` criterion 12).
    Frozen,
    /// Plain text rows and the cause's line.
    ReadOnly {
        /// Why.
        cause: ReadOnlyCause,
    },
    /// No form at all.
    Absent,
}

/// The form's state: a member reads text, another family's controller reads text, a fixed
/// machine's owner reads its identity as text and edits the rest, a foreground connector has no
/// form. `controller` is `None` while the connector has none (maintenance mode).
#[must_use]
pub fn setup_access(
    viewer: Viewer,
    controller: Option<&ControllerConfig>,
    fixed: bool,
) -> SetupAccess {
    match viewer {
        Viewer::Foreground => SetupAccess::Absent,
        Viewer::Member => SetupAccess::ReadOnly {
            cause: ReadOnlyCause::OwnerNeeded,
        },
        Viewer::Maintenance => SetupAccess::Editable,
        Viewer::Owner => match controller {
            Some(controller) if !edits_controller(controller) => SetupAccess::ReadOnly {
                cause: ReadOnlyCause::OtherKind,
            },
            _ if fixed => SetupAccess::Frozen,
            _ => SetupAccess::Editable,
        },
    }
}

/// A number with a comma before every three digits from the right (`115,200`).
#[must_use]
pub fn with_commas(value: u32) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(c);
    }
    text
}

/// The text rows of a fixed machine's frozen values: Name, Machine kind, Controller and Baud rate,
/// each only where the controller has it.
#[must_use]
pub fn frozen_rows(machine: &ConnectorMachine) -> Vec<(&'static str, String)> {
    let kind = MachineKind::of_controller(&machine.controller).word();
    let mut rows = vec![("Name", machine.name.clone())];
    match &machine.controller {
        ControllerConfig::GrblSerial { port, baud, .. } => {
            rows.push(("Machine kind", kind.to_owned()));
            rows.push(("Controller", port.clone()));
            rows.push(("Baud rate", with_commas(*baud)));
        }
        ControllerConfig::GrblTcp { host, port, .. } => {
            rows.push(("Machine kind", kind.to_owned()));
            rows.push((
                "Controller",
                format!("Network machine {}", network_address(host, *port)),
            ));
        }
        other => rows.extend(other_kind_rows(other)),
    }
    rows
}

/// The one line under the frozen rows (`specs/crx6` ux-notes section 6); `machine` is named once
/// the connector has several.
#[must_use]
pub fn fixed_line(name: &str, machine: Option<&str>) -> String {
    let which = machine_option(machine);
    format!("Fixed to this machine at the connector {name} · curvyoctl fixed off{which}")
}

/// ` --machine Router`, quoted where the name has a space; nothing for `None`.
#[must_use]
pub fn machine_option(machine: Option<&str>) -> String {
    match machine {
        Some(name) if name.contains(char::is_whitespace) => format!(" --machine \"{name}\""),
        Some(name) => format!(" --machine {name}"),
        None => String::new(),
    }
}

/// Whether the form edits the controller's family (GRBL or the fake one); the keys of any other
/// are never changed.
#[must_use]
pub const fn edits_controller(controller: &ControllerConfig) -> bool {
    matches!(
        controller,
        ControllerConfig::GrblSerial { .. }
            | ControllerConfig::GrblTcp { .. }
            | ControllerConfig::Fake { .. }
    )
}

/// The "Controller" and "Port" or "Host" text rows of a controller the form does not edit.
#[must_use]
pub fn other_kind_rows(controller: &ControllerConfig) -> Vec<(&'static str, String)> {
    let (name, place) = match controller {
        ControllerConfig::HpglSerial { port, .. } => ("HPGL cutter", Some(("Port", port.clone()))),
        ControllerConfig::GpglUsb { device } => (
            "GP-GL cutter",
            device.clone().map(|device| ("Device", device)),
        ),
        ControllerConfig::SmoothieSerial { port, .. } => {
            ("Smoothieware", Some(("Port", port.clone())))
        }
        ControllerConfig::SmoothieTcp { host, port, .. } => {
            ("Smoothieware", Some(("Host", network_address(host, *port))))
        }
        ControllerConfig::DuetHttp { host, port, .. } => {
            ("Duet", Some(("Host", network_address(host, *port))))
        }
        ControllerConfig::LinuxcncRsh { host, port, .. } => {
            ("LinuxCNC", Some(("Host", network_address(host, *port))))
        }
        ControllerConfig::GrblSerial { port, .. } => ("GRBL", Some(("Port", port.clone()))),
        ControllerConfig::GrblTcp { host, port, .. } => {
            ("GRBL", Some(("Host", network_address(host, *port))))
        }
        ControllerConfig::Fake { .. } => ("Fake controller (no machine)", None),
    };
    let mut rows = vec![("Controller", name.to_owned())];
    rows.extend(place);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DEFAULT_HOMING_TIMEOUT_S, FlowControl};

    fn grbl() -> ControllerConfig {
        ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 115_200,
            spindle: false,
            homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
        }
    }

    fn kinds() -> Vec<(&'static str, ControllerConfig, bool)> {
        vec![
            ("grbl-serial", grbl(), true),
            (
                "grbl-tcp",
                ControllerConfig::GrblTcp {
                    host: "10.0.0.2".into(),
                    port: 23,
                    spindle: true,
                    homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
                },
                true,
            ),
            (
                "fake",
                ControllerConfig::Fake {
                    lines_per_second: 20,
                    alarm_at_line: None,
                    spindle: false,
                },
                true,
            ),
            (
                "hpgl",
                ControllerConfig::HpglSerial {
                    port: "/dev/ttyUSB1".into(),
                    baud: 9_600,
                    flow_control: FlowControl::XonXoff,
                },
                false,
            ),
            ("gpgl", ControllerConfig::GpglUsb { device: None }, false),
            (
                "smoothie",
                ControllerConfig::SmoothieTcp {
                    host: "10.0.0.3".into(),
                    port: 23,
                    config_file: "/sd/config".into(),
                },
                false,
            ),
            (
                "duet",
                ControllerConfig::DuetHttp {
                    host: "duet.local".into(),
                    port: 80,
                    config_g: None,
                },
                false,
            ),
            (
                "linuxcnc",
                ControllerConfig::LinuxcncRsh {
                    host: "127.0.0.1".into(),
                    port: 5007,
                    ini: None,
                },
                false,
            ),
        ]
    }

    #[test]
    fn crx6_10_the_form_state_for_every_viewer_and_controller() {
        let owner_text = SetupAccess::ReadOnly {
            cause: ReadOnlyCause::OwnerNeeded,
        };
        let other = SetupAccess::ReadOnly {
            cause: ReadOnlyCause::OtherKind,
        };
        for (name, controller, edited) in kinds() {
            let owner = setup_access(Viewer::Owner, Some(&controller), false);
            assert_eq!(
                owner,
                if edited { SetupAccess::Editable } else { other },
                "{name}"
            );
            // A member reads text whatever the controller is; nothing else is told apart.
            assert_eq!(
                setup_access(Viewer::Member, Some(&controller), false),
                owner_text
            );
            assert_eq!(
                setup_access(Viewer::Foreground, Some(&controller), false),
                SetupAccess::Absent
            );
        }
        assert_eq!(
            setup_access(Viewer::Maintenance, None, false),
            SetupAccess::Editable
        );
        assert_eq!(
            setup_access(Viewer::Owner, None, false),
            SetupAccess::Editable
        );
        assert_eq!(setup_access(Viewer::Member, None, false), owner_text);
        assert_eq!(
            setup_access(Viewer::Foreground, None, false),
            SetupAccess::Absent
        );
    }

    #[test]
    fn crx6_the_words_of_a_read_only_form_are_the_customers() {
        assert_eq!(
            ReadOnlyCause::OwnerNeeded.text(),
            "Only an owner changes the connector setup."
        );
        assert_eq!(
            ReadOnlyCause::OtherKind.text(),
            "Set with curvyoctl on this connector"
        );
    }

    #[test]
    fn crx6_7_another_family_reads_as_its_kind_and_its_place() {
        let rows = |c: &ControllerConfig| other_kind_rows(c);
        assert_eq!(
            rows(&kinds()[3].1),
            vec![
                ("Controller", "HPGL cutter".to_owned()),
                ("Port", "/dev/ttyUSB1".to_owned())
            ]
        );
        assert_eq!(
            rows(&kinds()[5].1),
            vec![
                ("Controller", "Smoothieware".to_owned()),
                ("Host", "10.0.0.3:23".to_owned())
            ]
        );
        assert_eq!(
            rows(&kinds()[4].1),
            vec![("Controller", "GP-GL cutter".to_owned())]
        );
    }

    #[test]
    fn crx6_12_a_fixed_machine_reads_its_identity_as_text_and_edits_the_rest() {
        for (name, controller, edited) in kinds() {
            let want = if edited {
                SetupAccess::Frozen
            } else {
                SetupAccess::ReadOnly {
                    cause: ReadOnlyCause::OtherKind,
                }
            };
            assert_eq!(
                setup_access(Viewer::Owner, Some(&controller), true),
                want,
                "{name}"
            );
            // A member and a foreground connector are told apart by the viewer alone.
            assert_eq!(
                setup_access(Viewer::Member, Some(&controller), true),
                setup_access(Viewer::Member, Some(&controller), false)
            );
            assert_eq!(
                setup_access(Viewer::Foreground, Some(&controller), true),
                SetupAccess::Absent
            );
        }
    }

    #[test]
    fn crx6_12_the_frozen_rows_and_the_line_are_the_uxs() {
        let mut config = crate::config::ConnectorMachine {
            id: None,
            name: "mill".into(),
            require_home: false,
            controller: ControllerConfig::GrblSerial {
                port: "/dev/ttyUSB0".into(),
                baud: 115_200,
                spindle: true,
                homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
            fixed: true,
        };
        assert_eq!(
            frozen_rows(&config),
            vec![
                ("Name", "mill".to_owned()),
                ("Machine kind", "Mill".to_owned()),
                ("Controller", "/dev/ttyUSB0".to_owned()),
                ("Baud rate", "115,200".to_owned()),
            ]
        );
        config.controller = kinds()[1].1.clone();
        assert_eq!(
            frozen_rows(&config)[1..],
            [
                ("Machine kind", "Mill".to_owned()),
                ("Controller", "Network machine 10.0.0.2:23".to_owned()),
            ]
        );
        assert_eq!(
            fixed_line("mill", None),
            "Fixed to this machine at the connector mill · curvyoctl fixed off"
        );
        assert_eq!(
            fixed_line("Shop", Some("Old router")),
            "Fixed to this machine at the connector Shop · curvyoctl fixed off --machine \"Old router\""
        );
        assert_eq!(machine_option(Some("Router")), " --machine Router");
    }
}
