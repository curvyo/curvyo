//! The settings a hub is built from, one struct per kind of controller.

use std::path::PathBuf;

use crate::grbl::Timing;
use crate::spki::SpkiHash;

/// Settings of the fake controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeSettings {
    /// Lines per second it streams.
    pub lines_per_second: u32,
    /// The line at which it raises an alarm.
    pub alarm_at_line: Option<u32>,
    /// It stands for a mill, not a laser, and takes spindle jobs.
    pub spindle: bool,
}

/// The serial port of a GRBL controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialSettings {
    /// The port, as given on the command line.
    pub port: String,
    /// Its baud rate.
    pub baud: u32,
    /// The machine drives a spindle, not a laser: GRBL's laser mode off is expected and no job is
    /// refused for it (`specs/0161-cnc-output` criterion 19, Proposal).
    pub spindle: bool,
    /// The limits (the tests shorten them).
    pub timing: Timing,
    /// An HPGL cutter with this flow control instead of GRBL (`specs/0159` criterion 93).
    pub cutter: Option<curvyo_connector_core::FlowControl>,
}

/// A GRBL machine on the network, reached over a raw TCP line stream (`specs/0173` slice 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpSettings {
    /// Its host name or address.
    pub host: String,
    /// Its TCP port.
    pub port: u16,
    /// As [`SerialSettings::spindle`].
    pub spindle: bool,
    /// The limits (the tests shorten them).
    pub timing: Timing,
}

impl TcpSettings {
    /// The name the hub knows the link by, as the serial port's path: `host:port`, an IPv6
    /// literal in brackets.
    #[must_use]
    pub fn link_name(&self) -> String {
        curvyo_connector_core::network_address(&self.host, u32::from(self.port))
    }
}

/// `LinuxCNC` over `linuxcncrsh` and its INI file (ADR rgmg).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxcncSettings {
    /// The `linuxcncrsh` socket.
    pub tcp: TcpSettings,
    /// The machine's INI file on this host; without it the settings stay unread.
    pub ini: Option<PathBuf>,
}

/// How a Smoothieware board's console is reached (ADR xc9v).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmoothieLink {
    /// Its console over a serial port.
    Serial(SerialSettings),
    /// Its console over the network.
    Tcp(TcpSettings),
}

/// Smoothieware over its console (ADR xc9v): settings are its `config` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothieSettings {
    /// The console's link.
    pub link: SmoothieLink,
    /// The config file as the board's console names it.
    pub config_file: String,
}

impl SmoothieSettings {
    /// The name the hub knows the link by.
    #[must_use]
    pub fn link_name(&self) -> String {
        match &self.link {
            SmoothieLink::Serial(serial) => serial.port.clone(),
            SmoothieLink::Tcp(tcp) => tcp.link_name(),
        }
    }
}

/// A Duet and its `config.g` on this host (ADR xc9v).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuetSettings {
    /// The Duet's web interface.
    pub tcp: TcpSettings,
    /// The machine's `config.g` on this host; without it the settings stay unread.
    pub config_g: Option<PathBuf>,
}

/// A GP-GL cutter on USB (`specs/0159` criterion 93).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbSettings {
    /// The device as `vendor:product`; `None`: the first known Silhouette or Graphtec.
    pub device: Option<String>,
    /// The limits (the retry of a device that is absent).
    pub timing: Timing,
}

impl UsbSettings {
    /// The name the hub knows the device by, as the serial port's path for GRBL.
    #[must_use]
    pub fn link_name(&self) -> String {
        format!("USB {}", self.device.as_deref().unwrap_or("cutter"))
    }
}

/// Which controller the connector has; one choice, so the flags cannot mix (addendum C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControllerChoice {
    /// None: the state stays `NoController`.
    None,
    /// The fake controller.
    Fake(FakeSettings),
    /// GRBL, or an HPGL cutter, on a serial port.
    Serial(SerialSettings),
    /// GRBL on a TCP socket.
    Tcp(TcpSettings),
    /// A GP-GL cutter on USB.
    Usb(UsbSettings),
    /// `LinuxCNC` over `linuxcncrsh`, its settings from an INI file.
    Linuxcnc(LinuxcncSettings),
    /// Smoothieware over its console, its settings from its `config` file.
    Smoothie(SmoothieSettings),
    /// A Duet, its settings from `config.g` on this host.
    Duet(DuetSettings),
}

/// What the hub is made of.
#[derive(Debug, Clone)]
pub struct HubSettings {
    /// The state directory (clients list and job log).
    pub state_dir: PathBuf,
    /// The controller.
    pub controller: ControllerChoice,
    /// `Start` waits for the connector's own terminal (foreground mode).
    pub require_local_start: bool,
    /// The name `Welcome` carries without a configuration (the host name).
    pub connector_name: String,
    /// Hash of the connector's own key.
    pub spki: SpkiHash,
}
