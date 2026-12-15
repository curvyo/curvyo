//! What each controller kind reports of the facts a person would otherwise have to confirm
//! (`specs/3q0n` "What Curvyo can know", S10a-C8): one entry per fact and kind, never empty. A
//! fact is shown only from a report; where the cell says `NotReported` the guide's row stays
//! the operator's word. The `LinuxCNC` field names are **unverified** until the machine simulator
//! (issue 57) shows them (ADR rgmg, Risks).

/// A fact about the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    /// The machine is stopped at the pause.
    Stopped,
    /// Machine and work position.
    Position,
    /// The spindle is on or off.
    Spindle,
    /// The motors are energised.
    MotorsEnergised,
    /// Which tool is in the spindle.
    ToolInSpindle,
    /// The probe pin state.
    ProbePin,
    /// Door and e-stop.
    DoorOrEstop,
    /// A brake or "drives off" per motor.
    Brake,
}

/// A controller kind with a column in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactColumn {
    /// The GRBL family.
    Grbl,
    /// `LinuxCNC` over `linuxcncrsh`.
    Linuxcnc,
}

/// What a controller says of a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// The controller reports it, in this field.
    Reported(&'static str),
    /// It does not.
    NotReported,
}

use Report::{NotReported, Reported};

/// The table: a fact, then its GRBL cell and its `LinuxCNC` cell.
pub const FACTS: [(Fact, Report, Report); 8] = [
    (
        Fact::Stopped,
        Reported("? state Hold or Idle"),
        Reported("get program_status"),
    ),
    (
        Fact::Position,
        Reported("MPos, WPos, WCO"),
        Reported("get abs_act_pos"),
    ),
    (
        Fact::Spindle,
        Reported("A: accessory field, when sent"),
        Reported("get spindle"),
    ),
    (Fact::MotorsEnergised, NotReported, NotReported),
    (Fact::ToolInSpindle, NotReported, Reported("get tool")),
    (
        Fact::ProbePin,
        Reported("Pn:P"),
        Reported("get probe_tripped"),
    ),
    (
        Fact::DoorOrEstop,
        Reported("Door, Pn:D, alarms"),
        Reported("get estop"),
    ),
    (Fact::Brake, NotReported, NotReported),
];

/// What `column` reports of `fact`.
#[must_use]
pub fn report_of(column: FactColumn, fact: Fact) -> Report {
    // invariant: every fact has a row in FACTS (a test walks the enum's variants).
    FACTS.iter().find(|(f, _, _)| *f == fact).map_or(
        NotReported,
        |(_, grbl, linuxcnc)| match column {
            FactColumn::Grbl => *grbl,
            FactColumn::Linuxcnc => *linuxcnc,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s10a_c08_every_fact_has_an_entry_and_none_is_empty() {
        let all = [
            Fact::Stopped,
            Fact::Position,
            Fact::Spindle,
            Fact::MotorsEnergised,
            Fact::ToolInSpindle,
            Fact::ProbePin,
            Fact::DoorOrEstop,
            Fact::Brake,
        ];
        assert_eq!(FACTS.len(), all.len());
        for fact in all {
            assert_eq!(FACTS.iter().filter(|(f, _, _)| *f == fact).count(), 1);
            for column in [FactColumn::Grbl, FactColumn::Linuxcnc] {
                if let Reported(field) = report_of(column, fact) {
                    assert!(!field.is_empty(), "{fact:?} {column:?}");
                }
            }
        }
        // Motors and brakes are no controller concept the row could stand on.
        assert_eq!(report_of(FactColumn::Linuxcnc, Fact::Brake), NotReported);
        assert_eq!(
            report_of(FactColumn::Linuxcnc, Fact::MotorsEnergised),
            NotReported
        );
    }
}
