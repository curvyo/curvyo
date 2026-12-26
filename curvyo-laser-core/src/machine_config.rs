//! The pair between a laser profile's values and the `laser` section of the machine config
//! (`specs/bkdk-canonical-machine-interface` S1b-C1, ADR x7wr decision 7), lossless on the values
//! the section holds.

use machine_formats_core::gcode::{
    AirChoice, AirFlow, AirOutput, HookId, LaserSection, MachineConfig,
};
use machine_formats_core::laser::Dialect;

use crate::machine_profile::{OutputFormat, ProfileValues};
use crate::machine_profile_addons::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, air_pump, air_pump_mut,
};

/// The dialect that writes `format`.
const fn dialect_of(format: OutputFormat) -> Dialect {
    match format {
        OutputFormat::Grbl => Dialect::Grbl,
        OutputFormat::GrblHal => Dialect::GrblHal,
    }
}

/// The format a dialect is the writer of.
const fn format_of(dialect: Dialect) -> OutputFormat {
    match dialect {
        Dialect::Grbl => OutputFormat::Grbl,
        Dialect::GrblHal => OutputFormat::GrblHal,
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
    let mut section = LaserSection::new(dialect_of(values.output_format));
    section.header.clone_from(&values.program.header);
    section.footer.clone_from(&values.program.footer);
    section.air = choice_of(air_pump(&values.addons));
    MachineConfig {
        spindle: None,
        laser: Some(section),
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
    if choice_of(air_pump(&out.addons)) == section.air {
        return out;
    }
    match &section.air {
        AirChoice::None => out.addons.retain(|a| !matches!(a, Addon::AirPump(_))),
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
