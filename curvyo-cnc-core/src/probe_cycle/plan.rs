//! The legs of a cycle as the maker reads them before any press (UX 18.5): a label and what is
//! bounded, so nothing moves that was not shown.

use std::fmt::Write as _;

use super::{CycleKind, Params, ProbeAxis, Sign};

/// One row of the legs list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegPlan {
    /// "Probe toward X+, twice".
    pub label: String,
    /// "At most 20.000 mm at 100 mm/min, back 1 mm, again at 20 mm/min"; empty for a plain move.
    pub detail: String,
}

fn touch(axis: ProbeAxis, sign: Sign, twice: bool, travel: f64, p: &Params) -> LegPlan {
    let label = format!(
        "Probe toward {}{}{}",
        axis.letter(),
        sign.glyph(),
        if twice { ", twice" } else { "" }
    );
    let feed = p.feed.get();
    let mut detail = format!("At most {travel:.3} mm at {feed:.0} mm/min");
    if twice {
        let _ = write!(
            detail,
            ", back 1 mm, again at {:.0} mm/min",
            feed * super::SLOW_SHARE
        );
    }
    LegPlan { label, detail }
}

fn plain(label: &str) -> LegPlan {
    LegPlan {
        label: label.to_owned(),
        detail: String::new(),
    }
}

/// The legs of `kind` in order, each as the maker presses it.
#[must_use]
pub fn plan(kind: CycleKind, p: &Params) -> Vec<LegPlan> {
    let t = p.max_travel.get();
    match kind {
        CycleKind::Edge { axis, sign } => vec![touch(axis, sign, true, t, p)],
        CycleKind::ZTouch(_) => {
            vec![
                touch(ProbeAxis::Z, Sign::Minus, true, t, p),
                plain("Back up 2 mm"),
            ]
        }
        CycleKind::Corner { x, y } => vec![
            touch(ProbeAxis::X, x, true, t, p),
            plain("Back to the start"),
            touch(ProbeAxis::Y, y, true, t, p),
        ],
        CycleKind::Centre {
            approx_diameter, ..
        } => {
            let d = approx_diameter.get();
            let first = t.min(d / 2.0 + super::HOLE_MARGIN_MM);
            let second = t.min(d + super::HOLE_MARGIN_MM);
            vec![
                touch(ProbeAxis::X, Sign::Plus, false, first, p),
                touch(ProbeAxis::X, Sign::Minus, false, second, p),
                plain("Back to the middle of X"),
                touch(ProbeAxis::Y, Sign::Plus, false, first, p),
                touch(ProbeAxis::Y, Sign::Minus, false, second, p),
                plain("To the centre"),
            ]
        }
    }
}
