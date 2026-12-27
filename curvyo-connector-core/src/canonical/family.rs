//! The one table of what differs between the controller families a connector drives (ADR fmbs,
//! `specs/bkdk` adrs.md C29, g7d3's pattern): one `match`, no check against a single family
//! elsewhere.

use machine_formats_core::gcode::Dialect;
use machine_formats_core::gcode::canonical::Family;

/// Which restart entry a family's Continue job writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// GRBL's: the mill entry, or the sensor entry when a length is known.
    MillOrSensor,
    /// `LinuxCNC`'s (`G43` of the tool in the spindle).
    LinuxCnc,
    /// Smoothieware's and the Duet's: the mill entry with the dialect's own dwell and mode line.
    Plain(Dialect),
}

/// What a family is and does, as the connector's rules read it.
// each column is one independent fact of the table (adrs.md C29), not a state
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyRow {
    /// The controller's name in the words of a refusal.
    pub name: &'static str,
    /// Takes `M62` to `M68` and add-on markers.
    pub outputs: bool,
    /// Takes laser jobs.
    pub laser: bool,
    /// Continue job works on a laser job; the laser restart is for the GRBL pair only (S4-C11).
    pub laser_continue: bool,
    /// Does not report whether it burns or cuts: a job of either mode is taken by its own mode and
    /// the config's keys decide (the mode rule of S4-C7), instead of one mode the connector was
    /// started with.
    pub takes_either_mode: bool,
    /// The operator homes at the controller: an unhomed controller is `WrongState`
    /// "`<name>` is not homed", not `HomeRequired`.
    pub homed_at_controller: bool,
    /// Names its Z travel itself: no travel and no change plan is "Retract height unknown".
    pub names_travel: bool,
    /// Reports the tool in the spindle, so a continue checks it against the job's.
    pub tool_from_controller: bool,
    /// Reports whether it is homed, so `require_home` can be met; Smoothieware never does (S3j-C1).
    pub reports_homed: bool,
    /// Refuses a job whose config describes a measuring tool change (plate, sensor) instead of
    /// writing the dialect's own change: no silent fallback for a moved machine (Frage r4q1).
    /// `LinuxCNC` still ignores such a description, as its Export does (S3j-C16).
    pub refuses_measuring_change: bool,
    /// The restart entry.
    pub entry: Entry,
}

/// The row of `family`.
#[must_use]
pub const fn row(family: Family) -> FamilyRow {
    match family {
        Family::Grbl => FamilyRow {
            name: "GRBL",
            outputs: true,
            laser: true,
            laser_continue: true,
            takes_either_mode: false,
            homed_at_controller: false,
            names_travel: false,
            tool_from_controller: false,
            reports_homed: true,
            refuses_measuring_change: false,
            entry: Entry::MillOrSensor,
        },
        Family::GrblHal => FamilyRow {
            name: "grblHAL",
            ..row(Family::Grbl)
        },
        Family::LinuxCnc => FamilyRow {
            name: "LinuxCNC",
            outputs: false,
            laser: false,
            laser_continue: false,
            takes_either_mode: false,
            homed_at_controller: true,
            names_travel: true,
            tool_from_controller: true,
            reports_homed: true,
            refuses_measuring_change: false,
            entry: Entry::LinuxCnc,
        },
        Family::Smoothie => FamilyRow {
            name: "Smoothieware",
            outputs: false,
            laser: true,
            laser_continue: false,
            takes_either_mode: true,
            homed_at_controller: false,
            names_travel: false,
            tool_from_controller: false,
            reports_homed: false,
            refuses_measuring_change: true,
            entry: Entry::Plain(Dialect::Smoothie),
        },
        Family::Duet => FamilyRow {
            name: "Duet",
            outputs: false,
            laser: false,
            laser_continue: false,
            takes_either_mode: false,
            homed_at_controller: true,
            names_travel: true,
            tool_from_controller: false,
            reports_homed: true,
            refuses_measuring_change: true,
            entry: Entry::Plain(Dialect::Duet),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_the_words_of_the_refusals() {
        let names: Vec<_> = [
            Family::Grbl,
            Family::GrblHal,
            Family::LinuxCnc,
            Family::Smoothie,
            Family::Duet,
        ]
        .map(|f| row(f).name)
        .into();
        assert_eq!(
            names,
            ["GRBL", "grblHAL", "LinuxCNC", "Smoothieware", "Duet"]
        );
    }

    #[test]
    fn the_existing_families_keep_the_columns_of_the_old_checks() {
        // every old check was `== Family::LinuxCnc`; the GRBL pair is the other side of each
        for f in [Family::Grbl, Family::GrblHal] {
            let r = row(f);
            assert!(r.outputs && r.laser && r.reports_homed && !r.refuses_measuring_change);
            assert!(!r.homed_at_controller && !r.names_travel && !r.tool_from_controller);
            assert_eq!(r.entry, Entry::MillOrSensor);
        }
        let l = row(Family::LinuxCnc);
        assert!(!l.outputs && !l.laser && !l.refuses_measuring_change);
        assert!(l.homed_at_controller && l.names_travel && l.tool_from_controller);
        assert_eq!(l.entry, Entry::LinuxCnc);
    }

    #[test]
    fn smoothie_and_duet_take_no_outputs_or_guide() {
        for f in [Family::Smoothie, Family::Duet] {
            let r = row(f);
            assert!(!r.outputs && !r.tool_from_controller && !r.laser_continue);
            assert!(r.refuses_measuring_change);
            assert!(matches!(r.entry, Entry::Plain(_)));
        }
        assert_eq!(row(Family::Smoothie).entry, Entry::Plain(Dialect::Smoothie));
        assert_eq!(row(Family::Duet).entry, Entry::Plain(Dialect::Duet));
        assert!(!row(Family::Smoothie).homed_at_controller && !row(Family::Smoothie).reports_homed);
        assert!(row(Family::Smoothie).laser && !row(Family::Duet).laser);
        assert!(row(Family::Duet).reports_homed);
        assert!(row(Family::Duet).homed_at_controller && row(Family::Duet).names_travel);
    }
}
