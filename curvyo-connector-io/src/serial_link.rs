//! The serial port of a GRBL controller or an HPGL cutter (addendum C9): opens it, with the words
//! for a port that would not open. The only module that touches a port; the loop that reads and
//! writes it is `controller_link`.

use std::io::ErrorKind as IoKind;
#[cfg(unix)]
use std::path::Path;

use serialport::{ErrorKind, SerialPort};

use crate::controller_link::{LinkStream, OpenProblem, READ_TIMEOUT};
use crate::hub::SerialSettings;

/// The words for an open error of `port`; `group` explains a permission problem.
#[must_use]
pub fn open_problem(port: &str, error: &serialport::Error, group: Option<String>) -> OpenProblem {
    let (detail, why) = match error.kind() {
        ErrorKind::Io(IoKind::NotFound) => {
            (format!("Port {port} not found"), "not found".to_owned())
        }
        ErrorKind::Io(IoKind::PermissionDenied) => (
            format!("No permission for {port}"),
            match group {
                Some(group) => format!("permission denied ({group})"),
                None => "permission denied".to_owned(),
            },
        ),
        ErrorKind::NoDevice => (
            format!("Port {port} is in use"),
            "in use by another program".to_owned(),
        ),
        _ => (format!("Cannot open {port}"), error.description.clone()),
    };
    OpenProblem {
        detail,
        notice: format!("Cannot open {port}: {why}"),
    }
}

/// "group uucp, this user is not a member" from the port's group id, `/etc/group` and
/// `/proc/self/status` (G27). The name falls back to the number.
#[must_use]
pub fn group_note(gid: u32, group_file: &str, proc_status: &str) -> String {
    let name = group_file
        .lines()
        .find_map(|l| {
            let mut parts = l.split(':');
            let name = parts.next()?;
            let id: u32 = parts.nth(1)?.parse().ok()?;
            (id == gid).then(|| name.to_owned())
        })
        .unwrap_or_else(|| gid.to_string());
    let ids = |key: &str| -> Vec<u32> {
        proc_status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|rest| {
                rest.split_whitespace()
                    .filter_map(|n| n.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    let member = ids("Groups:").contains(&gid) || ids("Gid:").contains(&gid);
    if member {
        format!("group {name}")
    } else {
        format!("group {name}, this user is not a member")
    }
}

#[cfg(unix)]
fn port_group(port: &str) -> Option<String> {
    use std::os::unix::fs::MetadataExt as _;
    let gid = std::fs::metadata(Path::new(port)).ok()?.gid();
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    Some(group_note(gid, &groups, &status))
}

#[cfg(not(unix))]
fn port_group(_port: &str) -> Option<String> {
    None
}

/// The port's flow control: the operating system's RTS/CTS for an HPGL cutter set so; none for
/// GRBL and for XON/XOFF, which the HPGL controller reads itself (`specs/0159` adrs PL30).
#[must_use]
pub fn flow_control_of(settings: &SerialSettings) -> serialport::FlowControl {
    match settings.cutter {
        Some(curvyo_connector_core::FlowControl::RtsCts) => serialport::FlowControl::Hardware,
        _ => serialport::FlowControl::None,
    }
}

fn open_port(settings: &SerialSettings) -> Result<Box<dyn SerialPort>, serialport::Error> {
    serialport::new(&settings.port, settings.baud)
        .flow_control(flow_control_of(settings))
        .timeout(READ_TIMEOUT)
        .open()
}

/// Opens the port of `settings`, with the words for a failure.
pub(crate) fn open(settings: &SerialSettings) -> Result<Box<dyn LinkStream>, OpenProblem> {
    open_port(settings)
        .map(|port| Box::new(port) as Box<dyn LinkStream>)
        .map_err(|e| {
            let group = (e.kind() == ErrorKind::Io(IoKind::PermissionDenied))
                .then(|| port_group(&settings.port))
                .flatten();
            open_problem(&settings.port, &e, group)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_errors_name_the_port_and_the_cause() {
        let port = "/dev/ttyUSB0";
        let err = |kind| serialport::Error::new(kind, "x");
        let p = open_problem(port, &err(ErrorKind::Io(IoKind::NotFound)), None);
        assert_eq!(p.detail, "Port /dev/ttyUSB0 not found");
        assert_eq!(p.notice, "Cannot open /dev/ttyUSB0: not found");
        let p = open_problem(
            port,
            &err(ErrorKind::Io(IoKind::PermissionDenied)),
            Some("group uucp, this user is not a member".into()),
        );
        assert_eq!(p.detail, "No permission for /dev/ttyUSB0");
        assert_eq!(
            p.notice,
            "Cannot open /dev/ttyUSB0: permission denied (group uucp, this user is not a member)"
        );
        let p = open_problem(port, &err(ErrorKind::NoDevice), None);
        assert_eq!(p.detail, "Port /dev/ttyUSB0 is in use");
        assert_eq!(
            p.notice,
            "Cannot open /dev/ttyUSB0: in use by another program"
        );
        let p = open_problem(port, &err(ErrorKind::Unknown), None);
        assert_eq!(p.detail, "Cannot open /dev/ttyUSB0");
    }

    #[test]
    fn the_group_of_the_port_and_whether_the_user_is_in_it() {
        let groups = "root:x:0:\nuucp:x:14:\ndialout:x:20:marc\n";
        let status = "Name:\tx\nGid:\t1000\t1000\t1000\t1000\nGroups:\t10 998 1000\n";
        assert_eq!(
            group_note(14, groups, status),
            "group uucp, this user is not a member"
        );
        assert_eq!(
            group_note(20, groups, "Gid:\t20\t20\t20\t20\nGroups:\t\n"),
            "group dialout"
        );
        assert_eq!(
            group_note(77, groups, status),
            "group 77, this user is not a member"
        );
    }
}
