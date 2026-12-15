//! How a test run takes the app's answers to its writes and to the direction question.

use super::{
    Ending, RunAction, RunEvent, Session, SettingKey, SettingResult, SettingWrite, SettingsTable,
    Target, Value, WriteOutcome, WriteResult, WriteValue, classified, ending_word, entry_of, json,
    key_of, step, write_rows,
};

impl Session {
    /// The answer of a write the app did: the table goes into the Settings model, and the result
    /// is what the run is told. `{"kind":"written","results","table"}`, or a refusal or failure.
    pub(super) fn take_answer(&mut self, id: &str, answer: &Value, now_ms: i64) -> Vec<RunEvent> {
        let words = |v: &Value| v["message"].as_str().map(str::to_owned);
        let left_out = self.machine_pane.runs.get(id).is_some_and(|m| m.left_out);
        let result = match answer["kind"].as_str() {
            Some("written") => {
                let ok = self.machine_settings_take_written(
                    id,
                    &json!({"results": answer["results"], "table": answer["table"]}).to_string(),
                    now_ms,
                );
                let results: Vec<SettingResult> =
                    serde_json::from_value(answer["results"].clone()).unwrap_or_default();
                let refused = results.iter().find_map(|r| match &r.outcome {
                    WriteOutcome::Refused { text } => Some(format!("{}: {text}", r.key)),
                    _ => None,
                });
                let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
                model.words = refused;
                match classified(&results) {
                    WriteResult::Ok if left_out || !ok => WriteResult::Locked { any_written: ok },
                    other => other,
                }
            }
            Some("refused" | "ownerRequired" | "notAvailable") => {
                let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
                model.words = words(answer);
                WriteResult::Refused { any_written: false }
            }
            _ => WriteResult::Failed,
        };
        vec![RunEvent::Written(result)]
    }

    /// Feeds `events` to the run and turns every action into JSON after `first`; a level with
    /// nothing to write (the rows already hold the values) or with locked rows is answered at
    /// once, and so is a restore whose every row is locked.
    pub(super) fn feed(&mut self, id: &str, events: Vec<RunEvent>, first: Vec<Value>) -> String {
        let mut out = first;
        let mut queue: std::collections::VecDeque<RunEvent> = events.into();
        while let Some(event) = queue.pop_front() {
            let Some(run) = self
                .machine_pane
                .runs
                .get_mut(id)
                .and_then(|m| m.run.as_mut())
            else {
                break;
            };
            for action in step(run, event) {
                match action {
                    RunAction::Write(rows) => match self.rows_of(id, &rows) {
                        Ok(rows) if rows.is_empty() => {
                            let left_out =
                                self.machine_pane.runs.get(id).is_some_and(|m| m.left_out);
                            queue.push_back(RunEvent::Written(if left_out {
                                WriteResult::Locked { any_written: false }
                            } else {
                                WriteResult::Ok
                            }));
                        }
                        Ok(rows) => out.push(json!({"do": "write", "rows": rows})),
                        Err(()) => queue.push_back(RunEvent::Written(WriteResult::Locked {
                            any_written: false,
                        })),
                    },
                    RunAction::Move => out.push(json!({"do": "move"})),
                    RunAction::Cancel => out.push(json!({"do": "cancel"})),
                    RunAction::End(ending) => {
                        self.note_baseline(id, ending);
                        out.push(json!({"do": "end", "ending": ending_word(ending)}));
                    }
                }
            }
        }
        json!({"actions": out}).to_string()
    }

    /// A run ended with a level kept: the rows draw their dots against the values from before
    /// the run (S4b-C7); a Stop or a restore puts them back, so nothing differs.
    pub(super) fn note_baseline(&mut self, id: &str, ending: Ending) {
        let before: Vec<(Target, f64)> = self
            .machine_pane
            .runs
            .get(id)
            .and_then(|m| m.run.as_ref())
            .map(|r| r.before().to_vec())
            .unwrap_or_default();
        let Some(model) = self.machine_pane.models.get_mut(id) else {
            return;
        };
        match ending {
            Ending::Kept | Ending::Slower | Ending::LostStep => {
                for (target, value) in before {
                    if let Some(text) =
                        entry_of(&key_of(target)).and_then(|e| e.check(&format!("{value:.3}")).ok())
                    {
                        model.baseline.insert(key_of(target), text.as_text());
                    }
                }
            }
            Ending::Stopped | Ending::Restored => model.baseline.clear(),
            _ => {}
        }
    }

    /// The `WriteSettings` rows of `values`, against the last read. `Err` when a row is locked
    /// and the write is a level (nothing is sent, S4b-C6); a restore skips locked rows and the
    /// answer then counts as locked. A restore never trusts the read, which may be older than a
    /// level written without an answer (S4b-C10): every row goes out without a base, and the
    /// connector compares it with the `$$` it reads first (`Unchanged` or written).
    pub(super) fn rows_of(&mut self, id: &str, values: &[(Target, f64)]) -> Result<Vec<Value>, ()> {
        let Some(model) = self.machine_pane.models.get_mut(id) else {
            return Ok(Vec::new());
        };
        let restoring = self
            .machine_pane
            .runs
            .get(id)
            .and_then(|m| m.run.as_ref())
            .is_some_and(|r| {
                r.holds()
                    && r.before().iter().all(|b| {
                        values
                            .iter()
                            .any(|v| v.0 == b.0 && (v.1 - b.1).abs() < 1e-6)
                    })
            });
        if !restoring {
            model.baseline.clear();
        }
        let mut wanted = SettingsTable::default();
        let mut left_out = false;
        for (target, value) in values {
            let key = key_of(*target);
            if model.locks.contains_key(&key) {
                if !restoring {
                    return Err(());
                }
                left_out = true;
                continue;
            }
            let Some(entry) = entry_of(&key) else {
                continue;
            };
            if let Ok(v) = entry.check(&format!("{value:.3}")) {
                wanted.insert(key.clone(), v.as_text());
                model.ran.insert(key);
            }
        }
        let rows = if restoring {
            wanted
                .iter()
                .filter_map(|(key, text)| {
                    Some(SettingWrite {
                        key: key.clone(),
                        value: WriteValue::new(text.as_str()).ok()?,
                        base: None,
                    })
                })
                .collect()
        } else {
            model
                .read
                .as_ref()
                .map(|r| write_rows(&r.table, &wanted).rows)
                .unwrap_or_default()
        };
        self.machine_pane
            .runs
            .entry(id.to_owned())
            .or_default()
            .left_out = left_out;
        Ok(rows.iter().map(|r| json!(r)).collect())
    }

    /// A direction answer: a No flips the direction mask bit of the axis as a changed row of
    /// the Settings model (never written here, S4b-C11), a Yes takes it back.
    pub(super) fn answer_direction(&mut self, id: &str, axis: &str, yes: bool) {
        let bit = match axis {
            "x" => 0,
            "y" => 1,
            _ => return,
        };
        let key = SettingKey::of(3);
        let has_row = self
            .machine_pane
            .models
            .get(id)
            .is_some_and(|m| m.shown(&key).is_some());
        let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
        model.directions[usize::from(bit)] = Some(yes);
        let flipped = model.flipped.contains(&bit);
        if has_row && yes == flipped {
            if yes {
                model.flipped.remove(&bit);
            } else {
                model.flipped.insert(bit);
            }
            self.machine_settings_toggle(id, "$3", bit);
        }
    }
}
