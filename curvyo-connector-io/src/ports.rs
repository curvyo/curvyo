//! The names of the serial ports of the connector's host, read from `/dev` and sysfs without
//! opening one: the list for `ListPorts` (A2, A29), the device behind a name, the name that stays
//! (`specs/0177` MM9).

use std::path::{Path, PathBuf};

use curvyo_connector_core::ConnectorConfig;

/// The folders the system tells its devices in; the tests give made-up ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Devices {
    /// The device files.
    pub dev: PathBuf,
    /// The kernel's description of them (Linux).
    pub sys: PathBuf,
}

impl Default for Devices {
    fn default() -> Self {
        Self {
            dev: PathBuf::from("/dev"),
            sys: PathBuf::from("/sys"),
        }
    }
}

/// What tells one USB adapter from another: vendor, product and serial number.
type UsbIdentity = (String, String, String);

impl Devices {
    /// The device behind `name`: its symlinks followed when it is there, else the name itself.
    #[must_use]
    pub fn resolve(&self, name: &str) -> String {
        if cfg!(windows) {
            return name.to_uppercase();
        }
        std::fs::canonicalize(name).map_or_else(
            |_| name.to_owned(),
            |path| path.to_string_lossy().into_owned(),
        )
    }

    /// The name to store for the port `name`: the one in `serial/by-id` when the adapter has a
    /// serial number no other connected adapter shares, else the one in `serial/by-path`, else
    /// `name`. A link in `by-id` alone says nothing: an adapter without a serial number has one
    /// too, and so has its twin.
    #[must_use]
    pub fn stable_name(&self, name: &str) -> String {
        let device = self.resolve(name);
        let link = |folder: &str| {
            names(&self.dev.join(folder), &|_| true)
                .into_iter()
                .find(|link| self.resolve(link) == device)
        };
        let by_id = self.has_own_serial(&device).then(|| link("serial/by-id"));
        by_id
            .flatten()
            .or_else(|| link("serial/by-path"))
            .unwrap_or_else(|| name.to_owned())
    }

    /// Gives every serial port of `config` its name that stays.
    pub(crate) fn stabilise(&self, config: &mut ConnectorConfig) {
        for machine in &mut config.machines {
            if let Some(port) = machine.controller.serial_port_mut() {
                *port = self.stable_name(port);
            }
        }
    }

    fn has_own_serial(&self, device: &str) -> bool {
        let Some(tty) = Path::new(device).file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let Some((mine, identity)) = self.usb_adapter(tty) else {
            return false;
        };
        let Ok(all) = std::fs::read_dir(self.sys.join("class/tty")) else {
            return false;
        };
        !all.filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|tty| self.usb_adapter(&tty))
            .any(|(other, its)| other != mine && its == identity)
    }

    /// The USB adapter of `tty`, when it has a serial number: its folder in sysfs, its identity.
    fn usb_adapter(&self, tty: &str) -> Option<(PathBuf, UsbIdentity)> {
        let start = std::fs::canonicalize(self.sys.join("class/tty").join(tty).join("device"));
        let folder = start
            .ok()?
            .ancestors()
            .find(|dir| dir.join("idVendor").exists())?
            .to_owned();
        let read = |file: &str| {
            let text = std::fs::read_to_string(folder.join(file)).ok()?;
            Some(text.trim().to_owned()).filter(|t| !t.is_empty())
        };
        let identity = (read("idVendor")?, read("idProduct")?, read("serial")?);
        Some((folder, identity))
    }

    /// The names in `serial/by-path` of the ports that have no better one.
    fn by_path(&self) -> Vec<String> {
        let mut links = names(&self.dev.join("serial/by-path"), &|_| true);
        links.retain(|link| self.stable_name(link) == *link);
        links
    }

    /// The serial ports of this computer, per OS (ADR 0107 decision 10): on Linux `serial/by-id/*`
    /// names first, then the `serial/by-path/*` names of the ports without a usable one there, then
    /// `ttyUSB*` and `ttyACM*` under `dev`; on macOS `cu.*` under `dev`; on Windows the COM ports
    /// (`dev` is not read). An empty list when there are none or `dev` is missing.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        if cfg!(target_os = "macos") {
            mac_ports(&self.dev)
        } else if cfg!(windows) {
            windows_ports()
        } else {
            self.linux_ports()
        }
    }

    fn linux_ports(&self) -> Vec<String> {
        let mut paths = names(&self.dev.join("serial/by-id"), &|_| true);
        paths.extend(self.by_path());
        paths.extend(names(&self.dev, &|n| {
            PREFIXES.iter().any(|p| n.starts_with(p))
        }));
        paths
    }
}

/// The device name prefixes in `/dev` that `ListPorts` names.
const PREFIXES: [&str; 2] = ["ttyUSB", "ttyACM"];

/// The Bluetooth serial port macOS lists beside the real ones; not a machine.
const MAC_BLUETOOTH: &str = "cu.Bluetooth-Incoming-Port";

fn names(dir: &Path, keep: &dyn Fn(&str) -> bool) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| keep(n))
        .map(|n| dir.join(n).to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// macOS: `cu.*` (the call-out devices, not `tty.*`), sorted, without the Bluetooth port.
fn mac_ports(dev: &Path) -> Vec<String> {
    names(dev, &|n| n.starts_with("cu.") && n != MAC_BLUETOOTH)
}

/// Windows: the COM ports the system reports, sorted.
#[cfg(all(windows, feature = "serial"))]
fn windows_ports() -> Vec<String> {
    let mut ports: Vec<String> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.port_name)
        .collect();
    ports.sort();
    ports
}

#[cfg(not(all(windows, feature = "serial")))]
fn windows_ports() -> Vec<String> {
    Vec::new()
}

#[cfg(all(test, unix))] // the folders are Unix ones; Windows asks the system
mod tests {
    use super::*;

    fn linux_ports(dev: &Path) -> Vec<String> {
        let sys = dev.join("no-sysfs");
        let dev = dev.to_owned();
        Devices { dev, sys }.linux_ports()
    }

    #[test]
    fn a2_by_id_names_first_then_usb_and_acm_devices() {
        let dev = tempfile::tempdir().unwrap();
        assert_eq!(linux_ports(dev.path()), Vec::<String>::new());
        let by_id = dev.path().join("serial/by-id");
        std::fs::create_dir_all(&by_id).unwrap();
        std::fs::write(by_id.join("usb-1a86_USB2.0-Serial-if00-port0"), "").unwrap();
        for name in [
            "ttyUSB1", "ttyUSB0", "ttyACM0", "ttyS0", "ttyAMA0", "sda", "null",
        ] {
            std::fs::write(dev.path().join(name), "").unwrap();
        }
        let d = dev.path().display();
        assert_eq!(
            linux_ports(dev.path()),
            vec![
                format!("{d}/serial/by-id/usb-1a86_USB2.0-Serial-if00-port0"),
                format!("{d}/ttyACM0"),
                format!("{d}/ttyUSB0"),
                format!("{d}/ttyUSB1"),
            ]
        );
        assert_eq!(
            linux_ports(&dev.path().join("missing")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn macos_lists_the_call_out_devices_without_the_bluetooth_port() {
        let dev = tempfile::tempdir().unwrap();
        for name in [
            "cu.usbserial-1410",
            "cu.usbmodem1101",
            "cu.Bluetooth-Incoming-Port",
            "tty.usbserial-1410",
            "ttyUSB0",
            "null",
        ] {
            std::fs::write(dev.path().join(name), "").unwrap();
        }
        let d = dev.path().display();
        assert_eq!(
            mac_ports(dev.path()),
            vec![
                format!("{d}/cu.usbmodem1101"),
                format!("{d}/cu.usbserial-1410"),
            ]
        );
    }

    #[test]
    fn the_host_os_picks_its_branch_and_never_fails() {
        let dev = tempfile::tempdir().unwrap();
        assert_eq!(
            Devices {
                dev: dev.path().join("missing"),
                ..Devices::default()
            }
            .list(),
            Vec::<String>::new()
        );
    }
}
