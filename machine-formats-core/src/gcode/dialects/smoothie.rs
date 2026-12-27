//! Smoothie (smoothieware.org supported G-codes, `Robot.cpp`): `;` comments, `G4 S` whole seconds
//! (`P` is milliseconds or seconds by its grbl mode), no `M6`, `M0` or `M2`: a tool change is
//! `M600` (resume with `M601`), `M30` deletes a file so the file just ends; plain drills; the
//! probe words are GRBL's (`G38.2`, `G10 L20 P0`).

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS, Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS],
    change: ChangeStyle::ManualPause {
        stop: "M600",
        probe: true,
    },
    drill: DrillStyle::Plain,
    dwell: DwellUnit::SecondsWord,
    note: None,
    comment: CommentStyle::Semicolon,
    end: &[],
    arcs: ArcWords::FlatArcs,
    words: Words {
        reverse: false,
        coolant: false,
        pin_outputs: false,
    },
};
