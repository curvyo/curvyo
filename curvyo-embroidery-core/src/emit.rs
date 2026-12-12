//! The stitch list writer of the plan (`specs/0160-embroidery` criteria 10, 15, `adrs.md` EM3,
//! EM10): jumps from the work-area centre, trims, jumps and colour changes between blocks; a step
//! longer than the limit is split into equal parts of whole tenths.

use crate::operation::ThreadColour;
use crate::profile::DST_MAX_STITCH;
use crate::sewing_order::TrimAfter;
use crate::stitch::{Stitch, StitchKind, StitchPoint, TenthMm};

/// A travel between two blocks of one colour longer than this is a trim (Proposal: 5 mm).
pub const TRIM_ABOVE: TenthMm = TenthMm::new(50);

/// The points that split the step `from` to `to` into equal parts no longer than `max` in X or
/// Y, each rounded to whole tenths, `to` last (EM3: the parts sum exactly).
pub(crate) fn split(from: StitchPoint, to: StitchPoint, max: TenthMm) -> Vec<StitchPoint> {
    let (dx, dy) = (to.x.get() - from.x.get(), to.y.get() - from.y.get());
    let longest = dx.unsigned_abs().max(dy.unsigned_abs());
    let max = max.get().unsigned_abs().max(1);
    let parts = longest.div_ceil(max).max(1);
    (1..=parts)
        .map(|k| {
            let at = |a: i32, d: i32| {
                let t = f64::from(k) / f64::from(parts);
                TenthMm::of_mm((f64::from(a) + f64::from(d) * t) / 10.0)
            };
            StitchPoint {
                x: at(from.x.get(), dx),
                y: at(from.y.get(), dy),
            }
        })
        .collect()
}

/// Builds the stitch list block by block.
pub(crate) struct Emitter {
    stitches: Vec<Stitch>,
    at: StitchPoint,
    thread: Option<ThreadColour>,
    /// A travel longer than this between blocks of one colour is a trim (criterion 111).
    trim_over: TenthMm,
    /// The last block's item (operation, item) and its operation's Trim after.
    last: Option<((usize, usize), TrimAfter)>,
}

impl Emitter {
    /// A list that starts at the work-area centre, trimming travels longer than `trim_over`.
    pub(crate) const fn new(trim_over: TenthMm) -> Self {
        Self {
            stitches: Vec::new(),
            at: StitchPoint::ORIGIN,
            thread: None,
            trim_over,
            last: None,
        }
    }

    /// How many stitches are written.
    pub(crate) fn len(&self) -> usize {
        self.stitches.len()
    }

    fn push(&mut self, at: StitchPoint, kind: StitchKind) {
        self.stitches.push(Stitch { at, kind });
        self.at = at;
    }

    fn travel(&mut self, to: StitchPoint) {
        if to == self.at {
            return;
        }
        for point in split(self.at, to, DST_MAX_STITCH) {
            self.push(point, StitchKind::Jump);
        }
    }

    /// Starts a block of item `item` (operation, item) at `start` in `thread`, its operation's
    /// Trim after `after` (criteria 10, 111): a colour change before a new colour; in the same
    /// colour after another item a trim as the last item's Trim after says (Automatic: a travel
    /// over Trim over); the jumps there, and the first needle point at `start`.
    #[cfg(test)]
    pub(crate) fn enter(
        &mut self,
        start: StitchPoint,
        thread: ThreadColour,
        item: (usize, usize),
        after: TrimAfter,
    ) {
        self.enter_joined(start, thread, item, (after, None));
    }

    /// Starts a block as `enter` does, with the block's own join inside its item: `Some(true)`
    /// trims before it, `Some(false)` never does, `None` follows Trim over (a Lettering's Trim,
    /// criterion 188).
    pub(crate) fn enter_joined(
        &mut self,
        start: StitchPoint,
        thread: ThreadColour,
        item: (usize, usize),
        (after, join): (TrimAfter, Option<bool>),
    ) {
        let same_item = self.last.is_some_and(|(last, _)| last == item);
        let rule = match self.last {
            Some((last, rule)) if last != item => rule,
            _ => TrimAfter::Automatic,
        };
        let far = self.at.distance_mm(start) > self.trim_over.mm();
        let trims = match join {
            Some(own) if same_item => own && start != self.at,
            _ => {
                (rule == TrimAfter::Always && start != self.at)
                    || (rule == TrimAfter::Automatic && far)
            }
        };
        match self.thread {
            Some(current) if current != thread => self.push(self.at, StitchKind::ColourChange),
            Some(_) if trims => {
                self.push(self.at, StitchKind::Trim);
            }
            _ => {}
        }
        self.last = Some((item, after));
        self.thread = Some(thread);
        self.travel(start);
        self.push(start, StitchKind::Normal);
    }

    /// Sews to each of `points` in turn, already split to the limit ([`crate::item_stitches`]).
    pub(crate) fn sew_split(&mut self, points: &[StitchPoint]) {
        for &to in points {
            self.push(to, StitchKind::Normal);
        }
    }

    /// The list with its end record.
    pub(crate) fn finish(mut self) -> Vec<Stitch> {
        if !self.stitches.is_empty() {
            self.push(self.at, StitchKind::End);
        }
        self.stitches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(stitches: &[Stitch]) -> Vec<StitchKind> {
        stitches.iter().map(|s| s.kind).collect()
    }

    #[test]
    fn a_30_mm_travel_is_three_jumps_and_a_long_stitch_is_split() {
        use StitchKind::{End, Jump, Normal};
        let mut e = Emitter::new(TRIM_ABOVE);
        let red = ThreadColour::rgb(200, 0, 0);
        e.enter(StitchPoint::new(300, 0), red, (0, 0), TrimAfter::Automatic);
        e.sew_split(&split(
            StitchPoint::new(300, 0),
            StitchPoint::new(300, 250),
            DST_MAX_STITCH,
        ));
        let s = e.finish();
        assert_eq!(
            kinds(&s),
            [Jump, Jump, Jump, Normal, Normal, Normal, Normal, End]
        );
        assert_eq!(s[0].at, StitchPoint::new(100, 0), "criterion 15");
        for pair in s.windows(2) {
            let d = (pair[1].at.x.get() - pair[0].at.x.get()).abs();
            assert!(d <= 121 && (pair[1].at.y.get() - pair[0].at.y.get()).abs() <= 121);
        }
    }

    #[test]
    fn a_long_travel_trims_a_short_one_jumps_and_a_new_colour_changes() {
        use StitchKind::{ColourChange, End, Jump, Normal, Trim};
        let red = ThreadColour::rgb(200, 0, 0);
        let blue = ThreadColour::rgb(0, 0, 200);
        let mut e = Emitter::new(TRIM_ABOVE);
        e.enter(StitchPoint::new(0, 0), red, (0, 0), TrimAfter::Automatic);
        e.sew_split(&[StitchPoint::new(10, 0)]);
        e.enter(StitchPoint::new(40, 0), red, (0, 0), TrimAfter::Automatic);
        e.enter(StitchPoint::new(140, 0), red, (0, 0), TrimAfter::Automatic);
        e.enter(StitchPoint::new(150, 0), blue, (0, 0), TrimAfter::Automatic);
        assert_eq!(
            kinds(&e.finish()),
            [
                Normal,
                Normal,
                Jump,
                Normal,
                Trim,
                Jump,
                Normal,
                ColourChange,
                Jump,
                Normal,
                End
            ]
        );
    }
}
