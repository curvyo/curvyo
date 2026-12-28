//! The serial device paths of the connector's host for `ListPorts` (A2, A29): names only, read
//! from `/dev/serial/by-id/` and `/dev`; nothing is opened.

use std::path::Path;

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

/// Linux: `serial/by-id/*` names first, then `ttyUSB*` and `ttyACM*`, each group sorted.
fn linux_ports(dev: &Path) -> Vec<String> {
    let mut paths = names(&dev.join("serial/by-id"), &|_| true);
    paths.extend(names(dev, &|n| PREFIXES.iter().any(|p| n.starts_with(p))));
    paths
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

/// The serial ports of this computer, per OS (ADR 0107 decision 10): on Linux `serial/by-id/*`
/// names first, then `ttyUSB*` and `ttyACM*` under `dev`; on macOS `cu.*` under `dev`; on Windows
/// the COM ports (`dev` is not read). An empty list when there are none or `dev` is missing.
#[must_use]
pub fn list_ports(dev: &Path) -> Vec<String> {
    if cfg!(target_os = "macos") {
        mac_ports(dev)
    } else if cfg!(windows) {
        windows_ports()
    } else {
        linux_ports(dev)
    }
}

#[cfg(all(test, unix))] // the folders are Unix ones; Windows asks the system
mod tests {
    use super::*;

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
            list_ports(&dev.path().join("missing")),
            Vec::<String>::new()
        );
    }
}
