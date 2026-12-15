//! The one mapping from a configured controller kind to its controller.

use crate::grbl::Timing;
use crate::hub::ControllerChoice;

/// `timing` with the homing limit of the configuration; the key at its default leaves the
/// caller's limit (the tests shorten it).
fn homing_timing(timing: Timing, homing_timeout_s: u32) -> Timing {
    Timing {
        homing: if homing_timeout_s == curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S {
            timing.homing
        } else {
            std::time::Duration::from_secs(u64::from(homing_timeout_s))
        },
        ..timing
    }
}

/// The controller a configuration names: the one place that maps a `ControllerConfig` kind to
/// its controller (ADR g7d3), so a new kind is its own folder plus one arm here.
#[must_use]
pub fn controller_for(
    config: &curvyo_connector_core::ControllerConfig,
    timing: Timing,
) -> ControllerChoice {
    use curvyo_connector_core::ControllerConfig as C;
    match config {
        C::GrblSerial {
            port,
            baud,
            spindle,
            homing_timeout_s,
        } => ControllerChoice::Serial(crate::hub::SerialSettings {
            port: port.clone(),
            baud: *baud,
            spindle: *spindle,
            timing: homing_timing(timing, *homing_timeout_s),
            cutter: None,
        }),
        C::GrblTcp {
            host,
            port,
            spindle,
            homing_timeout_s,
        } => ControllerChoice::Tcp(crate::hub::TcpSettings {
            host: host.clone(),
            // invariant: `validate` holds the port to 1..=65535 before a choice is made.
            port: u16::try_from(*port).unwrap_or(u16::MAX),
            spindle: *spindle,
            timing: homing_timing(timing, *homing_timeout_s),
        }),
        C::HpglSerial {
            port,
            baud,
            flow_control,
        } => ControllerChoice::Serial(crate::hub::SerialSettings {
            port: port.clone(),
            baud: *baud,
            spindle: false,
            timing,
            cutter: Some(*flow_control),
        }),
        C::GpglUsb { device } => ControllerChoice::Usb(crate::hub::UsbSettings {
            device: device.clone(),
            timing,
        }),
        C::LinuxcncRsh { host, port, ini } => {
            ControllerChoice::Linuxcnc(crate::hub::LinuxcncSettings {
                tcp: crate::hub::TcpSettings {
                    host: host.clone(),
                    // invariant: `validate` holds the port to 1..=65535 before a choice is made.
                    port: u16::try_from(*port).unwrap_or(u16::MAX),
                    spindle: true,
                    timing,
                },
                ini: ini.as_ref().map(std::path::PathBuf::from),
            })
        }
        C::SmoothieSerial {
            port,
            baud,
            config_file,
        } => ControllerChoice::Smoothie(crate::hub::SmoothieSettings {
            link: crate::hub::SmoothieLink::Serial(crate::hub::SerialSettings {
                port: port.clone(),
                baud: *baud,
                spindle: false,
                timing,
                cutter: None,
            }),
            config_file: config_file.clone(),
        }),
        C::SmoothieTcp {
            host,
            port,
            config_file,
        } => ControllerChoice::Smoothie(crate::hub::SmoothieSettings {
            link: crate::hub::SmoothieLink::Tcp(crate::hub::TcpSettings {
                host: host.clone(),
                // invariant: `validate` holds the port to 1..=65535 before a choice is made.
                port: u16::try_from(*port).unwrap_or(u16::MAX),
                spindle: false,
                timing,
            }),
            config_file: config_file.clone(),
        }),
        C::DuetHttp {
            host,
            port,
            config_g,
        } => ControllerChoice::Duet(crate::hub::DuetSettings {
            tcp: crate::hub::TcpSettings {
                host: host.clone(),
                // invariant: `validate` holds the port to 1..=65535 before a choice is made.
                port: u16::try_from(*port).unwrap_or(u16::MAX),
                spindle: false,
                timing,
            },
            config_g: config_g.as_ref().map(std::path::PathBuf::from),
        }),
        C::Fake {
            lines_per_second,
            alarm_at_line,
        } => ControllerChoice::Fake(crate::hub::FakeSettings {
            lines_per_second: *lines_per_second,
            alarm_at_line: *alarm_at_line,
        }),
    }
}
