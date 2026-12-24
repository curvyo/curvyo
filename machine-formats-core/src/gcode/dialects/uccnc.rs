//! UCCNC (user manual, section 4): `T<n> M6` and `G43 H<n>`, canned drills `G81`/`G83` with `G98`,
//! `M30` ends and rewinds. `G4 P` is milliseconds unless the setting "Measure dwell in seconds
//! instead of msec" is ticked, so the file writes milliseconds and says so in its header.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
    Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, RESET],
    change: ChangeStyle::M6(LengthOffset::Numbered),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::Milliseconds,
    note: Some("Dwell P in milliseconds: UCCNC's default (Dwell in seconds unticked)"),
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::FlatArcs,
    words: Words::ALL,
};
