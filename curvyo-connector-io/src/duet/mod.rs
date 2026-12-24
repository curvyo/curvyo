//! A Duet / `RepRapFirmware` as a controller kind (ADR xc9v decision 3, slice 10c): the settings
//! are the `config.g` file the connector reaches at the configured path (the virtual SD of an SBC
//! such as `/opt/dsf/sd/sys/config.g`, or a mounted card or share), through the same protocol as
//! `LinuxCNC`'s INI (`settings_file.rs`: hash check, verified backup, atomic replace, never any
//! other file); Stop is the only motion message it takes. A standalone board whose `config.g` is
//! reachable only through its HTTP file interface (`rr_download`, `rr_upload`) is **not built**:
//! that interface is unverified until the machine simulator (issue 58) shows it. The facts the
//! object model (`M409`) would give are listed in `facts.rs` and not read yet.

pub mod http;
#[cfg(test)]
mod tests;

use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Dialect, Event, Job, JobMode, SettingsSource,
};

use crate::controller::{Advance, Controller};
use crate::file_settings::{FileSettings, Stamp};
use crate::settings_file::IniStore;

/// The Duet controller.
pub struct DuetController {
    files: FileSettings,
    link_name: String,
    host: String,
    out: Vec<u8>,
    link_up: bool,
}

impl DuetController {
    /// A controller on the link `link_name` to `host`, with the `config.g` store when a path
    /// was configured.
    #[must_use]
    pub fn new(link_name: &str, host: &str, store: Option<IniStore>, stamp: Stamp) -> Self {
        Self {
            files: FileSettings::new(SettingsSource::DuetConfigG, store, stamp),
            link_name: link_name.to_owned(),
            host: host.to_owned(),
            out: Vec::new(),
            link_up: false,
        }
    }
}

impl Controller for DuetController {
    fn info(&self) -> Option<ControllerInfo> {
        Some(ControllerInfo {
            dialect_keys: None,
            name: "Duet".to_owned(),
            firmware: String::new(),
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            port: Some(self.link_name.clone()),
            baud: None,
            settings: None,
        })
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        _job: Option<&Job>,
        _at: Duration,
    ) -> Vec<Event> {
        match command {
            ControllerCommand::ReadSettings => vec![self.files.read()],
            // What the machine is doing is not read yet, so nothing but the hub's own state
            // can refuse a write.
            ControllerCommand::WriteSettings { rows, file_base } => {
                self.files.write(rows, file_base.as_ref(), None)
            }
            ControllerCommand::Stop => {
                if self.link_up {
                    self.out
                        .extend_from_slice(http::stop_request(&self.host).as_bytes());
                }
                Vec::new()
            }
            // Every other command is refused before it reaches here (S10a-C9); none has a byte.
            _ => Vec::new(),
        }
    }

    fn advance(&mut self, _read: &[u8], _at: Duration) -> Advance {
        Advance {
            write: std::mem::take(&mut self.out),
            ..Advance::default()
        }
    }

    fn link(&mut self, up: bool) -> Vec<Event> {
        self.link_up = up;
        self.out.clear();
        Vec::new()
    }

    fn stop_only(&self) -> Option<&'static str> {
        Some("Duet")
    }
}
