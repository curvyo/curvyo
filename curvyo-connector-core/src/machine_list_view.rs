//! What the pages show of a connector's machines: the rows, the profile's pick and the sentences
//! that name a machine (`specs/0177` UX notes 2, 5, 6.3 and 7).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::machine_kind::MachineKind;
use crate::message::{Progress, State};

/// What the views read of one machine: a `Machines` entry, or one the stopped connector's file
/// names (without a state).
#[derive(Debug, Clone, Deserialize)]
pub struct Listed {
    /// The machine's id; empty for a file that names none yet.
    #[serde(default)]
    pub id: String,
    /// Its name.
    pub name: String,
    /// The controller kind.
    pub kind: String,
    /// Its jobs run a spindle.
    #[serde(default)]
    pub spindle: bool,
    /// The machine is fixed.
    #[serde(default)]
    pub fixed: bool,
    /// The job state; `None` while nobody answers for it, so nothing is guessed.
    #[serde(default)]
    pub state: Option<State>,
    /// The sentence that explains the state.
    #[serde(default)]
    pub detail: Option<String>,
    /// The controller's alarm text.
    #[serde(default)]
    pub alarm: Option<String>,
    /// Progress of the held job.
    #[serde(default)]
    pub job: Option<Progress>,
    /// Jobs waiting in its list.
    #[serde(default)]
    pub waiting: u32,
}

/// The state of a machine in two looks: the word carries it, never the colour alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pill {
    /// The pill's word.
    pub text: String,
    /// The failure look.
    pub failure: bool,
    /// The full sentence for the tooltip and the accessible name, when the word leaves it out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full: Option<String>,
}

/// One row of the machine list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// The machine's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// "Laser", or "Laser · fixed".
    pub line: String,
    /// Its row shows a lock.
    pub fixed: bool,
    /// The state, `None` while it is unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pill: Option<Pill>,
    /// "Router, Mill, running 42 percent".
    pub label: String,
}

const WAITING: &str = "Waiting for the start at the machine";
const LOST: &str = "Lost the controller";
const FAILED: &str = "Controller failed";

fn pill_of(machine: &Listed) -> Option<Pill> {
    let state = machine.state?;
    let detail = machine.detail.as_deref().filter(|d| !d.is_empty());
    let neutral = |text: &str| (text.to_owned(), false, None);
    let (text, failure, full) = match state {
        State::Idle | State::Done { .. } => neutral("Idle"),
        State::Receiving => neutral("Sending"),
        State::Ready => neutral("Ready"),
        State::AwaitingLocalStart => ("Waiting".to_owned(), false, Some(WAITING.to_owned())),
        State::Running => match &machine.job {
            Some(job) if job.lines > 0 => {
                let percent = u64::from(job.line) * 100 / u64::from(job.lines);
                (format!("Running {} %", percent.min(100)), false, None)
            }
            _ => neutral("Running"),
        },
        State::Paused => neutral("Paused"),
        State::Homing => neutral("Homing"),
        State::Framing => neutral("Framing"),
        State::Jogging => neutral("Jogging"),
        State::Focusing => neutral("Focusing"),
        State::Pulsing => neutral("Pulsing"),
        State::Alarm => (
            "Alarm".to_owned(),
            true,
            machine.alarm.clone().filter(|a| !a.is_empty()),
        ),
        State::NoController => match detail {
            None => neutral("No controller"),
            Some(FAILED) => (FAILED.to_owned(), true, None),
            Some(d) if d.starts_with(LOST) => (LOST.to_owned(), true, Some(d.to_owned())),
            Some(d) => ("No controller".to_owned(), true, Some(d.to_owned())),
        },
    };
    Some(Pill {
        text,
        failure,
        full,
    })
}

fn kind_word(machine: &Listed) -> &'static str {
    MachineKind::of(&machine.kind, machine.spindle).word()
}

/// The rows of `machines`, in the connector's order.
#[must_use]
pub fn rows(machines: &[Listed]) -> Vec<Row> {
    machines
        .iter()
        .map(|machine| {
            let kind = kind_word(machine);
            let pill = pill_of(machine);
            let mut label = format!("{}, {kind}", machine.name);
            if let Some(pill) = &pill {
                let word = pill.full.as_deref().unwrap_or(&pill.text);
                label.push_str(", ");
                label.push_str(&word.to_lowercase().replace('%', "percent"));
            }
            if machine.fixed {
                label.push_str(", fixed at the connector");
            }
            Row {
                id: machine.id.clone(),
                name: machine.name.clone(),
                line: if machine.fixed {
                    format!("{kind} · fixed")
                } else {
                    kind.to_owned()
                },
                fixed: machine.fixed,
                pill,
                label,
            }
        })
        .collect()
}

/// Line 2 of a reachable connector's row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectorLine {
    /// The words.
    pub text: String,
    /// The failure look: a machine of several has a failure.
    pub failure: bool,
}

/// "`<where>` · No machines / Running 42 % / Router: Alarm / 3 machines".
#[must_use]
pub fn connector_line(place: &str, machines: &[Listed]) -> ConnectorLine {
    let failed = (machines.len() > 1)
        .then(|| {
            machines
                .iter()
                .find_map(|m| pill_of(m).filter(|p| p.failure).map(|p| (m, p)))
        })
        .flatten();
    let rest = match (machines, &failed) {
        ([], _) => "No machines".to_owned(),
        ([only], _) => match pill_of(only) {
            Some(pill) => pill.full.filter(|f| f == WAITING).unwrap_or(pill.text),
            None => return plain(place.to_owned()),
        },
        (_, Some((machine, pill))) => format!("{}: {}", machine.name, pill.text),
        (several, None) => format!("{} machines", several.len()),
    };
    ConnectorLine {
        text: format!("{place} · {rest}"),
        failure: failed.is_some(),
    }
}

fn plain(text: String) -> ConnectorLine {
    ConnectorLine {
        text,
        failure: false,
    }
}

/// What the page knows of one profile when it draws the pick.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickFacts {
    /// The machine id of the profile's record.
    #[serde(default)]
    pub held: Option<String>,
    /// Another profile on the same connector holds a machine id.
    #[serde(default)]
    pub others_hold: bool,
    /// Machine id to the names of the other profiles that use it.
    #[serde(default)]
    pub used_by: BTreeMap<String, String>,
}

/// One row of the pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickRow {
    /// The machine's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its kind word.
    pub detail: &'static str,
    /// "Used by Ortur LM3".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// The bound one.
    pub selected: bool,
}

/// The profile's Machine pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pick {
    /// There is something to choose, or something is wrong.
    pub shown: bool,
    /// "Machine: Router", "Machine: none".
    pub label: String,
    /// The connector lacks the held id.
    pub removed: bool,
    /// No machine is bound: none picked, or the bound one is removed.
    pub unbound: bool,
    /// The name of the bound machine when the connector has several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    /// The connector's machines.
    pub rows: Vec<PickRow>,
}

/// The pick of a profile on a connector that lists `machines` (UX notes 5.1).
#[must_use]
pub fn pick(machines: &[Listed], facts: &PickFacts) -> Pick {
    let held = facts.held.as_deref().filter(|id| !id.is_empty());
    let bound = held.and_then(|id| machines.iter().find(|m| m.id == id));
    let removed = held.is_some() && bound.is_none();
    let takes_only = held.is_none() && machines.len() == 1 && !facts.others_hold;
    let shown = !(takes_only || (bound.is_some() && machines.len() == 1));
    let selected = bound.map(|m| m.id.clone());
    Pick {
        shown,
        label: format!("Machine: {}", bound.map_or("none", |m| m.name.as_str())),
        removed,
        unbound: shown && bound.is_none(),
        named: bound.filter(|_| machines.len() > 1).map(|m| m.name.clone()),
        rows: machines
            .iter()
            .map(|m| PickRow {
                id: m.id.clone(),
                name: m.name.clone(),
                detail: kind_word(m),
                status: facts.used_by.get(&m.id).map(|by| format!("Used by {by}")),
                selected: selected.as_deref() == Some(&m.id),
            })
            .collect(),
    }
}

fn list_of(names: &[String]) -> String {
    match names {
        [a, b] => format!("{a} and {b}"),
        _ => names.join(", "),
    }
}

/// The close question for the running jobs on `names` of a connector with several machines
/// (UX notes 7): the sentence and the stop button's word.
#[must_use]
pub fn close_question(names: &[String]) -> (String, &'static str) {
    match names {
        [one] => (
            format!("A job is running on {one}. Stop it before Curvyo closes?"),
            "Stop job",
        ),
        [_, _] => (
            format!(
                "Jobs are running on {}. Stop them before Curvyo closes?",
                list_of(names)
            ),
            "Stop all",
        ),
        _ => (
            format!(
                "{} jobs are running. Stop them before Curvyo closes?",
                names.len()
            ),
            "Stop all",
        ),
    }
}

/// The armed Stop of the connector program while jobs run on `names` (UX notes 6.3).
#[must_use]
pub fn stop_armed(names: &[String]) -> String {
    let jobs = match names {
        [one] => format!("the job on {one}"),
        [_, _] => format!("the jobs on {}", list_of(names)),
        _ => format!("{} running jobs", names.len()),
    };
    format!("Press again to stop connector program and {jobs}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(id: &str, name: &str, kind: &str, state: Option<State>) -> Listed {
        Listed {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            spindle: kind == "grbl-tcp",
            fixed: false,
            state,
            detail: None,
            alarm: None,
            job: None,
            waiting: 0,
        }
    }

    fn running(line: u32) -> Progress {
        Progress {
            job_id: uuid::Uuid::nil(),
            line,
            lines: 100,
            elapsed_ms: 0,
            from_line: None,
            entering: false,
        }
    }

    #[test]
    fn c19_one_connector_with_its_machines() {
        let mut laser = machine("a", "Laser", "grbl-serial", Some(State::Running));
        laser.job = Some(running(42));
        let mut router = machine("b", "Router", "grbl-tcp", Some(State::Alarm));
        router.fixed = true;
        router.alarm = Some("ALARM:1".into());
        let both = [laser, router];
        let shown = rows(&both);
        let pills: Vec<_> = shown
            .iter()
            .map(|r| {
                let pill = r.pill.clone().unwrap();
                (r.line.clone(), pill.text, pill.failure)
            })
            .collect();
        assert_eq!(
            pills,
            [
                ("Laser".to_owned(), "Running 42 %".to_owned(), false),
                ("Mill · fixed".to_owned(), "Alarm".to_owned(), true),
            ]
        );
        assert_eq!(shown[0].label, "Laser, Laser, running 42 percent");
        assert_eq!(
            shown[1].label,
            "Router, Mill, alarm:1, fixed at the connector"
        );
        let line = connector_line("This computer", &both);
        assert_eq!(
            (line.text.as_str(), line.failure),
            ("This computer · Router: Alarm", true)
        );
        let idle = [
            machine("a", "Laser", "fake", Some(State::Idle)),
            machine("b", "Cutter", "hpgl-serial", Some(State::Idle)),
        ];
        assert_eq!(connector_line("x", &idle).text, "x · 2 machines");
        assert_eq!(connector_line("x", &[]).text, "x · No machines");
        assert_eq!(connector_line("x", &idle[..1]).text, "x · Idle");
        // Unknown states draw no pill: never a guess.
        assert!(
            rows(&[machine("a", "Laser", "fake", None)])[0]
                .pill
                .is_none()
        );
    }

    #[test]
    fn c11_the_down_controller_is_named_in_the_pill() {
        let pill = |detail: Option<&str>| {
            let mut m = machine("a", "L", "fake", Some(State::NoController));
            m.detail = detail.map(str::to_owned);
            let p = pill_of(&m).unwrap();
            (p.text, p.failure)
        };
        assert_eq!(pill(None), ("No controller".into(), false));
        assert_eq!(
            pill(Some("Port /dev/x not found")),
            ("No controller".into(), true)
        );
        assert_eq!(pill(Some("Lost the controller: gone")), (LOST.into(), true));
        assert_eq!(pill(Some(FAILED)), (FAILED.into(), true));
    }

    #[test]
    fn c41_the_pick_shows_only_when_there_is_something_to_choose() {
        let one = [machine("a", "Laser", "fake", None)];
        let two = [one[0].clone(), machine("b", "Router", "grbl-tcp", None)];
        let facts = |held: Option<&str>, others_hold| PickFacts {
            held: held.map(str::to_owned),
            others_hold,
            used_by: BTreeMap::from([("b".to_owned(), "Ortur LM3".to_owned())]),
        };
        assert!(!pick(&one, &facts(Some("a"), false)).shown);
        assert!(!pick(&one, &facts(None, false)).shown);
        let held_elsewhere = pick(&one, &facts(None, true));
        assert_eq!(
            (held_elsewhere.shown, held_elsewhere.label.as_str()),
            (true, "Machine: none")
        );
        let none = pick(&two, &facts(None, false));
        assert!(none.shown && none.unbound && !none.removed);
        assert_eq!(none.rows[1].status.as_deref(), Some("Used by Ortur LM3"));
        assert_eq!(none.rows[1].detail, "Mill");
        let bound = pick(&two, &facts(Some("b"), false));
        assert_eq!(bound.label, "Machine: Router");
        assert_eq!(bound.named.as_deref(), Some("Router"));
        assert!(bound.rows[1].selected && !bound.unbound);
        // Removed: shown even when one machine is left, and nothing is taken by itself.
        let removed = pick(&one, &facts(Some("gone"), false));
        assert!(removed.shown && removed.removed && removed.unbound);
        assert!(pick(&[], &facts(None, false)).shown);
    }

    #[test]
    fn c43_the_sentences_name_the_machines() {
        let names: Vec<String> = ["Ortur LM3", "Router", "Cutter"].map(String::from).into();
        assert_eq!(
            close_question(&names[..1]),
            (
                "A job is running on Ortur LM3. Stop it before Curvyo closes?".into(),
                "Stop job"
            )
        );
        assert_eq!(
            close_question(&names[..2]).0,
            "Jobs are running on Ortur LM3 and Router. Stop them before Curvyo closes?"
        );
        assert_eq!(close_question(&names).1, "Stop all");
        assert_eq!(
            stop_armed(&names[..2]),
            "Press again to stop connector program and the jobs on Ortur LM3 and Router"
        );
        assert_eq!(
            stop_armed(&names),
            "Press again to stop connector program and 3 running jobs"
        );
    }
}
