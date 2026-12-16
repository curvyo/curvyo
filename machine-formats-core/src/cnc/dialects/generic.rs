//! Generic (criterion 26): the words every controller reads. Arcs are `G1` chords, a tool change
//! is an `M0` pause without probe, a Drill is plain moves, `G4 P` seconds with a decimal point.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "generic",
    label: "Generic",
    file_type: "Generic G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: true,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS],
        pause: "M0",
        probe: false,
        length_offset: LengthOffset::None,
        drill: DrillStyle::Plain,
        dwell: DwellUnit::SecondsWithPoint,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Chords,
    },
};
