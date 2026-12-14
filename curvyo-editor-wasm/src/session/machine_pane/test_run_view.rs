//! The Test runs step as the panel draws it (`specs/3q0n` slice 4b, UX 8): what is shown, what is
//! greyed and why, in the words of the notes. Nothing here changes the run.

use curvyo_library_core::{Axis, CheckLine, Ending, Kind, Phase, Return, Rung, Target, TestRun};
use serde::Serialize;

use super::enabling::{Link, write_cause};
use super::test_run::{Head, TestRunModel};
use super::test_run_wire::fact_of;
use super::view::{Control, RowView, row_of};
use crate::session::Session;

#[derive(Debug, Serialize)]
struct Line {
    id: &'static str,
    text: String,
    checked: bool,
}

#[derive(Debug, Serialize)]
struct Rung1 {
    level: usize,
    speed: String,
    accel: String,
    returned: &'static str,
    current: bool,
}

#[derive(Debug, Serialize)]
struct LevelView {
    n: usize,
    of: usize,
    /// "3,750 mm/min", or "X 3,750 · Y 3,000 mm/min".
    rate: String,
    accel: String,
    measure: String,
}

#[derive(Debug, Serialize)]
struct Directions {
    x: Option<bool>,
    y: Option<bool>,
    /// The `$3` row with the flipped bits, when an answer was No.
    row: Option<RowView>,
    /// Check X and Check Y are greyed with this cause, `None` when they can move the head.
    cause: Option<String>,
    /// The first changed key to show in Settings.
    show: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // the panel's independent flags, sent as they are
struct View {
    available: bool,
    mill: bool,
    /// The Axes pick is Z.
    z: bool,
    size: String,
    size_error: Option<&'static str>,
    size_note: Option<String>,
    lines: Vec<Line>,
    phase: &'static str,
    level: Option<LevelView>,
    ladder: Vec<Rung1>,
    run: Control,
    /// The Return check and the choices follow a level.
    answering: bool,
    returned: Option<&'static str>,
    faster: Control,
    keep_label: String,
    keep: bool,
    slower: bool,
    again: bool,
    at_cap: bool,
    show_in_settings: bool,
    restore: Control,
    /// "I don't know" shows only before the first level ran.
    dont_know: bool,
    stop: bool,
    failure: Option<String>,
    summary: Option<String>,
    directions: Directions,
}

fn grouped(v: f64) -> String {
    let n = format!("{:.0}", v.abs());
    let mut out = String::new();
    for (i, c) in n.chars().enumerate() {
        if i > 0 && (n.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if v < -0.5 { format!("-{out}") } else { out }
}

fn value(run: &TestRun, index: usize, target: Target) -> Option<f64> {
    run.levels()
        .get(index)?
        .values
        .iter()
        .find(|v| v.0 == target)
        .map(|v| v.1)
}

/// The rate and acceleration words of level `index`: X and Y named when they differ.
fn words(run: &TestRun, index: usize, axes: &[Axis]) -> (String, String) {
    let per = |make: fn(Axis) -> Target| -> Vec<(Axis, f64)> {
        axes.iter()
            .filter_map(|a| value(run, index, make(*a)).map(|v| (*a, v)))
            .collect()
    };
    let join = |rows: Vec<(Axis, f64)>, unit: &str| {
        let first = rows.first().map_or(0.0, |r| r.1);
        if rows.iter().all(|r| (r.1 - first).abs() < 1e-9) {
            format!("{} {unit}", grouped(first))
        } else {
            let named: Vec<String> = rows
                .iter()
                .map(|(a, v)| format!("{a:?} {}", grouped(*v)))
                .collect();
            format!("{} {unit}", named.join(" · "))
        }
    };
    (
        join(per(Target::MaxRate), "mm/min"),
        join(per(Target::Acceleration), "mm/s²"),
    )
}

fn line_text(line: CheckLine, size: f64) -> (&'static str, String) {
    match line {
        CheckLine::Clear => (
            "clear",
            "Nothing is in the pattern's area: no workpiece, no clamp.".to_owned(),
        ),
        CheckLine::SpindleOff => (
            "spindle_off",
            "The spindle is off and Z is at the top.".to_owned(),
        ),
        CheckLine::HandOnStop => (
            "hand_on_stop",
            "My hand is on the emergency stop.".to_owned(),
        ),
        CheckLine::Marked => (
            "marked",
            "The start point is marked on the machine.".to_owned(),
        ),
        CheckLine::Fits => (
            "fits",
            format!("The {size:.0} × {size:.0} mm pattern fits from where the head stands."),
        ),
    }
}

/// The level the panel shows: the rate, the acceleration and the time of one side.
fn level_view(run: &TestRun, at: usize, axes: &[Axis], size: f64) -> Option<LevelView> {
    if run.levels().is_empty() {
        return None;
    }
    let (rate, accel) = words(run, at, axes);
    let first = value(run, at, Target::MaxRate(axes[0])).unwrap_or(0.0);
    let measure = if first > 0.0 && size > 0.0 {
        format!("{} mm in {:.1} s", size.round(), size / (first / 60.0))
    } else {
        String::new()
    };
    Some(LevelView {
        n: at + 1,
        of: run.levels().len(),
        rate,
        accel,
        measure,
    })
}

fn ladder_of(run: &TestRun, axes: &[Axis]) -> Vec<Rung1> {
    let moving = matches!(run.phase(), Phase::Writing | Phase::Moving);
    run.ladder()
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (speed, accel) = words(run, i, axes);
            Rung1 {
                level: i + 1,
                speed,
                accel,
                returned: rung_word(*r),
                current: i == run.index() && moving,
            }
        })
        .collect()
}

fn phase_word(phase: Phase) -> &'static str {
    match phase {
        Phase::Setup => "setup",
        Phase::Writing => "writing",
        Phase::Moving => "moving",
        Phase::Answering => "answering",
        Phase::Ended => "ended",
    }
}

fn line_views(run: &TestRun, size: f64) -> Vec<Line> {
    run.lines()
        .into_iter()
        .map(|l| {
            let (id, text) = line_text(l, size);
            Line {
                id,
                text,
                checked: run.is_checked(l),
            }
        })
        .collect()
}

fn rung_word(rung: Rung) -> &'static str {
    match rung {
        Rung::Pending => "",
        Rung::Yes => "Yes",
        Rung::No => "No: lost step",
        Rung::NotSure => "Not sure",
        Rung::Stopped => "Stopped",
    }
}

fn plain(enabled: bool, cause: Option<&str>) -> Control {
    Control {
        enabled,
        cause: cause.map(str::to_owned),
        busy: false,
    }
}

impl Session {
    /// The failure line of the last ending, in the controller's words first (UX 8.8).
    fn run_failure(&self, id: &str, run: &TestRun, words: Option<&str>) -> Option<String> {
        let ending = run.ending()?;
        let n = run.index() + 1;
        let said = words.unwrap_or("not accepted");
        // A level that could not be written: the answers of the one before stand, or none do.
        let failed = run.index() + usize::from(run.phase() == Phase::Answering);
        match ending {
            Ending::Lost => Some(format!(
                "Connection lost at level {n}. The controller keeps level {n}."
            )),
            Ending::RestoreFailed => Some(format!(
                "Restore failed: {said}. The controller keeps level {n}."
            )),
            Ending::Refused => Some(format!("Level {} not written: {said}.", failed + 1)),
            Ending::Locked => {
                let model = self.machine_pane.models.get(id)?;
                let keys: Vec<String> = run
                    .levels()
                    .get(failed)?
                    .values
                    .iter()
                    .map(|(t, _)| super::assistant::key_of(*t))
                    .filter(|k| model.locks.contains_key(k))
                    .map(|k| k.to_string())
                    .collect();
                Some(if keys.is_empty() {
                    "Locked, not changed.".to_owned()
                } else {
                    format!("{} locked, not changed.", keys.join(", "))
                })
            }
            _ => None,
        }
    }

    fn run_summary(run: &TestRun, axes: &[Axis]) -> Option<String> {
        let rate = |index: usize| words(run, index, axes).0;
        match (run.ending()?, run.index()) {
            (Ending::Kept, i) => Some(format!("Kept level {} · {}", i + 1, rate(i))),
            (Ending::Slower, i) if i > 0 => Some(format!("Kept level {} · {}", i, rate(i - 1))),
            (Ending::LostStep, i) if i > 0 => Some(format!("Kept level {i} after a lost step")),
            (Ending::Slower | Ending::LostStep, _) => Some("Back to your values".to_owned()),
            _ => None,
        }
    }

    fn directions_view(
        &self,
        id: &str,
        model: &TestRunModel,
        link: &Link,
        cause: Option<&str>,
    ) -> Directions {
        let key = curvyo_connector_core::SettingKey::of(3);
        let row = self.machine_pane.models.get(id).and_then(|m| {
            let flipped = model.directions.contains(&Some(false));
            (flipped && m.shown(&key).is_some())
                .then(|| row_of(m, &key, link.owner, super::view::axes_of(m)))
        });
        Directions {
            x: model.directions[0],
            y: model.directions[1],
            show: row.is_some().then_some("$3"),
            row,
            cause: cause.map(str::to_owned),
        }
    }

    /// The Test runs step of profile `id` as JSON; `ctx` is the link JSON plus the head's facts.
    /// A member and a profile without a machine shape get `{"available":false}`.
    #[must_use]
    pub fn machine_test_run_view_json(&self, id: &str, ctx: &str) -> String {
        let link: Link = serde_json::from_str(ctx).unwrap_or_default();
        let head: Head = serde_json::from_str(ctx).unwrap_or_default();
        let (Some((kind, _)), true) = (self.shape_of(id), link.owner) else {
            return r#"{"available":false}"#.to_owned();
        };
        let empty = TestRunModel::default();
        let model = self.machine_pane.runs.get(id).unwrap_or(&empty);
        let built = match model.run {
            Some(_) => None,
            None => self.build_run(id, &link, &head),
        };
        let Some(run) = model.run.as_ref().or(built.as_ref()) else {
            return serde_json::json!({"available": true, "mill": kind == Kind::Mill, "unread": true})
                .to_string();
        };
        let axes: Vec<Axis> = if model.z {
            vec![Axis::Z]
        } else {
            vec![Axis::X, Axis::Y]
        };
        let (size, size_note, size_error) = self.run_size(id);
        let size_text = model.size_text();
        let cause = write_cause(&link)
            .or_else(|| {
                (model.reread != super::test_run::Reread::Fresh)
                    .then(|| "Read the settings first".to_owned())
            })
            .or_else(|| size_error.map(str::to_owned))
            .or_else(|| run.run_refusal().map(str::to_owned));
        let phase = run.phase();
        let level_at = if phase == Phase::Setup {
            0
        } else {
            run.index()
        };
        let refusal = run.faster_refusal();
        let answering = phase == Phase::Answering;
        let cap_words = "That is the highest the assistant goes";
        let busy = matches!(phase, Phase::Writing | Phase::Moving);
        let direction_cause = write_cause(&link).or_else(|| {
            (fact_of(&link, &head) != curvyo_library_core::Fact::Ready)
                .then(|| "The machine is moving".to_owned())
        });
        let view = View {
            available: true,
            mill: kind == Kind::Mill,
            z: model.z,
            size: size_text,
            size_error,
            size_note,
            lines: line_views(run, size),
            phase: phase_word(phase),
            level: level_view(run, level_at, &axes, size),
            ladder: ladder_of(run, &axes),
            run: Control {
                enabled: cause.is_none(),
                cause: cause.clone(),
                busy,
            },
            answering,
            returned: run.returned().map(|r| match r {
                Return::Yes => "yes",
                Return::No => "no",
                Return::NotSure => "not_sure",
            }),
            faster: plain(answering && refusal.is_none(), refusal),
            keep_label: format!(
                "Keep {}",
                words(run, level_at, &axes)
                    .0
                    .split(' ')
                    .next()
                    .unwrap_or("")
            ),
            keep: answering && matches!(run.returned(), Some(Return::Yes | Return::NotSure)),
            slower: answering && run.returned() == Some(Return::Yes),
            again: answering && run.returned() == Some(Return::NotSure),
            at_cap: answering && refusal == Some(cap_words),
            show_in_settings: answering && refusal == Some(cap_words),
            restore: plain(
                run.holds() && !busy && write_cause(&link).is_none(),
                write_cause(&link).as_deref().filter(|_| run.holds()),
            ),
            dont_know: run.ladder().is_empty() && !model.skipped,
            stop: matches!(phase, Phase::Writing | Phase::Moving | Phase::Answering),
            failure: self.run_failure(id, run, model.words.as_deref()),
            summary: if model.skipped && run.ladder().is_empty() {
                Some("Not tested".to_owned())
            } else {
                Self::run_summary(run, &axes)
            },
            directions: self.directions_view(id, model, &link, direction_cause.as_deref()),
        };
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }
}
