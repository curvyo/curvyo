//! The rule that tells which fields of a fixed connector may not change (`specs/crx6` slice 2, ADR
//! crx6 C9), pure.

use crate::config::{ConnectorConfig, ControllerConfig, FlowControl};

/// Why a refused change reads as it does: appended to the field's name.
pub const FIXED_REASON: &str = "fixed to this machine at the connector";

/// The frozen keys of a controller as (key, value) pairs, `kind` first; the homing timeout is not
/// among them. One flat, exhaustive match: a new kind cannot be forgotten.
fn frozen_keys(controller: &ControllerConfig) -> Vec<(&'static str, String)> {
    let flow = |flow: FlowControl| flow.key().to_owned();
    let some = |value: &Option<String>| value.clone().unwrap_or_default();
    match controller {
        ControllerConfig::GrblSerial {
            port,
            baud,
            spindle,
            homing_timeout_s: _,
        } => vec![
            ("kind", "grbl-serial".to_owned()),
            ("port", port.clone()),
            ("baud", baud.to_string()),
            ("spindle", spindle.to_string()),
        ],
        ControllerConfig::GrblTcp {
            host,
            port,
            spindle,
            homing_timeout_s: _,
        } => vec![
            ("kind", "grbl-tcp".to_owned()),
            ("host", host.clone()),
            ("port", port.to_string()),
            ("spindle", spindle.to_string()),
        ],
        ControllerConfig::HpglSerial {
            port,
            baud,
            flow_control,
        } => vec![
            ("kind", "hpgl-serial".to_owned()),
            ("port", port.clone()),
            ("baud", baud.to_string()),
            ("flow_control", flow(*flow_control)),
        ],
        ControllerConfig::GpglUsb { device } => {
            vec![("kind", "gpgl-usb".to_owned()), ("device", some(device))]
        }
        ControllerConfig::LinuxcncRsh { host, port, ini } => vec![
            ("kind", "linuxcnc-rsh".to_owned()),
            ("host", host.clone()),
            ("port", port.to_string()),
            ("ini", some(ini)),
        ],
        ControllerConfig::SmoothieSerial {
            port,
            baud,
            config_file,
        } => vec![
            ("kind", "smoothie-serial".to_owned()),
            ("port", port.clone()),
            ("baud", baud.to_string()),
            ("config_file", config_file.clone()),
        ],
        ControllerConfig::SmoothieTcp {
            host,
            port,
            config_file,
        } => vec![
            ("kind", "smoothie-tcp".to_owned()),
            ("host", host.clone()),
            ("port", port.to_string()),
            ("config_file", config_file.clone()),
        ],
        ControllerConfig::DuetHttp {
            host,
            port,
            config_g,
        } => vec![
            ("kind", "duet-http".to_owned()),
            ("host", host.clone()),
            ("port", port.to_string()),
            ("config_g", some(config_g)),
        ],
        ControllerConfig::Fake {
            lines_per_second,
            alarm_at_line,
        } => vec![
            ("kind", "fake".to_owned()),
            ("lines_per_second", lines_per_second.to_string()),
            (
                "alarm_at_line",
                alarm_at_line.map(|n| n.to_string()).unwrap_or_default(),
            ),
        ],
    }
}

/// The first frozen field that `new` changes against `old`, as its dotted path (`name`,
/// `controller.baud`), or `None` when only editable rows differ. Meant for a connector that is
/// fixed before and after: the caller asks only then.
#[must_use]
pub fn identity_change(old: &ConnectorConfig, new: &ConnectorConfig) -> Option<String> {
    if old.name != new.name {
        return Some("name".to_owned());
    }
    let (before, after) = (frozen_keys(&old.controller), frozen_keys(&new.controller));
    if before.first() != after.first() {
        return Some("controller.kind".to_owned());
    }
    before
        .iter()
        .zip(&after)
        .find(|(a, b)| a != b)
        .map(|(key, _)| format!("controller.{}", key.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DEFAULT_HOMING_TIMEOUT_S, LogLevel};

    fn config(controller: ControllerConfig) -> ConnectorConfig {
        ConnectorConfig {
            format: 10,
            name: "mill".to_owned(),
            owner: Some("Marc".to_owned()),
            listen: None,
            require_home: false,
            log_level: LogLevel::Info,
            advertise: true,
            controller,
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
            fixed: true,
        }
    }

    fn serial(port: &str, baud: u32, spindle: bool, timeout: u32) -> ControllerConfig {
        ControllerConfig::GrblSerial {
            port: port.to_owned(),
            baud,
            spindle,
            homing_timeout_s: timeout,
        }
    }

    fn tcp(host: &str, port: u32) -> ControllerConfig {
        ControllerConfig::GrblTcp {
            host: host.to_owned(),
            port,
            spindle: false,
            homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
        }
    }

    #[test]
    fn crx6_17_identity_change_names_the_first_frozen_field_and_ignores_the_editable_rows() {
        let base = config(serial("/dev/ttyUSB0", 115_200, false, 120));
        let with = |edit: &dyn Fn(&mut ConnectorConfig)| {
            let mut new = base.clone();
            edit(&mut new);
            identity_change(&base, &new)
        };
        // Frozen: name, kind, connection, baud, machine kind.
        assert_eq!(with(&|c| c.name = "other".into()).as_deref(), Some("name"));
        assert_eq!(
            with(&|c| c.controller = serial("/dev/ttyUSB1", 115_200, false, 120)).as_deref(),
            Some("controller.port")
        );
        assert_eq!(
            with(&|c| c.controller = serial("/dev/ttyUSB0", 250_000, false, 120)).as_deref(),
            Some("controller.baud")
        );
        assert_eq!(
            with(&|c| c.controller = serial("/dev/ttyUSB0", 115_200, true, 120)).as_deref(),
            Some("controller.spindle")
        );
        assert_eq!(
            with(&|c| c.controller = tcp("10.0.0.2", 23)).as_deref(),
            Some("controller.kind")
        );
        assert_eq!(
            with(&|c| c.controller = ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None
            })
            .as_deref(),
            Some("controller.kind")
        );
        // Editable: homing timeout, require home, log level, listen, owner, advertise.
        assert_eq!(
            with(&|c| c.controller = serial("/dev/ttyUSB0", 115_200, false, 300)),
            None
        );
        assert_eq!(with(&|c| c.require_home = true), None);
        assert_eq!(with(&|c| c.log_level = LogLevel::Debug), None);
        assert_eq!(with(&|c| c.listen = Some("127.0.0.1:7000".into())), None);
        assert_eq!(with(&|c| c.owner = None), None);
        assert_eq!(with(&|c| c.advertise = false), None);
        assert_eq!(with(&|_| ()), None);
    }

    #[test]
    fn crx6_17_the_network_host_and_port_are_frozen_too() {
        let base = config(tcp("10.0.0.2", 23));
        let mut new = base.clone();
        new.controller = tcp("10.0.0.3", 23);
        assert_eq!(
            identity_change(&base, &new).as_deref(),
            Some("controller.host")
        );
        new.controller = tcp("10.0.0.2", 24);
        assert_eq!(
            identity_change(&base, &new).as_deref(),
            Some("controller.port")
        );
    }
}
