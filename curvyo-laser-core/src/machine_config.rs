//! The pair between a laser profile's values and the `laser` section of the machine config
//! (`specs/bkdk-canonical-machine-interface` S1b-C1, ADR x7wr decision 7), lossless on the values
//! the section holds.

use machine_formats_core::gcode::{
    AirChoice, AirFlow, AirOutput, HookId, LaserSection, MachineConfig, OutputEntry, OutputKind,
    OutputNo, OutputTarget, PinNo,
};
use machine_formats_core::laser::{AirWord, Dialect};

use crate::machine_profile::{OutputFormat, ProfileValues};
use crate::machine_profile_addons::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, air_pump, air_pump_mut,
};

/// The format a dialect is the writer of (the profile's pick holds all five since record 17).
const fn format_of(dialect: Dialect) -> OutputFormat {
    match dialect {
        Dialect::Grbl => OutputFormat::Grbl,
        Dialect::GrblHal => OutputFormat::GrblHal,
        Dialect::Smoothie => OutputFormat::Smoothie,
        Dialect::FluidNc => OutputFormat::FluidNc,
        Dialect::Marlin => OutputFormat::Marlin,
    }
}

// invariant (both helpers): the two crates bound the same numbers, an output of 0 to 15 and a
// flow of 0 to 100, and name an add-on with the same rule (`HookAddonId` mirrors `HookId`).
fn air_flow(flow: FlowPercent) -> AirFlow {
    AirFlow::new(flow.get()).unwrap_or_else(|| unreachable!())
}

fn flow_percent(flow: AirFlow) -> FlowPercent {
    FlowPercent::new(u64::from(flow.get())).unwrap_or_else(|| unreachable!())
}

/// The air choice of `pump` **(Proposal)**: a Controller drive is `analog` whatever the dialect
/// (the values stay lossless; whether the dialect writes `M67` is the translator's), a Hook drive
/// with an add-on is `marker`, and a Hook drive with none chosen is `none` (nothing is written
/// for it today, `AirOut::for_export`).
fn choice_of(pump: Option<&AirPump>) -> AirChoice {
    let Some(pump) = pump else {
        return AirChoice::None;
    };
    match (pump.drive, &pump.hook) {
        (Drive::Controller, _) => AirChoice::Analog {
            // invariant: see above
            output: AirOutput::new(pump.output.get()).unwrap_or_else(|| unreachable!()),
            default_flow_pct: air_flow(pump.default_flow),
        },
        (Drive::Hook, Some(id)) => AirChoice::Marker {
            hook: HookId::new(id.as_str()).unwrap_or_else(|| unreachable!()),
            default_flow_pct: air_flow(pump.default_flow),
        },
        (Drive::Hook, None) => AirChoice::None,
    }
}

/// The config of `values`: its `laser` section holds the dialect, the header and footer lines and
/// the air choice; `spindle` is absent, because a laser profile never fills the mill's section.
#[must_use]
pub fn config_from_profile(values: &ProfileValues) -> MachineConfig {
    let mut section = LaserSection::new(crate::job_write::dialect(values.output_format));
    section.header.clone_from(&values.program.header);
    section.footer.clone_from(&values.program.footer);
    section.air = choice_of(air_pump(&values.addons));
    MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: Vec::new(),
    }
}

/// The config of `values` as an owner's edit writes it when the connector reads format 2 (S2-C15,
/// ADR 57jb decision 3): [`config_from_profile`], but an air pump the connector's `current` config
/// does not already hold is written as an air output with its one `outputs` entry. The entry's
/// number is the one `current` already gave the air (kept once written), else the lowest unused
/// from 1. Every other row of `current` is kept as it is. A pump `current` already holds, and a
/// profile with no pump and no other rows, give the config [`config_from_profile`] gives, so format 1
/// stays format 1 **(Proposal)**. A row of `current` on the pump's own pin or hook is not checked
/// here: the config's type refuses the pair on its own path.
#[must_use]
pub fn config_with_air_output(values: &ProfileValues, current: &MachineConfig) -> MachineConfig {
    let mut config = config_from_profile(values);
    let current_air = current.laser.as_ref().map(|l| &l.air);
    let held = current_air.and_then(|air| match air {
        AirChoice::Output { output, .. } => Some(*output),
        _ => None,
    });
    let pump = air_pump(&values.addons);
    let wanted = choice_of(pump);
    let same = match current_air {
        Some(air) => flat(air, &current.outputs).as_ref() == Some(&wanted),
        None => wanted == AirChoice::None,
    };
    // invariant: `config_from_profile` always makes a laser section
    let section = config.laser.as_mut().unwrap_or_else(|| unreachable!());
    // the rows other than the air's own
    let mut outputs: Vec<OutputEntry> = current
        .outputs
        .iter()
        .filter(|e| held != Some(e.output) || same)
        .cloned()
        .collect();
    if same {
        // invariant: `same` with no air in `current` means `wanted` is none
        section.air = current_air.cloned().unwrap_or(AirChoice::None);
    } else if let Some((target, flow)) = target_of(&wanted) {
        let number = held.unwrap_or_else(|| lowest_unused(&current.outputs));
        let old = current.outputs.iter().find(|e| Some(e.output) == held);
        let target = keep_safe(target, old);
        let entry = OutputEntry {
            output: number,
            name: old.and_then(|e| e.name.clone()),
            kind: OutputKind::Analog,
            target,
        };
        match outputs.iter().position(|e| e.output == number) {
            Some(at) => outputs[at] = entry,
            None => outputs.push(entry),
        }
        section.air = AirChoice::Output {
            output: number,
            default_flow_pct: flow,
        };
    }
    config.outputs = outputs;
    config
}

/// The lowest output number no row holds, from 1. Past 999 there is none to give: 999 is kept and
/// the config's type refuses the repeat with its path.
fn lowest_unused(outputs: &[OutputEntry]) -> OutputNo {
    let n = (1..=OutputNo::MAX)
        .find(|n| outputs.iter().all(|e| e.output.get() != *n))
        .unwrap_or(OutputNo::MAX);
    // invariant: `n` is 1 to 999
    OutputNo::new(u32::from(n)).unwrap_or_else(|| unreachable!())
}

/// The output target and flow of a format-1 air choice, `None` for no air.
fn target_of(choice: &AirChoice) -> Option<(OutputTarget, AirFlow)> {
    match choice {
        AirChoice::Analog {
            output,
            default_flow_pct,
        } => Some((
            OutputTarget::Pin {
                // invariant: an analog output is 0 to 15, as a pin
                number: PinNo::new(u32::from(output.get())).unwrap_or_else(|| unreachable!()),
            },
            *default_flow_pct,
        )),
        AirChoice::Marker {
            hook,
            default_flow_pct,
        } => Some((
            OutputTarget::Hook {
                id: hook.clone(),
                // invariant: 0 is within 0 to 100
                safe: AirFlow::new(0).unwrap_or_else(|| unreachable!()),
            },
            *default_flow_pct,
        )),
        AirChoice::None | AirChoice::Output { .. } => None,
    }
}

/// `target` with the safe value the air's old row held on the same hook (the owner's, not the
/// profile's).
fn keep_safe(target: OutputTarget, old: Option<&OutputEntry>) -> OutputTarget {
    match (target, old.map(|e| &e.target)) {
        (OutputTarget::Hook { id, .. }, Some(OutputTarget::Hook { id: was, safe }))
            if id == *was =>
        {
            OutputTarget::Hook { id, safe: *safe }
        }
        (target, _) => target,
    }
}

/// An air choice in the format-1 terms the profile holds: an output is its pin's `analog` or its
/// hook's `marker`; `None` when the entry the output names is missing or is not analog.
fn flat(choice: &AirChoice, outputs: &[OutputEntry]) -> Option<AirChoice> {
    let AirChoice::Output {
        output,
        default_flow_pct,
    } = choice
    else {
        return Some(choice.clone());
    };
    let entry = outputs
        .iter()
        .find(|e| e.output == *output && e.kind == OutputKind::Analog)?;
    Some(match &entry.target {
        OutputTarget::Pin { number } => AirChoice::Analog {
            // invariant: a pin is 0 to 15, as an analog output
            output: AirOutput::new(number.get()).unwrap_or_else(|| unreachable!()),
            default_flow_pct: *default_flow_pct,
        },
        OutputTarget::Hook { id, .. } => AirChoice::Marker {
            hook: id.clone(),
            default_flow_pct: *default_flow_pct,
        },
    })
}

/// How a job of a machine with `config` carries its air pump's flow (S2-C8): the marker for a
/// format-1 choice, an output word for an air output (`M68` on a hook, `M67` on a pin), nothing for
/// no air. `None` when the air output has no entry in the config (the config is not a send
/// basis; serde refuses it, only a hand-built config can hold it).
#[must_use]
pub fn air_word(config: &MachineConfig) -> Option<AirWord> {
    let Some(section) = &config.laser else {
        return Some(AirWord::None);
    };
    match &section.air {
        AirChoice::None => Some(AirWord::None),
        AirChoice::Analog { .. } | AirChoice::Marker { .. } => Some(AirWord::Marker),
        AirChoice::Output { output, .. } => {
            let entry = config.outputs.iter().find(|e| e.output == *output)?;
            Some(AirWord::Output {
                output: *output,
                on_hook: matches!(entry.target, OutputTarget::Hook { .. }),
            })
        }
    }
}

/// `values` with the fields of `config`'s `laser` section written into them: the output format, the
/// program lines and the air pump. A pump whose choice already equals the section's is left as it
/// is, so the values of the drive not in use and a Hook drive with no add-on survive. A config
/// without a `laser` section leaves the values as they are; the mill's section is never read.
#[must_use]
pub fn profile_with_config(values: &ProfileValues, config: &MachineConfig) -> ProfileValues {
    let Some(section) = &config.laser else {
        return values.clone();
    };
    let mut out = values.clone();
    out.output_format = format_of(section.dialect);
    out.program.header.clone_from(&section.header);
    out.program.footer.clone_from(&section.footer);
    // An air output is the pin or hook its entry names; an entry that is missing leaves the pump.
    let Some(air) = flat(&section.air, &config.outputs) else {
        return out;
    };
    if choice_of(air_pump(&out.addons)) == air {
        return out;
    }
    match &air {
        AirChoice::None => out.addons.retain(|a| !matches!(a, Addon::AirPump(_))),
        AirChoice::Output { .. } => {}
        AirChoice::Analog {
            output,
            default_flow_pct,
        } => {
            let pump = pump_to_edit(&mut out.addons);
            pump.drive = Drive::Controller;
            // invariant: an output of 0 to 15 is one of the profile's
            pump.output =
                AnalogOutput::new(u64::from(output.get())).unwrap_or_else(|| unreachable!());
            pump.default_flow = flow_percent(*default_flow_pct);
        }
        AirChoice::Marker {
            hook,
            default_flow_pct,
        } => {
            let pump = pump_to_edit(&mut out.addons);
            pump.drive = Drive::Hook;
            // invariant: `HookAddonId` names an add-on by the rule of `HookId`
            pump.hook = Some(HookAddonId::parse(hook.as_str()).unwrap_or_else(|| unreachable!()));
            pump.default_flow = flow_percent(*default_flow_pct);
        }
    }
    out
}

/// The profile's pump, added with a new pump's values when it has none: the other drive's values
/// are kept.
fn pump_to_edit(addons: &mut Vec<Addon>) -> &mut AirPump {
    if addons.is_empty() {
        addons.push(Addon::AirPump(AirPump::new(None)));
    }
    // invariant: the list holds a pump, either found or added just above
    air_pump_mut(addons).unwrap_or_else(|| unreachable!())
}
