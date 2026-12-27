//! Resolves a canonical program's output words and add-on markers against the machine's logical
//! outputs into switches (`specs/bkdk-canonical-machine-interface` S2-C3 to S2-C5, S2-C7, ADR 57jb).

use std::collections::{BTreeMap, BTreeSet};

use super::parse::Parsed;
use super::program::{Instruction, JobMode, OutputWord as Word};
use super::translate::line_of;
use super::units::{Level, spell};
use super::unsupported::Unsupported;
use crate::gcode::config::{HookId, OutputEntry, OutputKind, OutputNo, OutputTarget};
use crate::gcode::switch::{OutputWord, Switch};
use crate::laser::{AIR_PUMP_ADDON, AirDrive};

/// One hook a translated job calls: what the connector checks against its announced add-ons
/// (S2-C6) before the first byte is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookUse {
    /// The add-on.
    pub id: HookId,
    /// The canonical line of the output word or marker (set when the job is resolved).
    pub line: u32,
    /// The logical output that names the hook, `None` for a hand-written marker or the format-1
    /// air pump's.
    pub output: Option<OutputNo>,
}

/// What an instruction becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// An output change written as it stands.
    Switch(Switch),
    /// The laser's air pump flow, in percent, at this point (the section's air output).
    Flow(u8),
}

/// What the translation needs to resolve a job.
pub(super) struct Route<'a> {
    pub mode: JobMode,
    /// The dialect key, for the refusal of a pin word.
    pub key: &'a str,
    /// Whether the dialect reads pin words (`M62` to `M68` with a pin number).
    pub pins: bool,
    /// The config's logical outputs.
    pub outputs: &'a [OutputEntry],
    /// A laser: the section's air output, when its air choice is `output`.
    pub air_output: Option<OutputNo>,
    /// A laser: how the air pump is driven, when the machine has one.
    pub air: Option<&'a AirDrive>,
}

/// The instructions of a program that are output changes, resolved, and the first one that is not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Resolved {
    actions: BTreeMap<usize, Action>,
    skip: BTreeSet<usize>,
    /// The hooks the job calls, in file order.
    pub(super) hooks: Vec<HookUse>,
    /// The first output change that cannot be written.
    failure: Option<Unsupported>,
}

impl Resolved {
    /// Nothing resolved: every output word is unmapped, every marker but the air pump's refused.
    pub(crate) fn none() -> Self {
        Self::default()
    }

    /// What the instruction at `index` becomes.
    pub(crate) fn action(&self, index: usize) -> Option<&Action> {
        self.actions.get(&index)
    }

    /// Whether the instruction at `index` is a `G4 P0` that the next hook switch writes itself.
    pub(crate) fn skips(&self, index: usize) -> bool {
        self.skip.contains(&index)
    }

    /// `written` with the failure of the resolution in the order of the file: the earlier
    /// refusal wins, and the resolution's on a tie, which names the output.
    pub(super) fn first<T>(&self, written: Result<T, Unsupported>) -> Result<T, Unsupported> {
        match (written, &self.failure) {
            (Ok(done), None) => Ok(done),
            (Ok(_), Some(f)) => Err(f.clone()),
            (Err(w), Some(f)) if f.index <= w.index => Err(f.clone()),
            (Err(w), _) => Err(w),
        }
    }
}

fn word_of(word: Word) -> OutputWord {
    match word {
        Word::OnWithMotion => OutputWord::On,
        Word::OffWithMotion => OutputWord::Off,
        Word::On => OutputWord::OnNow,
        Word::Off => OutputWord::OffNow,
        Word::AnalogWithMotion => OutputWord::Analog,
        Word::Analog => OutputWord::AnalogNow,
    }
}

/// The level of an analog word in whole percent, `None` outside 0 to 100.
fn percent(level: Level) -> Option<u8> {
    let milli = (0..=100_000).contains(&level.0).then_some(level.0)?;
    u8::try_from((milli + 500) / 1000).ok()
}

/// Resolves `parsed` for `route`. A failure is kept in the result, with everything resolved
/// before it, so the writer's own refusal of an earlier instruction can still win.
pub(super) fn resolve(parsed: &Parsed, route: &Route<'_>) -> Resolved {
    let body = &parsed.program.body;
    let mut out = Resolved::default();
    for (index, instruction) in body.iter().enumerate() {
        let step = match instruction {
            Instruction::Output {
                word,
                index: k,
                level,
            } => resolve_output(route, index, *word, *k, *level, body),
            Instruction::Addon { id, value } => resolve_marker(route, index, id, *value, body),
            _ => continue,
        };
        match step {
            Ok(None) => {}
            Ok(Some((action, hook))) => {
                if let Some(mut hook) = hook {
                    hook.line = line_of(parsed, index);
                    out.hooks.push(hook);
                }
                if matches!(&action, Action::Switch(Switch::Hook { .. }))
                    && let Some(dwell) = dwell_before(body, index)
                {
                    out.skip.insert(dwell);
                }
                out.actions.insert(index, action);
            }
            Err(u) => {
                out.failure = Some(u);
                break;
            }
        }
    }
    out
}

type Step = Result<Option<(Action, Option<HookUse>)>, Unsupported>;

fn resolve_output(
    route: &Route<'_>,
    index: usize,
    word: Word,
    k: u16,
    level: Option<Level>,
    body: &[Instruction],
) -> Step {
    let entry = route
        .outputs
        .iter()
        .find(|e| e.output.get() == k)
        .ok_or_else(|| Unsupported::not_mapped(index, k))?;
    let code = format!("M{}", word.code());
    let (kind, is) = match entry.kind {
        OutputKind::Digital => ("digital", word.analog()),
        OutputKind::Analog => ("analog", !word.analog()),
    };
    if is {
        let sets = if word.analog() {
            "an analog"
        } else {
            "a digital"
        };
        return Err(Unsupported::config(
            index,
            format!("output {k} is {kind} and {code} sets {sets} output"),
        ));
    }
    let percent = match level {
        Some(q) => Some(percent(q).ok_or_else(|| {
            Unsupported::out_of_range(index, format!("Q {}", spell(q.0)), "0 to 100")
        })?),
        None => None,
    };
    let word = word_of(word);
    match &entry.target {
        OutputTarget::Pin { number } => {
            if !route.pins {
                return Err(Unsupported::config(
                    index,
                    format!("output {k} is a pin and {} writes no {code}", route.key),
                ));
            }
            let switch = Switch::Pin {
                word,
                pin: *number,
                level: percent,
            };
            Ok(Some((as_action(route, entry, switch, percent), None)))
        }
        OutputTarget::Hook { id, .. } => {
            let value = percent.unwrap_or_else(|| word.digital_value());
            may_stop(route, index, body, &format!("output {k}"))?;
            let hook = HookUse {
                id: id.clone(),
                line: 0,
                output: Some(entry.output),
            };
            let switch = Switch::Hook {
                id: id.clone(),
                value,
            };
            Ok(Some((
                as_action(route, entry, switch, Some(value)),
                Some(hook),
            )))
        }
    }
}

/// The section's air output is the pump's flow; any other output is a switch.
fn as_action(route: &Route<'_>, entry: &OutputEntry, switch: Switch, value: Option<u8>) -> Action {
    match value {
        Some(v) if route.air_output == Some(entry.output) && route.air.is_some() => Action::Flow(v),
        _ => Action::Switch(switch),
    }
}

fn resolve_marker(
    route: &Route<'_>,
    index: usize,
    id: &str,
    value: u8,
    body: &[Instruction],
) -> Step {
    let laser = route.mode == JobMode::Laser;
    if laser && id == AIR_PUMP_ADDON {
        // the section's air pump flow (C28 item 9); without a pump the id stays refused
        return match route.air {
            Some(AirDrive::Marker { id, .. }) => Ok(Some((
                Action::Flow(value),
                Some(HookUse {
                    id: HookId::new(id).ok_or_else(|| Unsupported::addon_not_mapped(index, id))?,
                    line: 0,
                    output: route.air_output,
                }),
            ))),
            Some(AirDrive::Analog { .. }) => Ok(Some((Action::Flow(value), None))),
            None => Err(Unsupported::addon_not_mapped(index, id)),
        };
    }
    let hook = HookId::new(id).ok_or_else(|| Unsupported::addon_not_mapped(index, id))?;
    may_stop(route, index, body, &format!("add-on {id}"))?;
    let hook_use = HookUse {
        id: hook.clone(),
        line: 0,
        output: None,
    };
    let switch = Switch::Hook { id: hook, value };
    Ok(Some((Action::Switch(switch), Some(hook_use))))
}

/// S2-C7: a hook switch waits for the machine to stand, so a spindle job refuses it between two
/// cutting moves; a laser's beam is off at its stops and never refuses (C28 item 1).
fn may_stop(
    route: &Route<'_>,
    index: usize,
    body: &[Instruction],
    what: &str,
) -> Result<(), Unsupported> {
    if route.mode != JobMode::Spindle {
        return Ok(());
    }
    let cutting = |i: &Instruction| {
        matches!(
            i,
            Instruction::Feed { .. } | Instruction::Arc { .. } | Instruction::Drill(_)
        )
    };
    let motion = |i: &&Instruction| {
        matches!(
            i,
            Instruction::Traverse(_)
                | Instruction::Feed { .. }
                | Instruction::Arc { .. }
                | Instruction::Drill(_)
                | Instruction::RasterLine { .. }
        )
    };
    // a dwell (not the `G4 P0` the switch writes itself) or a pause is a stop (ADR 57jb decision 2)
    let own = dwell_before(body, index);
    let motion_or_stop = |(i, ins): &(usize, &Instruction)| {
        motion(ins)
            || matches!(ins, Instruction::Pause)
            || (matches!(ins, Instruction::Dwell(_)) && own != Some(*i))
    };
    let before = body[..index].iter().enumerate().rev().find(motion_or_stop);
    let after = body.iter().enumerate().skip(index + 1).find(motion_or_stop);
    let (before, after) = (before.map(|(_, i)| i), after.map(|(_, i)| i));
    match (before, after) {
        (Some(b), Some(a)) if cutting(b) && cutting(a) => Err(Unsupported::config(
            index,
            format!("{what} is on a hook and the machine cannot stop here"),
        )),
        _ => Ok(()),
    }
}

/// The `G4 P0` right before the hook switch at `index` (comments between), which the switch
/// writes itself.
fn dwell_before(body: &[Instruction], index: usize) -> Option<usize> {
    let before = body[..index]
        .iter()
        .rposition(|i| !matches!(i, Instruction::Comment(_)))?;
    matches!(&body[before], Instruction::Dwell(d) if d.0 == 0).then_some(before)
}
