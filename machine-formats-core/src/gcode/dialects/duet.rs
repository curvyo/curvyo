//! Duet in CNC mode, from the vendor G-code dictionary: `M453` first, `;`
//! comments (`( )` only after `M453`), `G4 P` milliseconds, no `M6`, a pause is `M226`
//! (`M0` stops the job, `M30` deletes a file, so the file just ends), plain drills, no probe
//! (`G38.2` uses the probe's own feed, `G10 L20 P0` is not documented).

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS, Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &["M453", UNITS],
    change: ChangeStyle::ManualPause {
        stop: "M226",
        probe: false,
    },
    drill: DrillStyle::Plain,
    dwell: DwellUnit::Milliseconds,
    note: Some("The machine must be in CNC mode, else stop the job"),
    comment: CommentStyle::Semicolon,
    end: &[],
    arcs: ArcWords::FlatArcs,
    words: Words {
        reverse: true,
        coolant: false,
        pin_outputs: false,
    },
};
