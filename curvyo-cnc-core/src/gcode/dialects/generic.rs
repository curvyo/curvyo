//! Generic (criterion 26): the words every controller reads. Arcs are `G1` chords, a tool change
//! is an `M0` pause without probe, a Drill is plain moves, `G4 P` seconds with a decimal point.

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "generic",
    database_key: None,
    label: "Generic",
    file_type: "Generic G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: true,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS],
        change: ChangeStyle::ManualPause {
            stop: "M0",
            probe: false,
        },
        drill: DrillStyle::Plain,
        dwell: DwellUnit::SecondsWithPoint,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Chords,
    },
};
