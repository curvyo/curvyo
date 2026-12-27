//! grblHAL (criteria 84, 86): `M6` handled by the controller, no length offset.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
    Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, RESET],
    change: ChangeStyle::M6(LengthOffset::None),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::Seconds,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::Helical,
    words: Words {
        pin_outputs: true,
        ..Words::ALL
    },
};
