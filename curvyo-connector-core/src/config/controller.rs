//! The controller table of a configuration with the rules of each kind.

use serde::{Deserialize, Serialize};

use super::{
    ConfigError, DEFAULT_BAUD, DEFAULT_HOMING_TIMEOUT_S, DEFAULT_HPGL_BAUD,
    DEFAULT_LINES_PER_SECOND, DEFAULT_SMOOTHIE_CONFIG, HOMING_TIMEOUT_S, MAX_BAUD, MAX_HOST_BYTES,
    MAX_LINES_PER_SECOND, MAX_PORT_BYTES, check_range, fault,
};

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
    /// GRBL on a TCP socket, a raw line stream to `host:port` (`specs/0173` slice 1).
    GrblTcp {
        /// The machine's host name or address.
        host: String,
        /// Its TCP port; a number wide enough to carry a refused value to the check.
        port: u32,
        /// As for `grbl-serial`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spindle: bool,
        /// As for `grbl-serial`.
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
    /// `LinuxCNC` over `linuxcncrsh` (ADR rgmg): its settings are the INI file `ini` on this host,
    /// Stop is the only motion message it takes.
    LinuxcncRsh {
        /// The host `linuxcncrsh` listens on; the loopback address when left out.
        #[serde(
            default = "default_rsh_host",
            skip_serializing_if = "is_default_rsh_host"
        )]
        host: String,
        /// Its TCP port.
        port: u32,
        /// The machine's INI file on the connector's host; without it the settings stay unread.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ini: Option<String>,
    },
    /// Smoothieware on a serial port (ADR xc9v): its settings are its `config` file, read with
    /// `cat` and written per key with `config-set`; Stop is the only motion message it takes.
    SmoothieSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_baud")]
        baud: u32,
        /// The config file as the board's console names it.
        #[serde(
            default = "default_smoothie_config",
            skip_serializing_if = "is_default_smoothie_config"
        )]
        config_file: String,
    },
    /// Smoothieware on a TCP socket, its console over the network (ADR xc9v).
    SmoothieTcp {
        /// The board's host name or address.
        host: String,
        /// Its TCP port.
        port: u32,
        /// The config file as the board's console names it.
        #[serde(
            default = "default_smoothie_config",
            skip_serializing_if = "is_default_smoothie_config"
        )]
        config_file: String,
    },
    /// A Duet (ADR xc9v): its settings are the `config.g` file `config_g` on this host (the
    /// virtual SD of an SBC, or a mounted card); Stop is the only motion message it takes. The
    /// board's own HTTP file interface is not used by Curvyo yet.
    DuetHttp {
        /// The Duet's host name or address.
        host: String,
        /// Its TCP port.
        #[serde(default = "default_duet_port")]
        port: u32,
        /// The machine's `config.g` on the connector's host; without it the settings stay unread.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        config_g: Option<String>,
    },
    /// The fake controller: nothing moves.
    Fake {
        /// Its pace.
        #[serde(default = "default_pace")]
        lines_per_second: u32,
        /// The line at which it raises an alarm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alarm_at_line: Option<u32>,
        /// It stands for a mill, not a laser: the kind the owner chose; left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spindle: bool,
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

/// `host:port`, an IPv6 literal in brackets: how a network machine is named in words.
#[must_use]
pub fn network_address(host: &str, port: u32) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn default_smoothie_config() -> String {
    DEFAULT_SMOOTHIE_CONFIG.to_owned()
}

#[allow(clippy::ptr_arg)] // serde's `skip_serializing_if` passes a reference to the field
fn is_default_smoothie_config(path: &String) -> bool {
    path == DEFAULT_SMOOTHIE_CONFIG
}

fn default_duet_port() -> u32 {
    80
}

fn default_rsh_host() -> String {
    "127.0.0.1".to_owned()
}

#[allow(clippy::ptr_arg)] // serde's `skip_serializing_if` passes a reference to the field
fn is_default_rsh_host(host: &String) -> bool {
    host == "127.0.0.1"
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

/// Checks the INI path of a `linuxcnc-rsh` controller: absolute, no `..` part, no control
/// character, at most [`MAX_PORT_BYTES`] bytes (ADR rgmg decision 5: the one file the connector
/// may replace is the one configured here).
fn check_ini_path(path: &str) -> Result<(), ConfigError> {
    let field = "controller.ini";
    if path.len() > MAX_PORT_BYTES {
        return Err(fault(
            field,
            format!("has more than {MAX_PORT_BYTES} bytes"),
        ));
    }
    if path.chars().any(char::is_control) {
        return Err(fault(field, "has a control character".to_owned()));
    }
    if !path.starts_with('/') && !is_windows_absolute(path) {
        return Err(fault(field, "is not an absolute path".to_owned()));
    }
    if path.split(['/', '\\']).any(|part| part == "..") {
        return Err(fault(field, "has a .. part".to_owned()));
    }
    if path.ends_with(['/', '\\']) {
        return Err(fault(field, "names a folder, not a file".to_owned()));
    }
    Ok(())
}

fn is_windows_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Checks the config file name of a Smoothieware controller: it is sent in a `cat` line, so
/// only an absolute path of letters, digits, `_`, `.`, `-` and `/` of at most 96 bytes, with no
/// `..` part, is taken.
fn check_smoothie_file(path: &str) -> Result<(), ConfigError> {
    let field = "controller.config_file";
    let ok = path.starts_with('/')
        && path.len() <= 96
        && !path.ends_with('/')
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/'))
        && !path.split('/').any(|part| part == "..");
    if ok {
        Ok(())
    } else {
        Err(fault(
            field,
            "is not an absolute path of letters, digits, _ . - and /".to_owned(),
        ))
    }
}

/// Checks the host of a `grbl-tcp` controller: 1 to [`MAX_HOST_BYTES`] bytes, no whitespace or
/// control character, no `:port` suffix; a bare IPv6 literal is allowed, a zone id is not.
pub(crate) fn check_host(host: &str) -> Result<(), ConfigError> {
    let field = "controller.host";
    if host.is_empty() {
        return Err(fault(field, "is empty".to_owned()));
    }
    if host.len() > MAX_HOST_BYTES {
        return Err(fault(
            field,
            format!("has more than {MAX_HOST_BYTES} bytes"),
        ));
    }
    if host.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(fault(
            field,
            "has a space or a control character".to_owned(),
        ));
    }
    if host.contains('%') {
        return Err(fault(field, "has a zone id".to_owned()));
    }
    let bare_ipv6 = host.parse::<core::net::Ipv6Addr>().is_ok();
    if host.contains(':') && !bare_ipv6 {
        return Err(fault(
            field,
            "is not a host name or address (the port is its own key)".to_owned(),
        ));
    }
    Ok(())
}

impl ControllerConfig {
    /// Every kind, as the `kind` key spells it (`connector.toml`, ADR 0071).
    pub const KINDS: [&'static str; 9] = [
        "grbl-serial",
        "grbl-tcp",
        "hpgl-serial",
        "gpgl-usb",
        "fake",
        "linuxcnc-rsh",
        "smoothie-serial",
        "smoothie-tcp",
        "duet-http",
    ];

    /// This configuration's kind, as the `kind` key spells it: an exhaustive match, so a new
    /// variant must name its place in [`Self::KINDS`].
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        let at = match self {
            Self::GrblSerial { .. } => 0,
            Self::GrblTcp { .. } => 1,
            Self::HpglSerial { .. } => 2,
            Self::GpglUsb { .. } => 3,
            Self::Fake { .. } => 4,
            Self::LinuxcncRsh { .. } => 5,
            Self::SmoothieSerial { .. } => 6,
            Self::SmoothieTcp { .. } => 7,
            Self::DuetHttp { .. } => 8,
        };
        Self::KINDS[at]
    }

    pub(super) fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Self::GrblTcp {
                host,
                port,
                homing_timeout_s,
                ..
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                check_range(
                    "controller.homing_timeout_s",
                    *homing_timeout_s,
                    *HOMING_TIMEOUT_S.start(),
                    *HOMING_TIMEOUT_S.end(),
                )
            }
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
            Self::LinuxcncRsh { host, port, ini } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                ini.as_deref().map_or(Ok(()), check_ini_path)
            }
            Self::SmoothieSerial {
                port,
                baud,
                config_file,
            } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)?;
                check_smoothie_file(config_file)
            }
            Self::SmoothieTcp {
                host,
                port,
                config_file,
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                check_smoothie_file(config_file)
            }
            Self::DuetHttp {
                host,
                port,
                config_g,
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                config_g.as_deref().map_or(Ok(()), check_ini_path)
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
                spindle: _,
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
            Self::GrblTcp {
                host,
                port,
                spindle: false,
                ..
            } => format!("GRBL on {}", network_address(host, *port)),
            Self::GrblTcp { host, port, .. } => {
                format!("GRBL on {}, spindle (CNC)", network_address(host, *port))
            }
            Self::HpglSerial {
                port,
                baud,
                flow_control,
            } => format!("HPGL cutter on {port}, {baud} baud, {}", flow_control.key()),
            Self::GpglUsb { device: Some(d) } => format!("GP-GL cutter on USB {d}"),
            Self::GpglUsb { device: None } => "GP-GL cutter on USB".to_owned(),
            Self::LinuxcncRsh { host, port, .. } => {
                format!("LinuxCNC on {}", network_address(host, *port))
            }
            Self::SmoothieSerial { port, baud, .. } => {
                format!("Smoothieware on {port}, {baud} baud")
            }
            Self::SmoothieTcp { host, port, .. } => {
                format!("Smoothieware on {}", network_address(host, *port))
            }
            Self::DuetHttp { host, port, .. } => {
                format!("Duet on {}", network_address(host, *port))
            }
            Self::Fake { .. } => "Fake controller: nothing moves".to_owned(),
        }
    }
}
