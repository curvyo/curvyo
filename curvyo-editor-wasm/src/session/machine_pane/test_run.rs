//! The session side of the Test runs step: the events in, the actions for the app out.
//!
//! The rules are `curvyo-library-core`'s (`levels`, the `step` machine); this file feeds events
//! in and turns the actions out into JSON for the app (rows of a Write, a Move, a Cancel). The
//! previous values live here and nowhere else; an app restart forgets them (S4b-C10). The pattern
//! is `test_run_legs.rs`, the panel's view `test_run_view.rs`.

use std::collections::BTreeSet;

use curvyo_connector_core::{
    SettingKey, SettingResult, SettingText, SettingWrite, SettingsTable, WriteOutcome, WriteValue,
    entry_of, write_rows,
};
use curvyo_library_core::{
    Axis, Choice, CurrentValues, Ending, Fact, Kind, Phase, Return, RunAction, RunEvent, Target,
    TestRun, WriteResult, held_above_cap, levels, step,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::assistant::{all_targets, key_of};
use super::enabling::{Link, write_cause};
use super::test_run_legs::{SIZE_XY, SIZE_Z};
use super::test_run_wire::{Wire, classified, ending_word, fact_of, line_of};
use crate::session::Session;

/// One profile's test run and what belongs to it.
#[derive(Debug, Default)]
pub struct TestRunModel {
    /// The run; `None` until the first event or sync builds it.
    pub(super) run: Option<TestRun>,
    /// The Axes pick: Z only (a mill).
    pub(super) z: bool,
    /// The typed size per pick: X Y, then Z.
    pub(super) sizes: [Option<String>; 2],
    /// The direction answers for X and Y: `Some(true)` is Yes.
    pub(super) directions: [Option<bool>; 2],
    /// The `$3` bits the answers flipped (they are changed rows, never written by the check).
    flipped: BTreeSet<u8>,
    /// The controller's words of the last refusal.
    pub(super) words: Option<String>,
    /// The step was left with "I don't know".
    pub(super) skipped: bool,
    /// The write in flight left locked rows out (a restore that could not cover them).
    left_out: bool,
    /// The facts of the last sync, so only a change is an event.
    last: Option<Fact>,
    /// Whether the read may be older than a write that went through unanswered.
    pub(super) reread: Reread,
}

/// The read against the link: after a lost link nothing is built from the read until the
/// settings are read again.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reread {
    /// The last read is newer than the last lost link.
    #[default]
    Fresh,
    /// The link was down since the last read.
    Due,
    /// The link is back and the read was asked for.
    Asked,
}

impl TestRunModel {
    /// The size as the field shows it.
    pub(super) fn size_text(&self) -> String {
        let z = usize::from(self.z);
        self.sizes[z]
            .clone()
            .unwrap_or_else(|| (if z == 1 { SIZE_Z } else { SIZE_XY }).to_owned())
    }
}

/// What the app tells about the head and the machine.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Head {
    #[serde(default)]
    pub(super) at: Option<[f64; 3]>,
    #[serde(default)]
    pub(super) homed: bool,
    /// The controller's own word is a hold (`Hold`, `Door`).
    #[serde(default)]
    pub(super) hold: bool,
}

impl Session {
    /// The values on the controller now (the last read), by target.
    fn read_values(&self, id: &str) -> CurrentValues {
        let mut current = CurrentValues::default();
        let table = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .map(|r| &r.table);
        for target in all_targets() {
            let n = table
                .and_then(|t| t.get(&key_of(target)))
                .and_then(SettingText::number);
            if let Some(v) = n {
                current.insert(target, v);
            }
        }
        current
    }

    /// A run built from the last read for the pick in `model`; `None` before a read and while
    /// the read is older than a lost link.
    pub(super) fn build_run(&self, id: &str, link: &Link, head: &Head) -> Option<TestRun> {
        let (kind, shape) = self.shape_of(id)?;
        self.machine_pane.models.get(id)?.read.as_ref()?;
        if self
            .machine_pane
            .runs
            .get(id)
            .is_some_and(|m| m.reread != Reread::Fresh)
        {
            return None;
        }
        let model = self.machine_pane.runs.get(id);
        let z = model.is_some_and(|m| m.z) && kind == Kind::Mill;
        let axes = if z {
            vec![Axis::Z]
        } else {
            vec![Axis::X, Axis::Y]
        };
        let current = self.read_values(id);
        let all = levels(kind, shape, &current, &axes);
        let above = held_above_cap(kind, shape, &current, &axes);
        let before: Vec<(Target, f64)> = all.first().map_or_else(Vec::new, |l| {
            l.values
                .iter()
                .filter_map(|(t, _)| current.get(*t).map(|v| (*t, v)))
                .collect()
        });
        let known = head.homed && self.points_rates(id).1.is_some();
        let ready = fact_of(link, head) == Fact::Ready;
        Some(TestRun::new(
            kind == Kind::Mill,
            all,
            above,
            before,
            known,
            ready,
        ))
    }

    /// Takes a change of the machine's state or link from the app (`ctx` is the link JSON plus
    /// `at`, `homed` and `hold`): the run follows. Returns the actions it asks for, as `event`
    /// does. A run that is not busy is rebuilt from the last read.
    pub fn machine_test_run_sync(&mut self, id: &str, ctx: &str) -> String {
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        if !link.owner || self.shape_of(id).is_none() {
            return json!({"actions": []}).to_string();
        }
        let events = self.link_events(id, &link, &head);
        let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
        let mut first = Vec::new();
        if model.reread == Reread::Due && link.cause.is_none() {
            // Back after a lost link: the settings are read again before anything is built
            // from them (S4b-C10).
            model.reread = Reread::Asked;
            first.push(json!({"do": "read"}));
        }
        self.feed(id, events, first)
    }

    /// The run's view of the machine and the link in `ctx`, taken at every sync and every
    /// event so no order of calls passes a busy, held or lost machine: the run is refreshed
    /// from the read, and a changed fact or a lost link becomes an event.
    fn link_events(&mut self, id: &str, link: &Link, head: &Head) -> Vec<RunEvent> {
        let fact = fact_of(link, head);
        let lost = link.cause.is_some();
        if lost {
            let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
            if self.machine_pane.models.contains_key(id) {
                model.reread = Reread::Due;
            }
        }
        self.refresh_run(id, link, head);
        let mut events = Vec::new();
        let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
        if model.last != Some(fact) {
            events.push(RunEvent::StateChanged(fact));
        }
        model.last = Some(fact);
        let active = model
            .run
            .as_ref()
            .is_some_and(|r| !matches!(r.phase(), Phase::Setup | Phase::Ended));
        if active && lost {
            events.push(RunEvent::Lost);
        }
        events
    }

    /// A read (or a write's fresh table) came in: the run may be built from it again.
    pub(super) fn test_run_read_taken(&mut self, id: &str) {
        if let Some(model) = self.machine_pane.runs.get_mut(id) {
            model.reread = Reread::Fresh;
        }
    }

    /// One event of the app (`{"event":"confirm","line":"clear","on":true}` and so on): the
    /// actions to do, `{"actions":[..]}`; `{}` for an event that is not one.
    pub fn machine_test_run_event(
        &mut self,
        id: &str,
        event: &str,
        ctx: &str,
        now_ms: i64,
    ) -> String {
        let (Ok(wire), true) = (
            serde_json::from_str::<Wire>(event),
            self.run_allowed(id, ctx),
        ) else {
            return "{}".to_owned();
        };
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        let mut events = self.link_events(id, &link, &head);
        let reread = self
            .machine_pane
            .runs
            .get(id)
            .is_some_and(|m| m.reread != Reread::Fresh);
        // A run, a next level or a restore goes out only over a link that takes a write, and a
        // level only from a read newer than the last lost link.
        let blocked = |wire: &Wire| match wire {
            Wire::Run => reread || write_cause(&link).is_some(),
            Wire::Answer { .. } | Wire::Restore => write_cause(&link).is_some(),
            _ => false,
        };
        if blocked(&wire) {
            return self.feed(id, events, Vec::new());
        }
        let more = match wire {
            Wire::Confirm { line, on } => line_of(&line)
                .map(|l| vec![RunEvent::Confirm(l, on)])
                .unwrap_or_default(),
            Wire::Run => vec![RunEvent::RunLevel],
            Wire::Return { answer } => match answer.as_str() {
                "yes" => vec![RunEvent::ReturnCheck(Return::Yes)],
                "no" => vec![RunEvent::ReturnCheck(Return::No)],
                "not_sure" => vec![RunEvent::ReturnCheck(Return::NotSure)],
                _ => Vec::new(),
            },
            Wire::Answer { choice } => match choice.as_str() {
                "faster" => vec![RunEvent::Answer(Choice::Faster)],
                "keep" => vec![RunEvent::Answer(Choice::Keep)],
                "slower" => vec![RunEvent::Answer(Choice::Slower)],
                "again" => vec![RunEvent::Answer(Choice::RunAgain)],
                _ => Vec::new(),
            },
            Wire::Stop => vec![RunEvent::Stop],
            Wire::FocusLost => vec![RunEvent::FocusLost],
            Wire::PathEnded => vec![RunEvent::PathEnded],
            Wire::PathStopped { text } => {
                let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
                model.words = text;
                vec![RunEvent::PathStopped]
            }
            Wire::Restore => vec![RunEvent::Restore],
            Wire::Written { answer } => self.take_answer(id, &answer, now_ms),
            Wire::Direction { axis, yes } => {
                self.answer_direction(id, &axis, yes);
                Vec::new()
            }
            Wire::Axes { z } => {
                self.pick_axes(id, z, &link, &head);
                Vec::new()
            }
            Wire::Size { text } => {
                let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
                let at = usize::from(model.z);
                model.sizes[at] = Some(text.trim().to_owned());
                Vec::new()
            }
            Wire::Skip => {
                self.machine_pane
                    .runs
                    .entry(id.to_owned())
                    .or_default()
                    .skipped = true;
                Vec::new()
            }
        };
        events.extend(more);
        self.feed(id, events, Vec::new())
    }

    /// Builds the run of `id` from the last read, or takes the fresh numbers into the one that
    /// stands (it keeps its ladder), unless a run is on or holds a level.
    fn refresh_run(&mut self, id: &str, link: &Link, head: &Head) {
        let Some(fresh) = self.build_run(id, link, head) else {
            return;
        };
        let model = self.machine_pane.runs.entry(id.to_owned()).or_default();
        match model.run.as_mut() {
            Some(run) => {
                run.refresh_from(&fresh);
            }
            None => model.run = Some(fresh),
        }
    }

    fn run_allowed(&self, id: &str, ctx: &str) -> bool {
        // An owner only (S4b-C5): a member's call changes nothing and sends nothing.
        serde_json::from_str::<Link>(ctx).is_ok_and(|l| l.owner) && self.shape_of(id).is_some()
    }

    fn pick_axes(&mut self, id: &str, z: bool, link: &Link, head: &Head) {
        let busy = self
            .machine_pane
            .runs
            .get(id)
            .and_then(|m| m.run.as_ref())
            .is_some_and(|r| !matches!(r.phase(), Phase::Setup | Phase::Ended) || r.holds());
        if busy {
            return;
        }
        let mill = self.shape_of(id).is_some_and(|(k, _)| k == Kind::Mill);
        self.machine_pane.runs.entry(id.to_owned()).or_default().z = z && mill;
        let run = self.build_run(id, link, head);
        self.machine_pane.runs.entry(id.to_owned()).or_default().run = run;
    }

    /// The answer of a write the app did: the table goes into the Settings model, and the result
    /// is what the run is told. `{"kind":"written","results","table"}`, or a refusal or failure.
    fn take_answer(&mut self, id: &str, answer: &Value, now_ms: i64) -> Vec<RunEvent> {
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
    fn feed(&mut self, id: &str, events: Vec<RunEvent>, first: Vec<Value>) -> String {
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
    fn note_baseline(&mut self, id: &str, ending: Ending) {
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
    fn rows_of(&mut self, id: &str, values: &[(Target, f64)]) -> Result<Vec<Value>, ()> {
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
    fn answer_direction(&mut self, id: &str, axis: &str, yes: bool) {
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
