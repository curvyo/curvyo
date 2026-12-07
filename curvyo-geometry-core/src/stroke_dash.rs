//! The dashes of one outline on its exact arc length (`specs/0085-stroke-to-path` `adrs.md`
//! decision 4): the semantics of the canvas's dash walk in `curvyo-render-core` (`dash_walk.rs`):
//! the pattern in multiples of the width, an odd list walked twice, the walk starting afresh at
//! the first node, a zero-length "on" entry a dot unless the cap is Butt.

use curvyo_document_core::DashPattern;
use kurbo::{ParamCurve, ParamCurveArclen, PathSeg, Point, Vec2};

use crate::offset_pieces::{end_tangent, start_tangent};
use crate::stroke_loops::Cap;

/// The accuracy of every arc length, millimetres.
const ARCLEN_ACCURACY_MM: f64 = 1e-6;

/// One "on" part of a dashed outline.
#[derive(Debug, Clone, PartialEq)]
pub enum DashPiece {
    /// A dash: the outline's segments between two arc lengths.
    Dash(Vec<PathSeg>),
    /// A zero-length dash: a dot at a point, heading in the outline's direction there.
    Dot {
        /// Where.
        at: Point,
        /// The unit direction of travel.
        ahead: Vec2,
    },
}

/// The outline `segments` measured: each segment's length and where it starts.
pub(crate) struct Measured<'a> {
    segments: &'a [PathSeg],
    lengths: Vec<f64>,
    starts: Vec<f64>,
    total: f64,
}

impl<'a> Measured<'a> {
    pub(crate) fn new(segments: &'a [PathSeg]) -> Self {
        let lengths: Vec<f64> = segments
            .iter()
            .map(|segment| segment.arclen(ARCLEN_ACCURACY_MM))
            .collect();
        let mut starts = Vec::with_capacity(lengths.len());
        let mut total = 0.0;
        for &length in &lengths {
            starts.push(total);
            total += length;
        }
        Self {
            segments,
            lengths,
            starts,
            total,
        }
    }

    /// The whole length.
    pub(crate) const fn total(&self) -> f64 {
        self.total
    }

    /// The segments.
    pub(crate) const fn segments(&self) -> &'a [PathSeg] {
        self.segments
    }

    /// Each segment's length.
    pub(crate) fn lengths(&self) -> &[f64] {
        &self.lengths
    }

    /// The segment and parameter at arc length `s` (clamped to the outline).
    fn place(&self, s: f64) -> (usize, f64) {
        let mut start = 0.0;
        for (index, &length) in self.lengths.iter().enumerate() {
            if s <= start + length || index + 1 == self.lengths.len() {
                let local = (s - start).clamp(0.0, length);
                let t = if length > 0.0 {
                    self.segments[index].inv_arclen(local, ARCLEN_ACCURACY_MM)
                } else {
                    0.0
                };
                return (index, t);
            }
            start += length;
        }
        (0, 0.0)
    }

    /// The point and unit direction at arc length `s`.
    pub(crate) fn sample(&self, s: f64) -> (Point, Vec2) {
        let (index, t) = self.place(s);
        let segment = &self.segments[index];
        let ahead = if t >= 1.0 {
            end_tangent(segment)
        } else if t <= 0.0 {
            start_tangent(segment)
        } else {
            let (before, after) = (segment.subsegment(0.0..t), segment.subsegment(t..1.0));
            let u = end_tangent(&before);
            if u == Vec2::ZERO {
                start_tangent(&after)
            } else {
                u
            }
        };
        (segment.eval(t), ahead)
    }

    /// The segments between the arc lengths `a` and `b`, cut at both. The search starts at the
    /// last segment that starts at or before `a`, so a walk of many dashes stays linear.
    pub(crate) fn between(&self, a: f64, b: f64) -> Vec<PathSeg> {
        let mut out = Vec::new();
        let first = self
            .starts
            .partition_point(|&start| start <= a)
            .saturating_sub(1);
        for (index, &length) in self.lengths.iter().enumerate().skip(first) {
            let start = self.starts[index];
            if start >= b {
                break;
            }
            let end = start + length;
            if length > 0.0 && end > a && start < b {
                let segment = &self.segments[index];
                let t0 = if a > start {
                    segment.inv_arclen(a - start, ARCLEN_ACCURACY_MM)
                } else {
                    0.0
                };
                let t1 = if b < end {
                    segment.inv_arclen(b - start, ARCLEN_ACCURACY_MM)
                } else {
                    1.0
                };
                if t1 - t0 > 1e-12 {
                    out.push(if t0 <= 0.0 && t1 >= 1.0 {
                        *segment
                    } else {
                        segment.subsegment(t0..t1)
                    });
                }
            }
        }
        out
    }
}

/// The walk of a dash pattern at one width: the even ratio list (an odd list walked twice), the
/// period in millimetres and the "on" entries per period that draw something.
struct Walk {
    ratios: Vec<f64>,
    period: f64,
    per_period: usize,
    dots: bool,
}

impl Walk {
    /// `None` for the solid pattern or a period that is not a positive number.
    fn new(pattern: &DashPattern, width: f64, cap: Cap) -> Option<Self> {
        let stored = pattern.as_slice();
        if stored.is_empty() {
            return None;
        }
        let ratios: Vec<f64> = if stored.len() % 2 == 1 {
            [stored, stored].concat()
        } else {
            stored.to_vec()
        };
        let period = ratios.iter().sum::<f64>() * width;
        if !(period > 0.0 && period.is_finite()) {
            return None;
        }
        let dots = cap != Cap::Butt;
        let per_period = ratios
            .chunks(2)
            .filter(|pair| pair[0] > 0.0 || dots)
            .count();
        Some(Self {
            ratios,
            period,
            per_period,
            dots,
        })
    }

    /// The dashes on an outline of `length`, counted as the canvas counts them
    /// (`curvyo-render-core` `dash.rs`): whole periods rounded up.
    #[allow(clippy::cast_precision_loss)] // a handful of entries
    fn estimate(&self, length: f64) -> f64 {
        if length > 0.0 {
            (length / self.period).ceil() * self.per_period as f64
        } else {
            0.0
        }
    }
}

/// Whether an object whose outlines are `measured` is dashed with `pattern` at `width`: not the
/// solid pattern, and at most [`DashPattern::MAX_DASHES_PER_OBJECT`] dashes over all outlines
/// together. Past that the canvas draws the object solid, and so does Stroke to path
/// (criterion 45: the outline is the area the canvas paints).
pub(crate) fn object_is_dashed(
    measured: &[Measured<'_>],
    pattern: &DashPattern,
    width: f64,
    cap: Cap,
) -> bool {
    let Some(walk) = Walk::new(pattern, width, cap) else {
        return false;
    };
    let total: f64 = measured.iter().map(|m| walk.estimate(m.total())).sum();
    #[allow(clippy::cast_precision_loss)] // 2,000
    let cap_count = DashPattern::MAX_DASHES_PER_OBJECT as f64;
    !total.is_nan() && total <= cap_count
}

/// The dashes of the outline `segments` (at least one, positive length) for `pattern` at `width`
/// millimetres, or `None` when it draws solid: a solid pattern, or no length. The caller checks
/// the object's dash count first ([`object_is_dashed`]).
pub(crate) fn dash_pieces(
    measured: &Measured<'_>,
    pattern: &DashPattern,
    width: f64,
    cap: Cap,
) -> Option<Vec<DashPiece>> {
    let spans = dash_spans(pattern, width, cap, measured.total())?;
    Some(pieces_of(measured, &spans))
}

/// The pieces of the `spans` (start and end arc lengths, equal for a dot) on `measured`.
pub(crate) fn pieces_of(measured: &Measured<'_>, spans: &[(f64, f64)]) -> Vec<DashPiece> {
    let mut pieces = Vec::new();
    for &(start, end) in spans {
        if end > start {
            let dash = measured.between(start, end);
            if !dash.is_empty() {
                pieces.push(DashPiece::Dash(dash));
            }
        } else {
            let (at, ahead) = measured.sample(start);
            if ahead != Vec2::ZERO {
                pieces.push(DashPiece::Dot { at, ahead });
            }
        }
    }
    pieces
}

/// The "on" spans of `pattern` at `width` millimetres along an outline of `length`, as start and
/// end arc lengths (equal for a dot), or `None` when it draws solid. Dots are left out for a Butt
/// cap; the last dash is cut at the end.
pub(crate) fn dash_spans(
    pattern: &DashPattern,
    width: f64,
    cap: Cap,
    length: f64,
) -> Option<Vec<(f64, f64)>> {
    let walk = Walk::new(pattern, width, cap)?;
    let estimate = walk.estimate(length);
    if !(length > 0.0 && estimate.is_finite()) {
        return None;
    }
    let Walk { ratios, dots, .. } = walk;
    let mut spans = Vec::new();
    let mut distance = 0.0_f64;
    // invariant: the estimate bounds the walk; the step cap also stops it if rounding ever failed
    // to advance the distance.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_steps = ratios.len() * (estimate as usize + 2);
    for step in 0..max_steps {
        if distance >= length {
            break;
        }
        let run = ratios[step % ratios.len()] * width;
        if step % 2 == 0 && (run > 0.0 || dots) {
            spans.push((distance, (distance + run).min(length)));
        }
        distance += run;
    }
    Some(spans)
}

#[cfg(test)]
mod tests {
    use kurbo::Line;

    use super::*;

    fn line(length: f64) -> Vec<PathSeg> {
        vec![PathSeg::Line(Line::new(
            Point::ORIGIN,
            Point::new(length, 0.0),
        ))]
    }

    fn dashes(pattern: &[f64], cap: Cap, length: f64) -> Vec<DashPiece> {
        let segments = line(length);
        let measured = Measured::new(&segments);
        dash_pieces(
            &measured,
            &DashPattern::new(pattern.to_vec()).unwrap(),
            1.0,
            cap,
        )
        .unwrap()
    }

    #[test]
    fn an_odd_list_is_walked_twice() {
        // `1 2 4` walks as `1 2 4 1 2 4`: three dashes per 14 mm.
        assert_eq!(dashes(&[1.0, 2.0, 4.0], Cap::Butt, 28.0).len(), 6);
    }

    #[test]
    fn a_zero_entry_is_a_dot_unless_the_cap_is_butt() {
        assert_eq!(dashes(&[0.0, 3.0], Cap::Round, 30.0).len(), 10);
        assert_eq!(dashes(&[0.0, 3.0], Cap::Butt, 30.0), Vec::new());
    }

    #[test]
    fn the_last_dash_is_cut_at_the_end() {
        let pieces = dashes(&[6.0, 4.0], Cap::Butt, 13.0);
        assert_eq!(pieces.len(), 2);
        let DashPiece::Dash(last) = &pieces[1] else {
            panic!("a dash");
        };
        assert!((last[0].eval(1.0).x - 13.0).abs() < 1e-9);
    }
}
