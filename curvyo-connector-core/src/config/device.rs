//! The device a controller drives, so that no two machines of a connector share one (`specs/0177`
//! MM9, criterion 15), compared by name only.

use super::{ConfigError, ConnectorConfig, ControllerConfig, fault};

/// What a machine's link opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceKey {
    /// A serial port.
    Serial(String),
    /// A machine on the network: its host in lower case, and its port.
    Net(String, u32),
    /// A USB cutter as `vendor:product`; `None` is the first known one that is found.
    Usb(Option<String>),
}

impl DeviceKey {
    /// The key of `host:port`.
    #[must_use]
    pub fn net(host: &str, port: u32) -> Self {
        Self::Net(host.to_lowercase(), port)
    }

    /// Whether both may open the same device: a cutter without a name may be any cutter.
    #[must_use]
    pub fn clashes(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Usb(a), Self::Usb(b)) => match (a, b) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                _ => true,
            },
            _ => self == other,
        }
    }
}

/// The device of `controller`; `None` for the fake one, which drives nothing.
#[must_use]
pub fn device_key(controller: &ControllerConfig) -> Option<DeviceKey> {
    match controller {
        ControllerConfig::GrblSerial { port, .. }
        | ControllerConfig::HpglSerial { port, .. }
        | ControllerConfig::SmoothieSerial { port, .. } => Some(DeviceKey::Serial(port.clone())),
        ControllerConfig::GrblTcp { host, port, .. }
        | ControllerConfig::LinuxcncRsh { host, port, .. }
        | ControllerConfig::SmoothieTcp { host, port, .. }
        | ControllerConfig::DuetHttp { host, port, .. } => Some(DeviceKey::net(host, *port)),
        ControllerConfig::GpglUsb { device } => Some(DeviceKey::Usb(device.clone())),
        ControllerConfig::Fake { .. } => None,
    }
}

impl ControllerConfig {
    /// The serial port, to write another name of it.
    pub fn serial_port_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::GrblSerial { port, .. }
            | Self::HpglSerial { port, .. }
            | Self::SmoothieSerial { port, .. } => Some(port),
            _ => None,
        }
    }
}

const SAME_DEVICE: &str = " use the same device";

/// The machine that has the device the machine `own` asked for, from the refusal of
/// [`ConnectorConfig::check_devices`].
#[must_use]
pub fn device_holder<'a>(refusal: &'a str, own: &str) -> Option<&'a str> {
    let pair = refusal.strip_prefix("machines: ").unwrap_or(refusal);
    let pair = pair.strip_suffix(SAME_DEVICE)?;
    let first = pair.strip_prefix(own).and_then(|p| p.strip_prefix(" and "));
    first.or_else(|| pair.strip_suffix(own)?.strip_suffix(" and "))
}

impl ConnectorConfig {
    /// Refuses two machines that drive one device. `resolve` gives the device behind the name of
    /// a serial port; the name itself where nothing is known of it.
    ///
    /// # Errors
    /// `machines`, naming both.
    pub fn check_devices(&self, resolve: impl Fn(&str) -> String) -> Result<(), ConfigError> {
        let mut seen: Vec<(&str, DeviceKey)> = Vec::new();
        for machine in &self.machines {
            let Some(key) = device_key(&machine.controller) else {
                continue;
            };
            let key = match key {
                DeviceKey::Serial(port) => DeviceKey::Serial(resolve(&port)),
                other => other,
            };
            if let Some((other, _)) = seen.iter().find(|(_, k)| k.clashes(&key)) {
                let reason = format!("{other} and {}{SAME_DEVICE}", machine.name);
                return Err(fault("machines", reason));
            }
            seen.push((&machine.name, key));
        }
        Ok(())
    }
}
