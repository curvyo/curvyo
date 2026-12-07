//! Re-expressing a width profile on the arc length of a path whose stretches were kept, added or
//! dropped (`specs/0158-pen-display` slice 3 criteria 16, 18, 20, 28; ADR 0095 amendment S6).
//!
//! Old points inside a kept stretch keep their values with their positions mapped linearly, so
//! the profile's smoothstep there does not change. Each end of a kept stretch gets a point with
//! the old width there; where that end cuts an old interval, the stretch up to the next old point
//! is re-sampled until the chain stays within [`KEPT_MM`] of the old width. A new stretch takes
//! the stroke's own points except those within [`BLEND_MM`] of a junction, so the profile's own
//! interpolation blends across it; a new stretch without widths adds no points.

use curvyo_document_core::Length;

use crate::WidthProfile;

/// How near the re-sampled chain stays to the old width, in millimetres.
pub const KEPT_MM: f64 = 0.005;
/// The blend at a junction of a new stretch, in millimetres of arc.
pub const BLEND_MM: f64 = 2.0;
/// The first re-sampling step of a cut interval, in millimetres; it halves until the chain fits.
const RESAMPLE_MM: f64 = 1.0;
/// The finest re-sampling step, in millimetres.
const FINEST_MM: f64 = 0.05;
/// The chain is checked this often, in millimetres.
const CHECK_MM: f64 = 0.1;
/// Positions this close (normalised) are one point.
const SAME_POSITION: f64 = 1e-9;

/// The old path's widths: its profile (`None` uniform, multiplier 1), its arc length, its stroke
/// width and whether it is closed.
#[derive(Debug, Clone, Copy)]
pub struct OldWidths<'a> {
    /// The profile on the old normalised arc length.
    pub profile: Option<&'a WidthProfile>,
    /// The old arc length.
    pub length: Length,
    /// The stroke width the multipliers scale.
    pub stroke_width: Length,
}

/// One stretch of the result, in traversal order.
#[derive(Debug, Clone, Copy)]
pub enum SpliceSpan<'a> {
    /// The old path from arc length `from` to `to`; below `from` on a closed old path, it runs
    /// round the seam.
    Kept {
        /// Where the stretch starts on the old path.
        from: Length,
        /// Where it ends.
        to: Length,
    },
    /// A new stretch of `length` with the stroke's widths as `(arc from its start, multiplier)`,
    /// `None` for a stroke without pressure.
    New {
        /// Its arc length.
        length: Length,
        /// The stroke's own profile points.
        widths: Option<&'a [(Length, f64)]>,
    },
}

/// The result's width points as `(normalised position, multiplier)`, sorted; on a `closed` result
/// positions modulo 1 with a point at 0. Empty for a result without length.
#[must_use]
pub fn profile_splice(
    old: &OldWidths<'_>,
    spans: &[SpliceSpan<'_>],
    closed: bool,
) -> Vec<(f64, f64)> {
    let old_length = old.length.as_mm();
    let old_at = |s: f64| {
        old.profile.map_or(1.0, |profile| {
            let at = if old_length > 0.0 {
                s / old_length
            } else {
                0.0
            };
            let at = if profile.is_closed() {
                at.rem_euclid(1.0)
            } else {
                at.clamp(0.0, 1.0)
            };
            profile.sample(at).unwrap_or(1.0)
        })
    };
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut offset = 0.0;
    for (k, span) in spans.iter().enumerate() {
        match *span {
            SpliceSpan::Kept { from, to } => {
                let (from, mut to) = (from.as_mm(), to.as_mm());
                if to < from {
                    to += old_length;
                }
                let kept = kept_points(old, &old_at, from, to);
                out.extend(kept.into_iter().map(|(s, m)| (offset + s - from, m)));
                offset += to - from;
            }
            SpliceSpan::New { length, widths } => {
                let length = length.as_mm();
                let (before, after) = (k > 0, k + 1 < spans.len() || closed);
                out.extend(
                    new_points(widths.unwrap_or(&[]), length, (before, after))
                        .into_iter()
                        .map(|(at, m)| (offset + at, m)),
                );
                offset += length;
            }
        }
    }
    normalised(out, offset, closed)
}

/// The points of a kept stretch `from..to` (mm on the old path): its ends at the old width, the
/// old points between and the cut intervals re-sampled.
fn kept_points(
    old: &OldWidths<'_>,
    old_at: &impl Fn(f64) -> f64,
    from: f64,
    to: f64,
) -> Vec<(f64, f64)> {
    let mut kept = vec![(from, old_at(from))];
    kept.extend(old_points(old, from, to));
    kept.push((to, old_at(to)));
    resampled(&kept, old_at, old.stroke_width.as_mm())
}

/// The stroke's own points of a new stretch of `length` mm, without those within [`BLEND_MM`] of
/// a junction (`joined` tells whether a kept stretch lies before and after it).
fn new_points(widths: &[(Length, f64)], length: f64, joined: (bool, bool)) -> Vec<(f64, f64)> {
    widths
        .iter()
        .map(|&(at, m)| (at.as_mm(), m))
        .filter(|&(at, _)| {
            let clear_start = !joined.0 || at > BLEND_MM;
            let clear_end = !joined.1 || at < length - BLEND_MM;
            clear_start && clear_end && (0.0..=length).contains(&at)
        })
        .collect()
}

/// `out` (mm of arc) on the normalised arc length of a result of `total` mm, sorted and free of
/// doubled positions; empty for a result without length.
fn normalised(out: Vec<(f64, f64)>, total: f64, closed: bool) -> Vec<(f64, f64)> {
    if total <= 0.0 {
        return Vec::new();
    }
    let mut points: Vec<(f64, f64)> = out
        .into_iter()
        .map(|(s, m)| {
            let at = s / total;
            (
                if closed {
                    at.rem_euclid(1.0)
                } else {
                    at.clamp(0.0, 1.0)
                },
                m,
            )
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points.dedup_by(|b, a| (b.0 - a.0).abs() <= SAME_POSITION);
    if closed && points.last().is_some_and(|p| 1.0 - p.0 <= SAME_POSITION) {
        points.pop();
    }
    points
}

/// The old profile's points strictly inside `from..to` (mm, `to` past the length round a closed
/// path's seam), at their arc length.
fn old_points(old: &OldWidths<'_>, from: f64, to: f64) -> Vec<(f64, f64)> {
    let Some(profile) = old.profile else {
        return Vec::new();
    };
    let length = old.length.as_mm();
    let laps: &[f64] = if profile.is_closed() {
        &[0.0, 1.0]
    } else {
        &[0.0]
    };
    let mut inner: Vec<(f64, f64)> = laps
        .iter()
        .flat_map(|lap| {
            profile.positions().map(move |at| {
                let s = (at + lap) * length;
                (s, profile.sample(at).unwrap_or(1.0))
            })
        })
        .filter(|&(s, _)| s > from + 1e-9 && s < to - 1e-9)
        .collect();
    inner.sort_by(|a, b| a.0.total_cmp(&b.0));
    inner
}

/// `chain` with the first and last intervals (those a span end cut) re-sampled from `old_at`
/// until the smoothstep chain stays within [`KEPT_MM`] of the old width (`width` mm per 1).
fn resampled(chain: &[(f64, f64)], old_at: &impl Fn(f64) -> f64, width: f64) -> Vec<(f64, f64)> {
    let last = chain.len() - 1;
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(chain.len() + 8);
    for (k, pair) in chain.windows(2).enumerate() {
        out.push(pair[0]);
        if k == 0 || k + 1 == last {
            out.extend(fill(pair[0], pair[1], old_at, width));
        }
    }
    out.push(chain[last]);
    out
}

/// Points between `a` and `b` at the coarsest step (1 mm, halving) whose chain fits the old width.
fn fill(a: (f64, f64), b: (f64, f64), old_at: &impl Fn(f64) -> f64, width: f64) -> Vec<(f64, f64)> {
    let span = b.0 - a.0;
    let mut step = RESAMPLE_MM;
    loop {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let parts = (span / step).ceil().max(1.0) as usize;
        let inner: Vec<(f64, f64)> = (1..parts)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let s = a.0 + span * i as f64 / parts as f64;
                (s, old_at(s))
            })
            .collect();
        let mut chain = vec![a];
        chain.extend(inner.iter().copied());
        chain.push(b);
        if step <= FINEST_MM || fits(&chain, old_at, width) {
            return inner;
        }
        step /= 2.0;
    }
}

/// Whether the smoothstep chain stays within [`KEPT_MM`] of the old width, checked every
/// [`CHECK_MM`].
fn fits(chain: &[(f64, f64)], old_at: &impl Fn(f64) -> f64, width: f64) -> bool {
    chain.windows(2).all(|pair| {
        let ((s0, m0), (s1, m1)) = (pair[0], pair[1]);
        let span = s1 - s0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let checks = (span / CHECK_MM).ceil().max(1.0) as usize;
        (0..=checks).all(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / checks as f64;
            let value = m0 + (m1 - m0) * t * t * (3.0 - 2.0 * t);
            ((value - old_at(s0 + span * t)) * width).abs() <= KEPT_MM
        })
    })
}

#[cfg(test)]
#[path = "profile_splice_tests.rs"]
mod tests;
