//! The words of Smoothieware and of a Duet that the GRBL reader does not know: the dwell in the
//! controller's own unit, the start-up line and the pause (`specs/bkdk` S3j-C7, S3j-C13).

use super::{Modal, Reader, Scope, Unrebuildable};
use crate::gcode_words::{number, words};

/// The line of Smoothieware (`reader` is `Reader::Smoothie`: `G4 S<seconds>`, `M600`) or of a Duet
/// (any other: `M453`, `G4 P<milliseconds>`, `M226`): its own words, then GRBL's reader.
pub(super) fn read(
    reader: Reader,
    modal: &mut Modal,
    line: &str,
    scope: Scope,
) -> Result<(), Unrebuildable> {
    let Some(all) = words(line) else {
        return modal.line(line, scope);
    };
    let is = |letter: char, value: &str| {
        all.iter()
            .any(|(l, v)| *l == letter && number(v) == number(value))
    };
    let only = |letters: &[char]| all.iter().all(|(l, _)| letters.contains(l) || *l == 'N');
    let word = |letter: char| all.iter().find(|(l, _)| *l == letter).map(|(_, v)| *v);
    let refuse = |text: &str| Err(Unrebuildable::Word(text.to_owned()));
    // the pause and start-up words take no part in the state; a line right after a spindle start
    // that is not the dwell ends the spin-up wait, as in GRBL's reader
    let smoothie = reader == Reader::Smoothie;
    let own_word = if smoothie {
        is('M', "600")
    } else {
        is('M', "453") || is('M', "226")
    };
    // coolant is not rebuilt by the plain entry (restart/plain.rs): refuse by name, never drop it
    for (letter, value) in &all {
        if *letter == 'M' && matches!(number(value), Some(7.0 | 8.0)) {
            return refuse(&format!("M{}", value.trim_start_matches('0')));
        }
    }
    if own_word && only(&['M']) {
        modal.started = false;
        return Ok(());
    }
    if is('G', "4") {
        // the unit of the dwell: S seconds on Smoothie, P milliseconds on a Duet
        let (key, other, scale) = if smoothie {
            ('S', 'P', 1.0)
        } else {
            ('P', 'S', 0.001)
        };
        if word(other).is_some() {
            return refuse(&format!("G4 {other}"));
        }
        let seconds = word(key).and_then(number).map(|v| v * scale);
        let Some(seconds) = seconds.filter(|s| s.is_finite() && *s >= 0.0) else {
            return refuse(&format!("G4 {key}"));
        };
        if !only(&['G', key]) {
            return refuse(&format!("G4 {key}"));
        }
        if std::mem::take(&mut modal.started) {
            modal.spin_up = Some(seconds);
        }
        return Ok(());
    }
    modal.line(line, scope)
}
