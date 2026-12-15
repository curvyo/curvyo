//! The Settings tab's calls on the session for one profile: read, write, edit, load, save.

use super::{
    BTreeSet, Busy, CNC_NAMES, ControllerSettings, Family, LASER_NAMES, Link, ProgramView, Read,
    ReadAnswer, Session, SettingKey, SettingText, SettingsModel, WriteAnswer, WriteOutcome,
    entry_of, failure_of, fill_json, limit_field_json, locks, program_view, read_text, same, view,
    write_rows, write_text,
};

impl Session {
    pub(super) fn pane_model(&mut self, id: &str) -> &mut SettingsModel {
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
