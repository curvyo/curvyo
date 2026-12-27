//! What a laser dialect's row cannot say, refused by the controller's name before any byte (ADR zy8h decision 3,
//! `specs/bkdk-canonical-machine-interface` S4-C4 to S4-C6).

use super::parse::Parsed;
use super::program::{Coolant, Instruction};
use super::refusal::{Reason, Refusal};
use crate::laser::{AIR_PUMP_ADDON, AirDrive, Dialect};

fn cannot(line: u32, word: &str, name: &str, what: &str) -> Refusal {
    Refusal::new(line, word, Reason::DialectCannot(format!("{name} {what}")))
}

/// The first refusal in the file's order of what `dialect`'s row cannot say: air assist, the pump's drive, an output, a
/// marker, constant power, a homing job.
pub(super) fn first(parsed: &Parsed, dialect: Dialect, air: Option<&AirDrive>) -> Option<Refusal> {
    let row = dialect.row();
    let name = row.name;
    let drive = match air {
        Some(AirDrive::Analog { .. }) if row.refuses_analog_air() => {
            Some("has no analog air output yet")
        }
        Some(AirDrive::Marker { .. }) if !row.hooks => Some("takes no outputs yet"),
        _ => None,
    };
    let mut found = parsed
        .home_line
        .filter(|_| !row.can_home())
        .map(|line| cannot(line, "(curvyo home)", name, "cannot home from a job yet"));
    for (index, instruction) in parsed.program.body.iter().enumerate() {
        let line = super::translate::line_of(parsed, index);
        if found.as_ref().is_some_and(|f| f.line <= line) {
            break;
        }
        let (word, what) = match instruction {
            Instruction::Coolant(Coolant::Flood) if !row.can_air() => {
                ("M8", "has no air assist word yet")
            }
            Instruction::Coolant(Coolant::Off) if !row.can_air() => {
                ("M9", "has no air assist word yet")
            }
            Instruction::Addon { id, .. } if id == AIR_PUMP_ADDON => match drive {
                Some(what) => (AIR_PUMP_ADDON, what),
                // no drive known (no pump configured): the row's air-assist column decides
                None if !row.can_air() => (AIR_PUMP_ADDON, "has no air assist word yet"),
                // a row with no hook still names itself, as with a drive configured
                None if !row.hooks => (AIR_PUMP_ADDON, "takes no outputs yet"),
                None => continue,
            },
            Instruction::Addon { .. } | Instruction::Output { .. } if !row.takes_outputs() => {
                ("an output", "takes no outputs yet")
            }
            Instruction::LaserArm { dynamic: false } if !row.can_constant() => {
                ("M3", "has no constant power mode")
            }
            _ => continue,
        };
        found = Some(cannot(line, word, name, what));
    }
    found
}
