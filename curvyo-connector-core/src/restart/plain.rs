//! The restart entry of a controller that has no coolant words and its own dwell and start-up
//! lines: Smoothieware and the Duet (`specs/bkdk` S3j-C8, S3j-C13).

use super::{Retract, mill::spindle_entry};
use crate::modal::Modal;
use machine_formats_core::gcode::Dialect;
use machine_formats_core::gcode::canonical::Dwell;

/// [`super::mill_entry`]'s order in `dialect`'s words: the dialect's start-up line first (`M453`
/// on a Duet), then `M5` and the fixed modes (no `M9`, the families have no coolant words), the
/// retract, the travel, the spindle, the dwell in the dialect's own unit and the descent. The
/// coolant of the state is not written (Proposal: neither controller takes `M7` to `M9`, and the
/// writer never wrote any for them).
pub(crate) fn plain_entry(modal: &Modal, retract: Retract, dialect: Dialect) -> Vec<String> {
    let start = dialect.mode_line().map(str::to_owned);
    spindle_entry(modal, retract, start, false, |seconds| {
        // invariant: a spin-up is a few seconds, far inside i64 thousandths
        #[allow(clippy::cast_possible_truncation)]
        let dwell = Dwell((seconds * 1000.0).round() as i64);
        dialect.dwell_line(dwell)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jog::JogStep;
    use crate::millimetres::Millimetres;
    use crate::modal::{Reader, Scope, before_each_for};

    fn modal(reader: Reader, text: &str, line: u32) -> Modal {
        before_each_for(reader, text, &[line], Scope::Strict)
            .remove(0)
            .unwrap()
    }

    fn jog() -> String {
        super::super::short(JogStep::Ten.feed().0)
    }

    const JOB: &str =
        "G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG0 X130 Y110\nG1 Z-1 F300\nG1 X140\n";

    #[test]
    fn a_smoothie_entry_is_the_mill_entry_with_its_own_dwell_and_no_coolant() {
        let m = modal(Reader::Smoothie, JOB, 6);
        let got = plain_entry(&m, Retract::Work(Millimetres(30.0)), Dialect::Smoothie);
        assert_eq!(
            got,
            [
                "M5".to_owned(),
                "G21 G90 G17 G94".to_owned(),
                "G0 Z30.000".to_owned(),
                format!("G1 X130.000 Y110.000 F{} S0", jog()),
                "S12000 M3".to_owned(),
                "G4 S3".to_owned(),
                "G1 Z-1.000 F300".to_owned(),
                "G21 G90 G17 G94".to_owned(),
                "G1 F300".to_owned(),
            ]
        );
    }

    #[test]
    fn a_duet_entry_starts_with_cnc_mode_and_waits_in_milliseconds() {
        let text = format!("M453\n{JOB}");
        let m = modal(Reader::Duet, &text, 7);
        let got = plain_entry(&m, Retract::Machine(Millimetres(-1.5)), Dialect::Duet);
        assert_eq!(got[0], "M453");
        assert_eq!(got[1], "M5");
        assert_eq!(got[3], "G53 G0 Z-1.500");
        assert_eq!(got[6], "G4 P3000");
        assert!(!got.iter().any(|l| l == "M9"));
        assert_eq!(got.len(), 10);
    }

    #[test]
    fn the_dwell_the_text_waits_for_is_kept_and_no_dwell_is_written_for_a_spindle_off() {
        let text = "G21 G90\nM3 S9000\nG4 S5\nG0 X1 Y2 Z3\nG1 X5\n";
        let m = modal(Reader::Smoothie, text, 5);
        let got = plain_entry(&m, Retract::Work(Millimetres(10.0)), Dialect::Smoothie);
        assert!(got.contains(&"G4 S5".to_owned()), "{got:?}");
        let off = "G21 G90\nG0 X1 Y2 Z3\nG1 X5\n";
        let m = modal(Reader::Smoothie, off, 4);
        let got = plain_entry(&m, Retract::Work(Millimetres(10.0)), Dialect::Smoothie);
        assert!(!got.iter().any(|l| l.starts_with("G4")), "{got:?}");
    }

    #[test]
    fn the_grbl_entry_bytes_do_not_move() {
        let m = modal(Reader::Grbl, JOB, 6);
        let got = super::super::mill_entry(&m, Retract::Work(Millimetres(30.0)));
        assert_eq!(got[0..3], ["M5", "M9", "G21 G90 G17 G94"]);
        assert!(got.contains(&"G4 P3".to_owned()), "{got:?}");
    }
}
