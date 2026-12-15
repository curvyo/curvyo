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
mod jog;
mod locks;
mod points;
mod power_scale;
mod power_test;
mod probe;
mod probe_proposal;
mod probe_view;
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

impl Session {
    fn pane_model(&mut self, id: &str) -> &mut SettingsModel {
        self.machine_pane.models.entry(id.to_owned()).or_default()
    }

    /// The panel starts a read or a write (`busy`), or `None` when it ended without an answer.
    pub fn machine_settings_busy(&mut self, id: &str, busy: Option<&str>) {
        self.pane_model(id).busy = match busy {
            Some("reading") => Some(Busy::Reading),
            Some("writing") => Some(Busy::Writing),
            _ => None,
        };
    }

    /// A read or write ended without an answer: `message` is the status line, the table stays.
    pub fn machine_settings_failed(&mut self, id: &str, message: &str) {
        let model = self.pane_model(id);
        model.busy = None;
        model.failure = Some(message.to_owned());
    }

    /// Takes a read answer (`{"settings":..,"table":..}`): the table is kept, the profile's
    /// fields follow it through the "Read from machine" fill, and edits that now equal the
    /// controller's value are dropped. False when the answer is not one.
    pub fn machine_settings_take_read(&mut self, id: &str, answer: &str, now_ms: i64) -> bool {
        let Ok(answer) = serde_json::from_str::<ReadAnswer>(answer) else {
            return false;
        };
        let file_source = answer.source.is_file();
        let old = answer.table.is_empty() && !file_source;
        let model = self.pane_model(id);
        model.busy = None;
        model.refused = None;
        model.source = answer.source;
        model.review = false;
        model.cause.clone_from(&answer.cause);
        model.file.clone_from(&answer.file);
        model.restart.clear();
        model.notes = answer
            .notes
            .iter()
            .map(|n| (n.key.clone(), n.text.clone()))
            .collect();
        if old {
            model.failure = Some("The connector is too old to list the settings.".to_owned());
        } else {
            model.failure = answer
                .cause
                .clone()
                .filter(|c| c != answer.source.unreachable_words());
            model.locks = locks::from_read(answer.locks);
            model.not_changed.clear();
            model.read = Some(Read {
                table: answer.table,
                at_ms: now_ms,
            });
            let kept: Vec<_> = std::mem::take(&mut model.edits).into_iter().collect();
            for (key, text) in kept {
                model.set_edit(key, text);
            }
        }
        if !old {
            self.test_run_read_taken(id);
        }
        self.pane_model(id).forget_ended();
        self.apply_proposals(id);
        self.read_machine_of(id, &fill_json(&answer.settings), now_ms);
        true
    }

    /// Takes a write answer (`{"results":..,"table":..}`): the table after the writes replaces the
    /// read, rows that were written are no longer changed, and a refusal is the status line.
    pub fn machine_settings_take_written(&mut self, id: &str, answer: &str, now_ms: i64) -> bool {
        let Ok(answer) = serde_json::from_str::<WriteAnswer>(answer) else {
            return false;
        };
        let settings = ControllerSettings::from_table(&answer.table);
        let (failure, refused) = failure_of(&answer.results);
        let model = self.pane_model(id);
        model.busy = None;
        model.refused = refused;
        // An all-locked write answers with the table the connector knew, which is empty after
        // its restart: the last read stays.
        let fresh = !answer.table.is_empty();
        model.review = false;
        if model.is_file() {
            if answer.file.is_some() {
                model.file.clone_from(&answer.file);
            }
            model.restart.extend(
                answer
                    .results
                    .iter()
                    .filter(|r| r.outcome == WriteOutcome::Written)
                    .map(|r| r.key.clone()),
            );
        }
        if fresh {
            model.read = Some(Read {
                table: answer.table,
                at_ms: now_ms,
            });
        }
        let kept: Vec<_> = std::mem::take(&mut model.edits).into_iter().collect();
        for (key, text) in kept {
            model.set_edit(key, text);
        }
        // A row the connector says is locked is locked here too, whoever set it.
        let mut told = BTreeSet::new();
        for result in &answer.results {
            if result.outcome == WriteOutcome::Locked {
                told.insert(result.key.clone());
                model.locks.entry(result.key.clone()).or_default();
            }
        }
        let skipped = model.locked_pending(&told);
        let line = locks::not_written(&skipped.iter().collect::<Vec<_>>());
        model.failure = match (failure, line) {
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (a, b) => a.or(b),
        };
        self.pane_model(id).forget_ended();
        self.apply_proposals(id);
        if fresh {
            self.test_run_read_taken(id);
            self.read_machine_of(id, &fill_json(&settings), now_ms);
        }
        true
    }

    /// The maker typed or toggled: `text` is the wanted value of `key`. `{}` when taken, else
    /// `{"error": "Between 0 and 65,535"}`; nothing is sent.
    pub fn machine_settings_edit(&mut self, id: &str, key: &str, text: &str) -> String {
        let Ok(key) = key.parse::<SettingKey>() else {
            return serde_json::json!({ "error": "Not a setting" }).to_string();
        };
        let text = text.trim();
        let checked = match (entry_of(&key), curvyo_connector_core::file_entry_of(&key)) {
            (_, Some(entry)) => entry.check(text).map(|v| v.as_text()),
            (Some(entry), _) => entry.check(text).map(|v| v.as_text()),
            _ if key.kind().source().is_file() => {
                Err("Curvyo changes known numbers only".to_owned())
            }
            _ => curvyo_connector_core::WriteValue::new(text)
                .map(|v| v.as_text())
                .map_err(|_| "Not a number".to_owned()),
        };
        if self.pane_model(id).locks.contains_key(&key) {
            return serde_json::json!({ "error": "Locked at the connector" }).to_string();
        }
        match checked {
            Ok(value) => {
                let model = self.pane_model(id);
                if model.refused.as_ref() == Some(&key) {
                    model.refused = None;
                }
                model.touched(&key);
                model.set_edit(key, value);
                "{}".to_owned()
            }
            Err(error) => serde_json::json!({ "error": error }).to_string(),
        }
    }

    /// A switch flips, or one axis bit of a mask: the wanted value follows the value shown.
    pub fn machine_settings_toggle(&mut self, id: &str, key: &str, bit: u8) -> bool {
        let Ok(key) = key.parse::<SettingKey>() else {
            return false;
        };
        let model = self.pane_model(id);
        if model.locks.contains_key(&key) {
            return false;
        }
        let Some(shown) = model.shown(&key).and_then(SettingText::number) else {
            return false;
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a mask, 0 to 255
        let current = shown.clamp(0.0, 255.0) as u8;
        let next = match entry_of(&key).map(|e| e.editor) {
            Some(curvyo_connector_core::Editor::Mask) => {
                curvyo_connector_core::AxisMask(current)
                    .with(bit, !curvyo_connector_core::AxisMask(current).has(bit))
                    .0
            }
            Some(curvyo_connector_core::Editor::Switch) => u8::from(current == 0),
            _ => return false,
        };
        let Ok(text) = SettingText::new(&next.to_string()) else {
            return false;
        };
        model.refused = None;
        model.touched(&key);
        model.set_edit(key, text);
        true
    }

    /// Reverts `key` to the value read.
    pub fn machine_settings_revert(&mut self, id: &str, key: &str) -> bool {
        let Ok(key) = key.parse::<SettingKey>() else {
            return false;
        };
        let model = self.pane_model(id);
        if model.refused.as_ref() == Some(&key) {
            model.refused = None;
        }
        model.touched(&key);
        if model.edits.remove(&key).is_some() {
            return true;
        }
        // A row a test run kept: reverting wants the value from before the run back.
        match model.baseline.remove(&key) {
            Some(before) => {
                model.set_edit(key, before);
                true
            }
            None => false,
        }
    }

    /// Load: the rows of the file become edits (nothing is written). `{"error"}` when the file
    /// has no row at all; otherwise `{"skipped":[line numbers]}`, which is also the status line.
    pub fn machine_settings_load(&mut self, id: &str, text: &str) -> String {
        let read = read_text(text);
        if read.table.is_empty() {
            let line = read.skipped_lines.first().copied().unwrap_or(0);
            let error = if line == 0 {
                "The file has no $n=v line. Nothing was loaded.".to_owned()
            } else {
                format!("Line {line} is not a $n=v line. Nothing was loaded.")
            };
            let model = self.pane_model(id);
            model.failure = Some(error.clone());
            return serde_json::json!({ "error": error }).to_string();
        }
        let model = self.pane_model(id);
        model.refused = None;
        model.failure = (!read.skipped_lines.is_empty()).then(|| {
            let lines: Vec<String> = read.skipped_lines.iter().map(u32::to_string).collect();
            format!("Skipped lines that are not $n=v: {}.", lines.join(", "))
        });
        model.not_changed.clear();
        for (key, text) in read.table.iter() {
            if model.locks.contains_key(key) {
                // The connector keeps a locked row: the file cannot change it (S2-C11).
                let current = model.read.as_ref().and_then(|r| r.table.get(key));
                if current.is_none_or(|c| !same(c, text)) {
                    model.not_changed.insert(key.clone());
                }
                continue;
            }
            model.touched(key);
            model.set_edit(key.clone(), text.clone());
        }
        serde_json::json!({ "skipped": read.skipped_lines }).to_string()
    }

    /// Save: the values shown, changed ones included, as `$n=v` lines; empty with nothing to save.
    #[must_use]
    pub fn machine_settings_save_text(&self, id: &str) -> String {
        self.machine_pane
            .models
            .get(id)
            .map(|m| {
                if m.is_file() {
                    m.file_save_text()
                } else {
                    write_text(&m.wanted(), None)
                }
            })
            .unwrap_or_default()
    }

    /// The `WriteSettings` the panel sends: `{"rows":[..]}` for the changed rows, each with its
    /// read value as `base`; `{}` when nothing differs.
    #[must_use]
    pub fn machine_settings_write_request(&self, id: &str) -> String {
        let Some(model) = self.machine_pane.models.get(id) else {
            return "{}".to_owned();
        };
        let Some(read) = &model.read else {
            return "{}".to_owned();
        };
        if model.is_file() {
            return model.file_request().unwrap_or_else(|| "{}".to_owned());
        }
        let rows = write_rows(&read.table, &model.open_edits()).rows;
        if rows.is_empty() {
            return "{}".to_owned();
        }
        serde_json::json!({ "rows": rows }).to_string()
    }

    /// How many settings of profile `id` differ from the controller (the toggle's pending dot).
    #[must_use]
    pub fn machine_settings_changed(&self, id: &str) -> u32 {
        let n = self
            .machine_pane
            .models
            .get(id)
            .map_or(0, SettingsModel::changed);
        u32::try_from(n).unwrap_or(u32::MAX)
    }

    /// The Settings tab of profile `id` as JSON; `link` is `{"cause":..,"state":..,"owner":..}`.
    #[must_use]
    pub fn machine_settings_view_json(&self, id: &str, link: &str) -> String {
        let link: Link = serde_json::from_str(link).unwrap_or_default();
        let empty = SettingsModel::default();
        let model = self.machine_pane.models.get(id).unwrap_or(&empty);
        let mut pane = view::build(model, &link);
        pane.program = self.program_group(id, link.owner);
        serde_json::to_string(&pane).unwrap_or_else(|_| "null".to_owned())
    }

    /// A typed Program field held to the limits: `{"text","cut","max_lines","max_chars"}`.
    #[must_use]
    pub fn machine_program_limit_json(text: &str) -> String {
        limit_field_json(text)
    }

    /// The Program group of the laser or CNC machine `id` (ADR hg07); an owner edits it on a
    /// machine of their own, a built-in and a member only read it.
    fn program_group(&self, id: &str, owner: bool) -> Option<ProgramView> {
        match self.family_of_record(id)? {
            Family::Laser => {
                let p = self.manufacturing.machine.profiles.find(id)?;
                Some(program_view(
                    &p.values.program,
                    LASER_NAMES,
                    owner && !p.is_builtin(),
                ))
            }
            Family::Cnc => {
                let p = self.cnc_profile(id)?;
                let builtin = curvyo_cnc_core::builtin(id).is_some();
                Some(program_view(
                    &p.values.program,
                    CNC_NAMES,
                    owner && !builtin,
                ))
            }
            Family::Plotter | Family::Embroidery => None,
        }
    }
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
