//! A settings write (ADR fv64): a fresh `$$`, one `$<n>=<v>` line per row that changes, each
//! waited for, stopping at the first refusal, then a final `$$`. One request in flight; the read
//! and the lines go through the controller's own queue, so nothing is written on any other way.

use std::collections::VecDeque;
use std::time::Duration;

use curvyo_connector_core::{
    ErrorCode, Event, SettingKey, SettingResult, SettingText, SettingWrite, SettingsTable,
    WriteOutcome, WriteValue, same,
};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::settings::Settings;
use crate::grbl::texts;

/// Where a write is.
#[derive(Debug, Clone)]
enum Phase {
    /// The first `$$` is in flight.
    Before,
    /// One row's line is out and its `ok` owed.
    Line {
        key: SettingKey,
        old: Option<SettingText>,
        value: WriteValue,
    },
    /// The final `$$` is in flight.
    After,
}

/// A write in flight.
#[derive(Debug, Clone)]
pub(super) struct Write {
    rows: VecDeque<SettingWrite>,
    results: Vec<SettingResult>,
    /// The first read, kept current with every row that got its `ok`.
    table: SettingsTable,
    phase: Phase,
    /// When the line in flight is given up; set at the next tick.
    deadline: Option<Duration>,
}

/// A row's `ok` is waited for this long, as the read's `$$`.
const LINE_LIMIT: Duration = Duration::from_secs(5);

impl GrblController {
    /// `ControllerCommand::WriteSettings`: refused with nothing written unless the controller
    /// stands Idle with nothing of the connector's own in flight.
    pub(super) fn write_settings(&mut self, rows: &[SettingWrite]) {
        let busy = self.stream.is_some()
            || self.stop.is_some()
            || self.jog.is_some()
            || self.pulse.is_some()
            || self.recheck.is_some()
            || self.read.is_some()
            || self.write.is_some()
            || self.home_in_flight();
        if busy || self.state != "Idle" {
            let word = if self.state.is_empty() {
                "unknown"
            } else {
                &self.state
            };
            self.events.push(Event::SettingsWriteFailed {
                code: ErrorCode::WrongState,
                text: format!("Settings are not written now: Controller state: {word}."),
            });
            return;
        }
        self.write = Some(Write {
            rows: rows.iter().cloned().collect(),
            results: Vec::new(),
            table: SettingsTable::default(),
            phase: Phase::Before,
            deadline: None,
        });
        self.start_read();
    }

    /// A `$$` that a write asked for ended: the first one starts the lines, the last one answers.
    pub(super) fn write_read_ended(&mut self, result: Result<Settings, String>) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        match (&write.phase, result) {
            (Phase::Before, Ok(fresh)) => {
                write.table = fresh.to_table();
                self.take_settings(fresh);
                self.write_next();
            }
            (Phase::Before, Err(text)) => {
                self.write = None;
                self.events.push(Event::SettingsWriteFailed {
                    code: ErrorCode::NotRead,
                    text,
                });
            }
            (_, Ok(fresh)) => {
                let table = fresh.to_table();
                self.take_settings(fresh);
                self.finish_write(table);
            }
            // The rows were written but the table after them could not be read: the answer
            // carries the table as the connector knows it from its own writes.
            (_, Err(_)) => {
                let table = write.table.clone();
                self.finish_write(table);
            }
        }
    }

    /// The next row that has to be sent, or the final `$$` when none is left.
    fn write_next(&mut self) {
        loop {
            let Some(write) = self.write.as_mut() else {
                return;
            };
            let Some(row) = write.rows.pop_front() else {
                self.write_final_read();
                return;
            };
            let current = write.table.get(&row.key).cloned();
            let skipped = match (&current, &row.base) {
                (Some(now), Some(base)) if !same(now, base) => Some(WriteOutcome::Changed),
                (Some(now), _) if same(now, &row.value.as_text()) => Some(WriteOutcome::Unchanged),
                (Some(now), _) if now.number().is_none() => Some(WriteOutcome::Refused {
                    text: texts::WRITE_NOT_NUMBER.to_owned(),
                }),
                _ => None,
            };
            if let Some(outcome) = skipped {
                let stop = matches!(outcome, WriteOutcome::Refused { .. });
                write.results.push(SettingResult {
                    key: row.key,
                    outcome,
                });
                if stop {
                    self.refuse_rest();
                    return;
                }
                continue;
            }
            let Some(number) = row.key.number() else {
                write.results.push(SettingResult {
                    key: row.key,
                    outcome: WriteOutcome::Refused {
                        text: texts::WRITE_NOT_NUMBER.to_owned(),
                    },
                });
                self.refuse_rest();
                return;
            };
            let line = format!("${number}={}\n", row.value.as_str());
            self.out.extend_from_slice(line.as_bytes());
            self.owed.push_back(Owed::SettingLine(line.len()));
            write.deadline = None;
            write.phase = Phase::Line {
                key: row.key,
                old: current,
                value: row.value,
            };
            return;
        }
    }

    /// Every row after a refusal is `NotSent`; the final `$$` follows.
    fn refuse_rest(&mut self) {
        if let Some(write) = self.write.as_mut() {
            let rest: Vec<_> = write.rows.drain(..).collect();
            write
                .results
                .extend(rest.into_iter().map(|row| SettingResult {
                    key: row.key,
                    outcome: WriteOutcome::NotSent,
                }));
        }
        self.write_final_read();
    }

    fn write_final_read(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.phase = Phase::After;
        }
        self.start_read();
    }

    /// The owed `ok` or `error:<n>` of a row's line arrived.
    pub(super) fn on_write_line_answer(&mut self, code: Option<u16>) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        let Phase::Line { key, old, value } = std::mem::replace(&mut write.phase, Phase::After)
        else {
            return;
        };
        match code {
            None => {
                write.table.insert(key.clone(), value.as_text());
                write.results.push(SettingResult {
                    key: key.clone(),
                    outcome: WriteOutcome::Written,
                });
                self.events.push(Event::SettingLogged {
                    key,
                    old,
                    new: value,
                });
                self.write_next();
            }
            Some(code) => {
                write.results.push(SettingResult {
                    key,
                    outcome: WriteOutcome::Refused {
                        text: texts::write_error(code),
                    },
                });
                self.refuse_rest();
            }
        }
    }

    /// The write is over: its results and the table go to the asking connection.
    fn finish_write(&mut self, table: SettingsTable) {
        if let Some(write) = self.write.take() {
            self.events.push(Event::SettingsWritten {
                results: write.results,
                table,
            });
        }
    }

    /// A reset, an alarm or the lost link ended what a write waited for: a read in flight ends
    /// as a failed read, a line in flight as a refused row, and the rows after it are not sent.
    pub(super) fn end_settings(&mut self, sentence: &str) {
        self.end_read(Err(sentence.to_owned()));
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if let Phase::Line { key, .. } = &write.phase {
            let key = key.clone();
            write.results.push(SettingResult {
                key,
                outcome: WriteOutcome::Refused {
                    text: sentence.to_owned(),
                },
            });
            let rest: Vec<_> = write.rows.drain(..).collect();
            write
                .results
                .extend(rest.into_iter().map(|row| SettingResult {
                    key: row.key,
                    outcome: WriteOutcome::NotSent,
                }));
            let table = write.table.clone();
            self.finish_write(table);
        }
    }

    /// The limit of the line in flight passed.
    pub(super) fn write_time(&mut self, at: Duration) {
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if !matches!(write.phase, Phase::Line { .. }) {
            return;
        }
        match write.deadline {
            None => write.deadline = Some(at + LINE_LIMIT),
            Some(deadline) if at >= deadline => self.end_settings(texts::WRITE_TIMEOUT),
            Some(_) => {}
        }
    }
}
