//! A Drill as a canned cycle (`specs/0161-cnc-output` criterion 87, `adrs.md` CN36): `G98` with
//! `G81` or `G83`, one `X Y` line per further hole, `G80` and a rapid to safe height.

use std::fmt::Write as _;

use super::Writer;
use super::number;
use crate::program::DrillHole;

/// One cycle over `holes` (all of the same depth, peck, plane and feed) from the initial level
/// `safe`.
#[allow(clippy::many_single_char_names)] // the G-code's own letters
pub(super) fn write(w: &mut Writer, holes: &[DrillHole], safe: f64) {
    let Some(cycle) = holes.first().copied() else {
        return;
    };
    let holes: Vec<(f64, f64)> = holes.iter().map(|h| (h.x.0, h.y.0)).collect();
    let feed = cycle.feed.map(|f| f.0);
    let Some((&(x, y), rest)) = holes.split_first() else {
        return;
    };
    // Over the first hole at safe height: `G98` returns there between holes.
    w.motion(true, [None, None, Some(safe)], None);
    w.motion(true, [Some(x), Some(y), None], None);
    let depth = number(cycle.bottom.0);
    let r = number(cycle.retract.0);
    let mut line = if let Some(peck) = cycle.peck {
        format!(
            "G98 G83 X{} Y{} Z{depth} R{r} Q{}",
            number(x),
            number(y),
            number(peck.0)
        )
    } else {
        format!("G98 G81 X{} Y{} Z{depth} R{r}", number(x), number(y))
    };
    if let Some(f) = feed {
        // The cycle's feed is always written: the controller may hold another.
        let _ = write!(line, " F{}", number(f));
        w.feed = Some(super::text::micrometres(f));
    }
    w.line(&line);
    for &(x, y) in rest {
        w.line(&format!("X{} Y{}", number(x), number(y)));
    }
    w.line("G80");
    if let Some(&(x, y)) = holes.last() {
        w.at[0] = Some(super::text::micrometres(x));
        w.at[1] = Some(super::text::micrometres(y));
    }
    // After `G80` the Z is the controller's: always write the safe height.
    w.at[2] = None;
    w.motion(true, [None, None, Some(safe)], None);
}
