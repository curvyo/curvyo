//! The Machine pane's Settings model per machine profile (ADR me2y): the table last read, the
//! maker's edits, and what the panel is told. Session state only, never saved; the rules are
//! `curvyo-connector-core`'s (catalogue, tolerance, rows to write), the I/O is the app's.

mod assistant;
mod calibrate;
mod calibrate_plan;
mod calibrate_view;
mod change_setup;
mod correction_view;
mod devices;
mod enabling;
mod file_source;
mod go_position;
mod jog;
mod locks;
mod points;
mod power_scale;
mod power_test;
mod probe;
mod probe_proposal;
mod probe_view;
mod settings_api;
mod test_run;
mod test_run_legs;
mod test_run_view;
mod test_run_wire;
mod view;

pub(in crate::session) use change_setup::read_changer_text;
pub(in crate::session) use change_setup::read_text as read_change_text;

use std::collections::{BTreeMap, BTreeSet};

use curvyo_connector_core::ini::SettingsFile;
use curvyo_connector_core::{
    ControllerSettings, SettingKey, SettingLock, SettingResult, SettingText, SettingsSource,
    SettingsTable, WriteOutcome, entry_of, read_text, same, write_rows, write_text,
};
use serde::Deserialize;

use super::Session;
use super::machines::Family;
use super::machines::program::{
    CNC_NAMES, LASER_NAMES, ProgramView, limit_field_json, program_view,
};

use enabling::Link;
use locks::LockInfo;

/// What a read left.
#[derive(Debug, Clone)]
struct Read {
    table: SettingsTable,
    at_ms: i64,
}

/// What the panel waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Busy {
    Reading,
    Writing,
}

/// One profile's Settings tab.
#[derive(Debug, Clone, Default)]
pub struct SettingsModel {
    read: Option<Read>,
    /// What the maker wants: typed values, loaded rows. A row equal to its read is not kept.
    edits: BTreeMap<SettingKey, SettingText>,
    failure: Option<String>,
    /// The row the controller refused, drawn invalid until the next edit or read.
    refused: Option<SettingKey>,
    busy: Option<Busy>,
    /// The rows the setup assistant made (they are in `edits`); a row the maker typed, reverted or
    /// loaded is never in it.
    assisted: BTreeSet<SettingKey>,
    /// The rows the maker touched: the assistant leaves them alone (UX 2.3).
    hand: BTreeSet<SettingKey>,
    /// The settings locked at the connector, as the last read said (ADR xw54); a `Locked` result
    /// of a write adds to it.
    locks: BTreeMap<SettingKey, LockInfo>,
    /// Locked rows a Load or the assistant would have changed: "locked, not changed" until the
    /// next read or load.
    not_changed: BTreeSet<SettingKey>,
    /// The rows a test run wrote: the assistant leaves them as the run left them (slice 4b).
    ran: BTreeSet<SettingKey>,
    /// The values the kept rows of the last run had before it: the rows draw their dots against
    /// them until the next run, a Stop or a revert (S4b-C7).
    baseline: BTreeMap<SettingKey, SettingText>,
    /// Where the table is from (slice 10a): a file source shows the diff before a write.
    source: SettingsSource,
    /// The file of a file source, as last read or written.
    file: Option<SettingsFile>,
    /// Why a file source has no rows.
    cause: Option<String>,
    /// The diff stands in place of the table.
    review: bool,
    /// The rows of a file written since the connector read it: "after restart" or "after reset".
    restart: BTreeSet<SettingKey>,
    /// The line of detail under a row of a file source (a Duet parameter another file sets).
    notes: BTreeMap<SettingKey, String>,
}

/// The models of every profile the pane was opened for.
#[derive(Debug, Default)]
pub struct MachinePane {
    models: BTreeMap<String, SettingsModel>,
    /// The Jog tab's points per profile (`points.rs`).
    points: BTreeMap<String, points::PointsModel>,
    /// The Set up tab's test run per profile (`test_run.rs`).
    runs: BTreeMap<String, test_run::TestRunModel>,
    /// The Set up tab's Calibrate step per profile (`calibrate.rs`).
    calibrations: BTreeMap<String, calibrate::CalibrateModel>,
    /// The Set up tab's Power step per profile (`power_test.rs`).
    powers: BTreeMap<String, power_test::PowerModel>,
    /// The Jog tab's Probe section per profile (`probe.rs`).
    probes: BTreeMap<String, probe::ProbeModel>,
    /// The keyboard's and gamepads' arm state of this window (`devices.rs`).
    devices: curvyo_connector_core::JogDevices,
}

/// What a read answer carries (the app's `ReadAnswer::Read` without its tag).
#[derive(Deserialize)]
struct ReadAnswer {
    settings: ControllerSettings,
    #[serde(default)]
    table: SettingsTable,
    #[serde(default)]
    locks: Vec<SettingLock>,
    #[serde(default)]
    source: SettingsSource,
    #[serde(default)]
    file: Option<SettingsFile>,
    #[serde(default)]
    cause: Option<String>,
    #[serde(default)]
    notes: Vec<curvyo_connector_core::RowNote>,
}

/// What a write answer carries.
#[derive(Deserialize)]
struct WriteAnswer {
    results: Vec<SettingResult>,
    table: SettingsTable,
    #[serde(default)]
    file: Option<SettingsFile>,
}

impl SettingsModel {
    /// The value shown for `key`: the edit, else the read.
    fn shown(&self, key: &SettingKey) -> Option<&SettingText> {
        let read = self.read.as_ref().and_then(|r| r.table.get(key));
        if self.locks.contains_key(key) {
            return read;
        }
        self.edits.get(key).or(read)
    }

    /// The table of what the maker wants: the read with every edit applied.
    fn wanted(&self) -> SettingsTable {
        let mut table = self
            .read
            .as_ref()
            .map_or_else(SettingsTable::default, |r| r.table.clone());
        for (key, text) in self
            .edits
            .iter()
            .filter(|(k, _)| !self.locks.contains_key(*k))
        {
            table.insert(key.clone(), text.clone());
        }
        table
    }

    /// Keeps `text` as the wanted value of `key`, or drops the edit when it is the read value.
    fn set_edit(&mut self, key: SettingKey, text: SettingText) {
        let read = self.read.as_ref().and_then(|r| r.table.get(&key));
        if read.is_some_and(|r| same(r, &text)) {
            self.edits.remove(&key);
        } else {
            self.edits.insert(key, text);
        }
    }

    /// How many rows differ from the read (or are edits with nothing read).
    pub(super) fn changed(&self) -> usize {
        match &self.read {
            Some(read) => curvyo_connector_core::diff(&read.table, &self.edits_table()).len(),
            None => self.edits.len(),
        }
    }

    fn edits_table(&self) -> SettingsTable {
        let mut table = SettingsTable::default();
        for (key, text) in &self.edits {
            table.insert(key.clone(), text.clone());
        }
        table
    }

    /// The edits Write sends: the locked rows are the connector's to keep (S2-C2).
    fn open_edits(&self) -> SettingsTable {
        let mut table = SettingsTable::default();
        for (key, text) in self
            .edits
            .iter()
            .filter(|(k, _)| !self.locks.contains_key(*k))
        {
            table.insert(key.clone(), text.clone());
        }
        table
    }

    /// Every answered row is locked: nothing can be written (UX 3.2).
    fn everything_locked(&self) -> bool {
        self.read.as_ref().is_some_and(|r| {
            !r.table.is_empty() && r.table.iter().all(|(k, _)| self.locks.contains_key(k))
        })
    }

    /// The locked rows with a pending change, in key order.
    fn locked_pending(&self, also: &BTreeSet<SettingKey>) -> Vec<SettingKey> {
        self.locks
            .keys()
            .filter(|k| self.edits.contains_key(*k) || also.contains(*k))
            .cloned()
            .collect()
    }
}

fn fill_json(settings: &ControllerSettings) -> String {
    serde_json::json!({
        "rapid_x": settings.rapid.and_then(|r| r.x).map(|v| v.0),
        "rapid_y": settings.rapid.and_then(|r| r.y).map(|v| v.0),
        "acceleration_x": settings.acceleration.and_then(|a| a.x).map(|v| v.0),
        "acceleration_y": settings.acceleration.and_then(|a| a.y).map(|v| v.0),
        "laser_mode": settings.laser_mode,
        "s_max": settings.s_max,
        "travel": settings.travel.map(|t| [t[0].0, t[1].0]),
    })
    .to_string()
}

/// "$110: error:3, invalid statement. Write stopped; $120, $121 not written."
fn failure_of(results: &[SettingResult]) -> (Option<String>, Option<SettingKey>) {
    let refused = results.iter().find_map(|r| match &r.outcome {
        WriteOutcome::Refused { text } => Some((r.key.clone(), text.clone())),
        _ => None,
    });
    if let Some((key, text)) = refused {
        let unsent: Vec<String> = results
            .iter()
            .filter(|r| r.outcome == WriteOutcome::NotSent)
            .map(|r| r.key.to_string())
            .collect();
        let tail = if unsent.is_empty() {
            " Write stopped.".to_owned()
        } else {
            format!(" Write stopped; {} not written.", unsent.join(", "))
        };
        return (Some(format!("{key}: {text}.{tail}")), Some(key));
    }
    let moved: Vec<String> = results
        .iter()
        .filter(|r| r.outcome == WriteOutcome::Changed)
        .map(|r| r.key.to_string())
        .collect();
    if moved.is_empty() {
        return (None, None);
    }
    let words = format!(
        "{} changed on the machine and was not written.",
        moved.join(", ")
    );
    (Some(words), None)
}

#[cfg(test)]
mod assistant_tests;
#[cfg(test)]
mod calibrate_tests;
#[cfg(test)]
mod change_setup_tests;
#[cfg(test)]
mod changer_setup_tests;
#[cfg(test)]
mod devices_tests;
#[cfg(test)]
mod file_source_firmware_tests;
#[cfg(test)]
mod file_source_tests;
#[cfg(test)]
mod go_position_tests;
#[cfg(test)]
mod jog_tests;
#[cfg(test)]
mod locks_tests;
#[cfg(test)]
mod loop_s14_tests;
#[cfg(test)]
mod points_tests;
#[cfg(test)]
mod power_test_tests;
#[cfg(test)]
mod probe_tests;
#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod test_run_gate_tests;
#[cfg(test)]
mod test_run_tests;
#[cfg(test)]
mod tests;
