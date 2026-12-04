//! The connector's configuration (`connector.toml`, `ApplyConfig`) and its validation, pure.

use core::net::SocketAddr;

use serde::{Deserialize, Serialize};

use crate::count::count;

/// The format this build writes; it reads every format from 1 up to it. 2 since `specs/0159`
/// slice 9 (the kinds `hpgl-serial` and `gpgl-usb`, `flow_control`; adrs PL30).
pub const CONFIG_FORMAT: u32 = 2;
/// The longest connector name and owner label, in characters (A16).
pub const MAX_LABEL: usize = 64;
/// The longest client name, in characters (A16).
pub const MAX_CLIENT_NAME: usize = 32;
/// The longest serial port path, in bytes.
pub const MAX_PORT_BYTES: usize = 255;
/// The highest baud rate (`specs/0127` G1).
pub const MAX_BAUD: u32 = 4_000_000;
/// The highest pace of the fake controller.
pub const MAX_LINES_PER_SECOND: u32 = 10_000;
/// The baud rate a `grbl-serial` controller without `baud` gets.
pub const DEFAULT_BAUD: u32 = 115_200;
/// The baud rate an `hpgl-serial` controller without `baud` gets (`specs/0159` criterion 93).
pub const DEFAULT_HPGL_BAUD: u32 = 9_600;
/// The pace a fake controller without `lines_per_second` gets.
pub const DEFAULT_LINES_PER_SECOND: u32 = 20;
/// The homing timeout a `grbl-serial` controller without `homing_timeout_s` gets, in seconds
/// (`specs/0142` HC2).
pub const DEFAULT_HOMING_TIMEOUT_S: u32 = 120;
/// The range of `controller.homing_timeout_s` in seconds: 0 is refused, a cap that can never
/// fire is as bad as none (`specs/0142` HC2).
pub const HOMING_TIMEOUT_S: core::ops::RangeInclusive<u32> = 10..=3600;

/// How much of the connector's stdout journal is printed (ADR 0107 decision 8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Only what went wrong.
    Error,
    /// Also what was refused or is not as expected.
    Warn,
    /// Today's output, byte for byte.
    #[default]
    Info,
    /// Also each connection and the controller's exchange outside a job.
    Debug,
}

impl LogLevel {
    /// Whether a line of level `line` is printed at this level.
    #[must_use]
    pub fn shows(self, line: LogLevel) -> bool {
        line <= self
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
    fn is_default(&self) -> bool {
        *self == Self::Info
    }
}

/// What one connector is set up as (ADR 0071 decision 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorConfig {
    /// Always [`CONFIG_FORMAT`].
    pub format: u32,
    /// The connector's name: what `Welcome` carries and `curvyoctl` calls it.
    pub name: String,
    /// The owner label ("Marc's workshop"), shown as "Belongs to".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Where to listen, `addr:port`; counts from the next start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// A job's `Start` and a restart from a line are refused until the controller has been
    /// homed since the connector identified it (ADR 0107 decision 7); left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_home: bool,
    /// How much of the stdout journal is printed; left out at `info`.
    #[serde(default, skip_serializing_if = "LogLevel::is_default")]
    pub log_level: LogLevel,
    /// The controller.
    pub controller: ControllerConfig,
}

/// The controller of a configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ControllerConfig {
    /// GRBL on a serial port.
    GrblSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_baud")]
        baud: u32,
        /// The machine drives a spindle (a CNC router): laser mode off is expected and jobs of
        /// spindle mode are taken (`specs/0161` criterion 101, the `--spindle` flag); left out
        /// when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spindle: bool,
        /// Seconds the controller may take to answer a homing cycle before it counts as lost;
        /// left out at [`DEFAULT_HOMING_TIMEOUT_S`].
        #[serde(
            default = "default_homing_timeout",
            skip_serializing_if = "is_default_homing_timeout"
        )]
        homing_timeout_s: u32,
    },
    /// An HPGL cutter on a serial port (`specs/0159` criterion 93).
    HpglSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_hpgl_baud")]
        baud: u32,
        /// How the cutter holds the stream.
        #[serde(default)]
        flow_control: FlowControl,
    },
    /// A GP-GL cutter (Silhouette, Graphtec) on USB (`specs/0159` criterion 93).
    GpglUsb {
        /// The device as `vendor:product` in hex (`0b4d:1137`); absent: the first known one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device: Option<String>,
    },
    /// The fake controller: nothing moves.
    Fake {
        /// Its pace.
        #[serde(default = "default_pace")]
        lines_per_second: u32,
        /// The line at which it raises an alarm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alarm_at_line: Option<u32>,
    },
}

/// How a serial cutter holds the stream (`specs/0159` criterion 93).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlowControl {
    /// The cutter sends XOFF (0x13) and XON (0x11).
    #[default]
    XonXoff,
    /// The cutter holds CTS low; the operating system waits.
    RtsCts,
}

impl FlowControl {
    /// Its name in `connector.toml`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::XonXoff => "xon-xoff",
            Self::RtsCts => "rts-cts",
        }
    }
}

/// The USB vendor and product id of `device` (`0b4d:1137`), or `None` when it is not two
/// four-digit hex numbers.
#[must_use]
pub fn usb_ids(device: &str) -> Option<(u16, u16)> {
    let (vendor, product) = device.split_once(':')?;
    let hex = |part: &str| {
        (part.len() == 4)
            .then(|| u16::from_str_radix(part, 16).ok())
            .flatten()
    };
    Some((hex(vendor)?, hex(product)?))
}

fn default_baud() -> u32 {
    DEFAULT_BAUD
}

fn default_hpgl_baud() -> u32 {
    DEFAULT_HPGL_BAUD
}

fn default_homing_timeout() -> u32 {
    DEFAULT_HOMING_TIMEOUT_S
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_default_homing_timeout(seconds: &u32) -> bool {
    *seconds == DEFAULT_HOMING_TIMEOUT_S
}

fn default_pace() -> u32 {
    DEFAULT_LINES_PER_SECOND
}

/// A field of a configuration that breaks a rule; `field` is a dotted path (`controller.baud`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {reason}")]
pub struct ConfigError {
    /// The dotted path of the field.
    pub field: String,
    /// The rule, as a fact ("0 is not from 1 to 4,000,000").
    pub reason: String,
}

fn fault(field: &str, reason: String) -> ConfigError {
    ConfigError {
        field: field.to_owned(),
        reason,
    }
}

/// Checks a label or name: 1 to `max` characters, no control character.
///
/// # Errors
/// The broken rule, as a fact.
pub fn check_text(value: &str, max: usize) -> Result<(), String> {
    if value.is_empty() {
        return Err("is empty".to_owned());
    }
    if value.chars().count() > max {
        return Err(format!("has more than {max} characters"));
    }
    if value.chars().any(char::is_control) {
        return Err("has a control character".to_owned());
    }
    Ok(())
}

/// Checks a client name: 1 to [`MAX_CLIENT_NAME`] characters, no control character.
///
/// # Errors
/// The broken rule, as a fact.
pub fn check_client_name(name: &str) -> Result<(), String> {
    check_text(name, MAX_CLIENT_NAME)
}

fn check_range(field: &str, value: u32, low: u32, high: u32) -> Result<(), ConfigError> {
    if (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(fault(
            field,
            format!(
                "{} is not from {} to {}",
                count(value),
                count(low),
                count(high)
            ),
        ))
    }
}

impl ConnectorConfig {
    /// Checks every rule of A16.
    ///
    /// # Errors
    /// The first field that breaks a rule.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.format > CONFIG_FORMAT {
            return Err(fault(
                "format",
                format!(
                    "{} was written by a newer version (this one reads 1 to {CONFIG_FORMAT})",
                    self.format
                ),
            ));
        }
        if self.format == 0 {
            return Err(fault("format", "0 is not from 1 to 2".to_owned()));
        }
        check_text(&self.name, MAX_LABEL).map_err(|r| fault("name", r))?;
        if let Some(owner) = &self.owner {
            check_text(owner, MAX_LABEL).map_err(|r| fault("owner", r))?;
        }
        if let Some(listen) = &self.listen
            && listen.parse::<SocketAddr>().is_err()
        {
            return Err(fault(
                "listen",
                format!("{listen} is not an address and port"),
            ));
        }
        self.controller.validate()
    }

    /// The listen address, when the configuration names a valid one.
    #[must_use]
    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.listen.as_deref().and_then(|l| l.parse().ok())
    }
}

fn check_port(port: &str) -> Result<(), ConfigError> {
    if port.is_empty() {
        return Err(fault("controller.port", "is empty".to_owned()));
    }
    if port.len() > MAX_PORT_BYTES {
        return Err(fault(
            "controller.port",
            format!("has more than {MAX_PORT_BYTES} bytes"),
        ));
    }
    if port.chars().any(char::is_control) {
        return Err(fault(
            "controller.port",
            "has a control character".to_owned(),
        ));
    }
    Ok(())
}

impl ControllerConfig {
    fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Self::GrblSerial {
                port,
                baud,
                homing_timeout_s,
                ..
            } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)?;
                check_range(
                    "controller.homing_timeout_s",
                    *homing_timeout_s,
                    *HOMING_TIMEOUT_S.start(),
                    *HOMING_TIMEOUT_S.end(),
                )
            }
            Self::HpglSerial { port, baud, .. } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)
            }
            Self::GpglUsb { device } => match device {
                Some(device) if usb_ids(device).is_none() => Err(fault(
                    "controller.device",
                    format!("{device} is not vendor:product in hex (0b4d:1137)"),
                )),
                _ => Ok(()),
            },
            Self::Fake {
                lines_per_second,
                alarm_at_line,
            } => {
                check_range(
                    "controller.lines_per_second",
                    *lines_per_second,
                    1,
                    MAX_LINES_PER_SECOND,
                )?;
                match alarm_at_line {
                    Some(0) => Err(fault(
                        "controller.alarm_at_line",
                        "0 is not at least 1".to_owned(),
                    )),
                    _ => Ok(()),
                }
            }
        }
    }

    /// The controller in words: "GRBL on /dev/ttyUSB0, 115200 baud" or "Fake controller:
    /// nothing moves" (UX notes 4.3).
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::GrblSerial {
                port,
                baud,
                spindle: false,
                ..
            } => format!("GRBL on {port}, {baud} baud"),
            Self::GrblSerial { port, baud, .. } => {
                format!("GRBL on {port}, {baud} baud, spindle (CNC)")
            }
            Self::HpglSerial {
                port,
                baud,
                flow_control,
            } => format!("HPGL cutter on {port}, {baud} baud, {}", flow_control.key()),
            Self::GpglUsb { device: Some(d) } => format!("GP-GL cutter on USB {d}"),
            Self::GpglUsb { device: None } => "GP-GL cutter on USB".to_owned(),
            Self::Fake { .. } => "Fake controller: nothing moves".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake() -> ConnectorConfig {
        ConnectorConfig {
            format: 1,
            name: "workshop-laser".to_owned(),
            owner: Some("Marc".to_owned()),
            listen: None,
            require_home: false,
            log_level: LogLevel::Info,
            controller: ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
            },
        }
    }

    #[test]
    fn serde_refuses_an_unknown_field_inside_a_tagged_variant() {
        let text = r#"{"format":1,"name":"a","controller":{"kind":"fake","pace":3}}"#;
        assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
        let text = r#"{"format":1,"name":"a","colour":"red","controller":{"kind":"fake"}}"#;
        assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
        let text = r#"{"format":1,"name":"a","controller":{"kind":"fake"}}"#;
        let config: ConnectorConfig = serde_json::from_str(text).unwrap();
        assert_eq!(
            config.controller,
            ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None
            }
        );
    }

    #[test]
    fn the_rules_name_the_field_and_the_value() {
        assert_eq!(fake().validate(), Ok(()));
        let mut c = fake();
        c.controller = ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 0,
            spindle: false,
            homing_timeout_s: 120,
        };
        assert_eq!(
            c.validate().unwrap_err().to_string(),
            "controller.baud: 0 is not from 1 to 4,000,000"
        );
        let mut c = fake();
        c.name = "x".repeat(65);
        assert_eq!(
            c.validate().unwrap_err().to_string(),
            "name: has more than 64 characters"
        );
        c.name = "x".repeat(64);
        assert_eq!(c.validate(), Ok(()));
        let mut c = fake();
        c.listen = Some("nowhere".into());
        assert_eq!(c.validate().unwrap_err().field, "listen");
        c.listen = Some("[::]:7447".into());
        assert_eq!(c.validate(), Ok(()));
        assert_eq!(c.listen_addr().unwrap().port(), 7447);
    }

    #[test]
    fn format_two_adds_the_cutter_kinds_and_format_one_reads_unchanged() {
        let one = r#"{"format":1,"name":"a","controller":{"kind":"grbl-serial","port":"/dev/x"}}"#;
        let config: ConnectorConfig = serde_json::from_str(one).unwrap();
        assert_eq!(config.validate(), Ok(()));
        let hpgl = r#"{"format":2,"name":"a","controller":{"kind":"hpgl-serial","port":"/dev/x"}}"#;
        let config: ConnectorConfig = serde_json::from_str(hpgl).unwrap();
        assert_eq!(
            config.controller,
            ControllerConfig::HpglSerial {
                port: "/dev/x".into(),
                baud: 9_600,
                flow_control: FlowControl::XonXoff,
            }
        );
        let rts = r#"{"kind":"hpgl-serial","port":"/dev/x","flow_control":"rts-cts"}"#;
        assert!(matches!(
            serde_json::from_str::<ControllerConfig>(rts).unwrap(),
            ControllerConfig::HpglSerial {
                flow_control: FlowControl::RtsCts,
                ..
            }
        ));
        let usb =
            r#"{"format":2,"name":"a","controller":{"kind":"gpgl-usb","device":"0b4d:1137"}}"#;
        let config: ConnectorConfig = serde_json::from_str(usb).unwrap();
        assert_eq!(config.validate(), Ok(()));
        assert_eq!(usb_ids("0b4d:1137"), Some((0x0b4d, 0x1137)));
        assert_eq!(usb_ids("0b4d-1137"), None);
        let mut newer = config;
        newer.format = 3;
        assert_eq!(
            newer.validate().unwrap_err().to_string(),
            "format: 3 was written by a newer version (this one reads 1 to 2)"
        );
    }

    #[test]
    fn client_names_are_one_to_thirty_two_characters_without_control_characters() {
        assert!(check_client_name("Phone").is_ok());
        assert!(check_client_name(&"ä".repeat(32)).is_ok());
        assert!(check_client_name(&"a".repeat(33)).is_err());
        assert!(check_client_name("").is_err());
        assert!(check_client_name("a\tb").is_err());
    }

    #[test]
    fn the_controller_in_words() {
        let grbl = ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 115_200,
            spindle: false,
            homing_timeout_s: 120,
        };
        assert_eq!(grbl.describe(), "GRBL on /dev/ttyUSB0, 115200 baud");
        assert_eq!(
            fake().controller.describe(),
            "Fake controller: nothing moves"
        );
    }
}
