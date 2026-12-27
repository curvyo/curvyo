//! The Set up tab's session side: the answers in the profile record, the proposals as changed rows
//! of the Settings model, and the view (`specs/3q0n` slice 1b, ADR s0nm decision 4).
//!
//! The rule is `curvyo-library-core`'s `propose`; this file maps its targets to `$` keys and keeps
//! the rows the assistant made apart from the rows the maker typed. Nothing leaves the session
//! before Write: the rows go out through the slice 1 write request.

use curvyo_connector_core::{SettingKey, SettingText, SettingsTable, entry_of, write_rows};
use curvyo_library_core::{
    Axis, CurrentValues, HomingFeed, Kind, LibraryWrite, MachineShape, Mark, Target, propose,
};
use serde::Serialize;

use super::enabling::{Link, write_cause};
use super::view::{Control, RowView, row_of};
use super::{Busy, SettingsModel};
use crate::session::Session;

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

/// The `$` number of `target` (ADR s0nm decision 4: the GRBL family).
pub(super) fn key_of(target: Target) -> SettingKey {
    let index = |a: Axis| match a {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    };
    SettingKey::of(match target {
        Target::MaxRate(a) => 110 + index(a),
        Target::Acceleration(a) => 120 + index(a),
        Target::JunctionDeviation => 11,
        Target::HomingFeeds(HomingFeed::Seek) => 25,
        Target::HomingFeeds(HomingFeed::Feed) => 24,
        Target::HomingFeeds(HomingFeed::PullOff) => 27,
    })
}

pub(super) fn all_targets() -> Vec<Target> {
    let mut all = Vec::new();
    for a in AXES {
        all.push(Target::MaxRate(a));
        all.push(Target::Acceleration(a));
    }
    all.push(Target::JunctionDeviation);
    for f in [HomingFeed::Seek, HomingFeed::Feed, HomingFeed::PullOff] {
        all.push(Target::HomingFeeds(f));
    }
    all
}

impl SettingsModel {
    /// The value the maker has: what the controller said, or what the maker typed over it; never
    /// a row the assistant made (it proposes against what is there).
    fn base(&self, key: &SettingKey) -> Option<f64> {
        let typed = self.edits.get(key).filter(|_| !self.assisted.contains(key));
        typed
            .or_else(|| self.read.as_ref().and_then(|r| r.table.get(key)))
            .and_then(SettingText::number)
    }

    fn current(&self) -> CurrentValues {
        let mut current = CurrentValues::default();
        for target in all_targets() {
            if let Some(v) = self.base(&key_of(target)) {
                current.insert(target, v);
            }
        }
        current
    }

    /// Forgets that the assistant made `key`: the maker's edit, revert or load owns it now.
    pub(super) fn touched(&mut self, key: &SettingKey) {
        self.assisted.remove(key);
        self.hand.insert(key.clone());
    }

    /// Keeps only the marks of rows that still are edits (after a read or a write).
    pub(super) fn forget_ended(&mut self) {
        let edits = &self.edits;
        self.assisted.retain(|k| edits.contains_key(k));
        self.hand.retain(|k| edits.contains_key(k));
    }
}

/// One row of the summary: the settings row with the assistant's mark.
#[derive(Debug, Serialize)]
struct SetupRow {
    #[serde(flatten)]
    row: RowView,
    /// The value the controller has, `None` before a read or when it did not list the number.
    read: Option<String>,
    /// `plain`, `raise` or `your_value`.
    mark: &'static str,
}

/// A typed number of step 3 (travel, spindle range) when nothing was read.
#[derive(Debug, Serialize)]
struct Field {
    key: String,
    name: &'static str,
    unit: &'static str,
    value: String,
}

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // the tab's independent flags, sent as they are
struct SetupView {
    /// The viewer may use the tab (an owner).
    available: bool,
    /// A mill: Z, a frame and a spindle range are asked.
    mill: bool,
    /// The profile has answers: the first open shows this tab.
    has_answers: bool,
    answers: curvyo_library_core::ShapeJson,
    /// The rigidity step 1's class suggests.
    rigidity_prefill: Option<&'static str>,
    /// A read exists.
    read: bool,
    class_line: String,
    notes: Vec<&'static str>,
    rows: Vec<SetupRow>,
    /// Typed numbers asked only when nothing was read.
    fields: Vec<Field>,
    write: Control,
    write_count: usize,
    failure: Option<String>,
}

impl Session {
    pub(super) fn shape_of(&self, id: &str) -> Option<(Kind, MachineShape)> {
        if let Some(record) = self.manufacturing.cnc.find(id) {
            return Some((Kind::Mill, record.shape));
        }
        let profile = self.manufacturing.machine.profiles.find(id)?;
        Some((Kind::Laser, profile.shape))
    }

    /// Stores the answers in the profile record: a plain library write, no history step.
    fn store_shape(&mut self, id: &str, shape: MachineShape, now_ms: i64) {
        if let Some(mut record) = self.manufacturing.cnc.find(id).cloned() {
            if record.shape == shape {
                return;
            }
            record.shape = shape;
            record.modified = now_ms;
            let text = crate::session::cnc::write_record(&record);
            self.manufacturing.cnc.put(record);
            self.manufacturing.machine.queue(LibraryWrite::Write {
                id: id.to_owned(),
                text,
            });
        } else {
            let machine = &mut self.manufacturing.machine;
            if let Some(write) = machine.profiles.set_shape(id, shape, now_ms) {
                machine.push_library_write(write);
            }
        }
    }

    /// The assistant's rows as changed rows: the rows it made before go, then each proposal that
    /// the maker has not touched is set, so a row the maker typed keeps the maker's value.
    pub(super) fn apply_proposals(&mut self, id: &str) {
        let Some((kind, shape)) = self.shape_of(id) else {
            return;
        };
        let model = self.pane_model(id);
        for key in std::mem::take(&mut model.assisted) {
            model.edits.remove(&key);
        }
        let proposed = propose(kind, shape, &model.current());
        for p in proposed.proposals {
            let key = key_of(p.target);
            if p.mark == Mark::YourValue || model.hand.contains(&key) || model.ran.contains(&key) {
                continue;
            }
            if model.locks.contains_key(&key) {
                // The connector keeps it: listed as "locked, not changed", never an edit (S1b-C11).
                continue;
            }
            let Some(entry) = entry_of(&key) else {
                continue;
            };
            let Ok(value) = entry.check(&format!("{:.3}", p.value)) else {
                continue;
            };
            let before = model.edits.contains_key(&key);
            model.set_edit(key.clone(), value.as_text());
            if model.edits.contains_key(&key) && !before {
                model.assisted.insert(key);
            }
        }
    }

    /// Takes answers `{"field":"word",...}` (`unknown`, a stored word, or `""`): they are stored
    /// in the profile record and the proposals follow. False, nothing changed, for a field or a
    /// word that is not known.
    pub fn machine_setup_answer(&mut self, id: &str, answers: &str, now_ms: i64) -> bool {
        let Ok(map) = serde_json::from_str::<std::collections::BTreeMap<String, String>>(answers)
        else {
            return false;
        };
        let Some((_, mut shape)) = self.shape_of(id) else {
            return false;
        };
        if !map.iter().all(|(field, word)| shape.set(field, word)) {
            return false;
        }
        self.store_shape(id, shape, now_ms);
        let model = self.pane_model(id);
        model.ran.clear();
        model.baseline.clear();
        self.apply_proposals(id);
        true
    }

    /// The rows of the assistant's summary: those it proposes (or leaves as "your value"), as the
    /// panel draws them.
    fn setup_rows(&self, id: &str, owner: bool) -> Vec<(SetupRow, SettingKey)> {
        let (Some((kind, shape)), Some(model)) =
            (self.shape_of(id), self.machine_pane.models.get(id))
        else {
            return Vec::new();
        };
        let axes = super::view::axes_of(model);
        propose(kind, shape, &model.current())
            .proposals
            .into_iter()
            .map(|p| {
                let key = key_of(p.target);
                let mut row = row_of(model, &key, owner, axes);
                if row.locked {
                    // A proposal the connector would keep: said, not counted.
                    let proposed = entry_of(&key)
                        .and_then(|e| e.check(&format!("{:.3}", p.value)).ok())
                        .map(|v| v.as_text());
                    let read = model.read.as_ref().and_then(|r| r.table.get(&key));
                    let differs = match (proposed, read) {
                        (Some(p), Some(r)) => !curvyo_connector_core::same(&p, r),
                        (Some(_), None) => true,
                        _ => false,
                    };
                    row.note = differs.then_some("locked, not changed");
                }
                let your = p.mark == Mark::YourValue;
                if your {
                    row.editable = false;
                    row.changed = false;
                    row.was = None;
                }
                let read = model
                    .read
                    .as_ref()
                    .and_then(|r| r.table.get(&key))
                    .map(ToString::to_string);
                let mark = match p.mark {
                    Mark::Plain => "plain",
                    Mark::Raise => "raise",
                    Mark::YourValue => "your_value",
                };
                (SetupRow { row, read, mark }, key)
            })
            .collect()
    }

    /// The `WriteSettings` of the Set up tab: `{"rows":[..]}` for the changed rows the summary
    /// lists and nothing else, each with its read value as `base`; `{}` when none differ.
    #[must_use]
    pub fn machine_setup_write_request(&self, id: &str) -> String {
        let Some(read) = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
        else {
            return "{}".to_owned();
        };
        let model = &self.machine_pane.models[id];
        let mut wanted = SettingsTable::default();
        for (row, key) in self.setup_rows(id, true) {
            if let Some(text) = model
                .edits
                .get(&key)
                .filter(|_| row.mark != "your_value" && !row.row.locked)
            {
                wanted.insert(key, text.clone());
            }
        }
        let rows = write_rows(&read.table, &wanted).rows;
        if rows.is_empty() {
            return "{}".to_owned();
        }
        serde_json::json!({ "rows": rows }).to_string()
    }

    /// The Set up tab of profile `id` as JSON; `link` is as the Settings tab's. A member gets
    /// `{"available":false}`: the tab is not in the strip.
    #[must_use]
    pub fn machine_setup_view_json(&self, id: &str, link: &str) -> String {
        let link: Link = serde_json::from_str(link).unwrap_or_default();
        let Some((kind, shape)) = self.shape_of(id) else {
            return r#"{"available":false}"#.to_owned();
        };
        if !link.owner || link.settings_only {
            return r#"{"available":false}"#.to_owned();
        }
        let empty = SettingsModel::default();
        let model = self.machine_pane.models.get(id).unwrap_or(&empty);
        let proposed = propose(kind, shape, &model.current());
        let rows: Vec<SetupRow> = self
            .setup_rows(id, true)
            .into_iter()
            .map(|(row, _)| row)
            .collect();
        let write_count =
            serde_json::from_str::<serde_json::Value>(&self.machine_setup_write_request(id))
                .ok()
                .and_then(|v| v["rows"].as_array().map(Vec::len))
                .unwrap_or(0);
        let cause = write_cause(&link)
            .or_else(|| model.read.is_none().then(|| "Not read yet".to_owned()))
            .or_else(|| (model.busy == Some(Busy::Reading)).then(|| "Reading".to_owned()))
            .or_else(|| (model.busy == Some(Busy::Writing)).then(|| "Writing".to_owned()))
            .or_else(|| {
                model
                    .everything_locked()
                    .then(|| "Everything locked".to_owned())
            })
            .or_else(|| (write_count == 0).then(|| "Nothing changed".to_owned()));
        let fields = if model.read.is_some() {
            Vec::new()
        } else {
            let numbers: &[u16] = match kind {
                Kind::Laser => &[130, 131],
                Kind::Mill => &[130, 131, 132, 30, 31],
            };
            numbers
                .iter()
                .filter_map(|n| {
                    let key = SettingKey::of(*n);
                    let entry = entry_of(&key)?;
                    Some(Field {
                        name: entry.name,
                        unit: entry.unit.label(),
                        value: model
                            .shown(&key)
                            .map(ToString::to_string)
                            .unwrap_or_default(),
                        key: key.to_string(),
                    })
                })
                .collect()
        };
        let view = SetupView {
            available: true,
            mill: kind == Kind::Mill,
            has_answers: !shape.is_empty(),
            answers: shape.words(),
            rigidity_prefill: shape.rigidity_prefill(),
            read: model.read.is_some(),
            class_line: proposed.class_line,
            notes: proposed.notes,
            rows,
            fields,
            write: Control {
                enabled: cause.is_none(),
                busy: model.busy == Some(Busy::Writing),
                cause,
            },
            write_count,
            failure: model.failure.clone(),
        };
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }
}
