//! `LinuxCNC`: `G43` after `M6` and blending within the flattening tolerance.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "linuxcnc",
    label: "LinuxCNC",
    file_type: "LinuxCNC G-code",
    extension: "ngc",
    pick_detail: ".ngc",
    can_send: false,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, RESET, "G64 P0.01"],
        pause: "M0",
        probe: false,
        length_offset: LengthOffset::Loaded,
        drill: DrillStyle::Canned,
        dwell: DwellUnit::Seconds,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Helical,
    },
};
