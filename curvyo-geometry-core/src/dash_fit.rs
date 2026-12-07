//! The dash spans of a pattern fitted to the sections between an outline's corners
//! (`specs/0180-dash-corners` `adrs.md` decisions 2 and 3).
//!
//! Each section (between two corners, or a corner and an open end) takes the pattern scaled by one
//! factor so that a whole number of periods fits it, with a dash centred on every corner and a
//! whole dash on every open end; a closed outline without a corner is one section that ends in a
//! gap where it starts. The canvas, Stroke to path, the booleans on the stroke outline and the
//! laser job all take their dashes from here.

use curvyo_document_core::{DashPattern, Length, LineCap};
use kurbo::{PathSeg, Point as KPoint, Vec2 as KVec};

use crate::Outline;
use crate::dash_sections::corner_points;
use crate::offset_pieces::segments_between;
use crate::stroke_dash::{DashPiece, Measured, pieces_of};

/// The smallest factor a period may be scaled by (criterion 9).
const MIN_STRETCH: f64 = 0.75;
/// The largest factor a period may be scaled by: four thirds (criterion 9).
const MAX_STRETCH: f64 = 4.0 / 3.0;
/// Two dash ends closer than this along the outline touch, millimetres.
const TOUCH_MM: f64 = 1e-9;

/// One dash as arc lengths from the outline's first node; `start == end` is a dot. On a closed
/// outline a dash across the first node is two spans: the last one ends at the length, the first
/// starts at zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DashSpan {
    /// Where the dash starts.
    pub start: Length,
    /// Where the dash ends.
    pub end: Length,
}

/// The fitted dashes of `outline` for `pattern` (multiples of `width`) with `cap`, or `None` when
/// it draws solid: the solid pattern, no length, more than
/// [`DashPattern::MAX_DASHES_PER_OBJECT`] dashes, or a closed outline the dashes cover whole.
#[must_use]
pub fn fitted_dash_spans(
    outline: Outline<'_>,
    pattern: &DashPattern,
    width: Length,
    cap: LineCap,
) -> Option<Vec<DashSpan>> {
    let segments = outline_segments(outline);
    let measured = Measured::new(&segments);
    let spans = fitted_spans(&measured, outline.closed, pattern, width.as_mm(), cap)?;
    Some(
        spans
            .into_iter()
            .map(|(start, end)| DashSpan {
                start: Length::from_mm(start),
                end: Length::from_mm(end),
            })
            .collect(),
    )
}

/// The fitted dashes of `outline` as pieces of its curve: [`fitted_dash_spans`] cut out of the
/// outline, a dash across a closed outline's first node as one piece.
#[must_use]
pub fn fitted_dash_pieces(
    outline: Outline<'_>,
    pattern: &DashPattern,
    width: Length,
    cap: LineCap,
) -> Option<Vec<DashPiece>> {
    let segments = outline_segments(outline);
    let measured = Measured::new(&segments);
    let spans = fitted_spans(&measured, outline.closed, pattern, width.as_mm(), cap)?;
    Some(fitted_pieces(&measured, outline.closed, &spans))
}

/// The segments of `outline`, as the stroke outline builds them.
pub(crate) fn outline_segments(outline: Outline<'_>) -> Vec<PathSeg> {
    let anchors: Vec<(KPoint, KVec, KVec)> = outline
        .anchors
        .iter()
        .map(|(p, hin, hout)| {
            (
                KPoint::new(p.x, p.y),
                KVec::new(hin.x, hin.y),
                KVec::new(hout.x, hout.y),
            )
        })
        .collect();
    if anchors.len() < 2 {
        return Vec::new();
    }
    segments_between(&anchors, outline.closed)
}

/// The pieces of the fitted `spans` on `measured`; on a closed outline the last and the first
/// span, when they meet at the first node, are one piece.
pub(crate) fn fitted_pieces(
    measured: &Measured<'_>,
    closed: bool,
    spans: &[(f64, f64)],
) -> Vec<DashPiece> {
    let total = measured.total();
    let wraps = closed
        && spans.len() >= 2
        && spans[0].0 <= TOUCH_MM
        && spans[0].1 > spans[0].0
        && spans[spans.len() - 1].1 >= total - TOUCH_MM
        && spans[spans.len() - 1].1 > spans[spans.len() - 1].0;
    if !wraps {
        return pieces_of(measured, spans);
    }
    let (first, last) = (spans[0], spans[spans.len() - 1]);
    let mut chain = measured.between(last.0, total);
    chain.extend(measured.between(0.0, first.1));
    let mut pieces = vec![DashPiece::Dash(chain)];
    pieces.extend(pieces_of(measured, &spans[1..spans.len() - 1]));
    pieces
}

/// The pattern as the fit walks it, in millimetres at one width.
struct Pattern {
    /// The walked lengths (an odd list doubled): on, off, on, off ...
    runs: Vec<f64>,
    /// One period.
    period: f64,
    /// The sum of the off runs of one period.
    gaps: f64,
    /// A zero-length on run draws a dot.
    dots: bool,
}

impl Pattern {
    /// `None` for the solid pattern or a period that is no positive number.
    fn new(pattern: &DashPattern, width: f64, cap: LineCap) -> Option<Self> {
        let stored = pattern.as_slice();
        if stored.is_empty() {
            return None;
        }
        let ratios = if stored.len() % 2 == 1 {
            [stored, stored].concat()
        } else {
            stored.to_vec()
        };
        let runs: Vec<f64> = ratios.iter().map(|ratio| ratio * width).collect();
        let period: f64 = runs.iter().sum();
        if !(period > 0.0 && period.is_finite()) {
            return None;
        }
        let gaps = runs.iter().skip(1).step_by(2).sum();
        Some(Self {
            runs,
            period,
            gaps,
            dots: cap != LineCap::Butt,
        })
    }

    /// The first dash.
    fn dash(&self) -> f64 {
        self.runs[0]
    }

    /// The on runs of one period that draw something.
    fn per_period(&self) -> usize {
        self.runs
            .iter()
            .step_by(2)
            .filter(|&&run| run > 0.0 || self.dots)
            .count()
    }
}

/// One section to fit: where it starts on the walk, its length, and the share of the first dash
/// at its start (`1` an open end, `0.5` a corner) and at its end (also `0`: a closed outline without
/// a corner ends in a gap).
#[derive(Clone, Copy)]
struct Section {
    from: f64,
    length: f64,
    lead: f64,
    tail: f64,
}

/// How a section is laid: the periods, the factor of the on runs and of the off runs.
#[derive(Clone, Copy)]
enum Layout {
    /// One solid dash across the section (criterion 8).
    Solid,
    /// `n` periods, on runs scaled by `on`, off runs by `off` (criteria 2 and 9).
    Fitted { n: usize, on: f64, off: f64 },
    /// The unfitted pattern from the section start, cut at its end (criterion 9).
    Plain,
}

/// The fitted spans of `measured` in arc length from its first node, sorted, or `None` when it
/// draws solid (see [`fitted_dash_spans`]).
pub(crate) fn fitted_spans(
    measured: &Measured<'_>,
    closed: bool,
    pattern: &DashPattern,
    width: f64,
    cap: LineCap,
) -> Option<Vec<(f64, f64)>> {
    let pattern = Pattern::new(pattern, width, cap)?;
    let total = measured.total();
    if !(total > 0.0 && total.is_finite()) {
        return None;
    }
    let corners = corner_points(measured.segments(), measured.lengths(), closed);
    let (origin, sections) = sections(&corners, total, closed);
    let estimate: f64 = sections
        .iter()
        .map(|s| s.length / (MIN_STRETCH * pattern.period) + 1.0)
        .sum::<f64>()
        * count_f64(pattern.per_period());
    if estimate.is_nan() || estimate > count_f64(DashPattern::MAX_DASHES_PER_OBJECT) {
        return None;
    }
    let mut walked = Vec::new();
    for section in &sections {
        lay(section, &pattern, &mut walked);
    }
    let walked = touching_joined(walked);
    if closed && walked.len() == 1 && walked[0].1 - walked[0].0 >= total - TOUCH_MM {
        return None;
    }
    Some(on_outline(walked, origin, total, closed))
}

/// A count as a float for the dash estimate.
#[allow(clippy::cast_precision_loss)] // a few thousand at most
const fn count_f64(count: usize) -> f64 {
    count as f64
}

/// The walk's origin on the outline and its sections. A closed outline with corners is walked from
/// its first corner, so its first node is no seam; one without a corner is one section.
fn sections(corners: &[f64], total: f64, closed: bool) -> (f64, Vec<Section>) {
    let section = |from: f64, to: f64, lead: f64, tail: f64| Section {
        from,
        length: to - from,
        lead,
        tail,
    };
    if closed {
        let Some(&origin) = corners.first() else {
            return (0.0, vec![section(0.0, total, 1.0, 0.0)]);
        };
        let mut points: Vec<f64> = corners.iter().map(|c| c - origin).collect();
        points.push(total);
        let sections = points
            .windows(2)
            .map(|pair| section(pair[0], pair[1], 0.5, 0.5))
            .collect();
        return (origin, sections);
    }
    let mut points = vec![0.0];
    points.extend_from_slice(corners);
    points.push(total);
    let last = points.len() - 2;
    let sections = points
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let lead = if i == 0 { 1.0 } else { 0.5 };
            let tail = if i == last { 1.0 } else { 0.5 };
            section(pair[0], pair[1], lead, tail)
        })
        .collect();
    (0.0, sections)
}

/// How `section` is laid with `pattern` (criteria 2, 8 and 9).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // n of a bounded section
fn layout(section: &Section, pattern: &Pattern) -> Layout {
    let (length, period) = (section.length, pattern.period);
    if length < period {
        return Layout::Solid;
    }
    let ends = pattern.dash() * (section.lead + section.tail - 1.0);
    let factor = |n: usize| length / (count_f64(n) * period + ends);
    let inside = |n: usize| (MIN_STRETCH..=MAX_STRETCH).contains(&factor(n));
    let n0 = ((length - ends) / period).round().max(1.0) as usize;
    let n = if inside(n0) {
        Some(n0)
    } else {
        [n0 - 1, n0 + 1]
            .into_iter()
            .filter(|&n| n >= 1 && inside(n))
            .min_by(|&a, &b| (factor(a) - 1.0).abs().total_cmp(&(factor(b) - 1.0).abs()))
    };
    if let Some(n) = n {
        return Layout::Fitted {
            n,
            on: factor(n),
            off: factor(n),
        };
    }
    let longest = ((length / MAX_STRETCH - ends) / period).floor();
    if longest >= 1.0 && pattern.gaps > 0.0 {
        let n = longest as usize;
        let gaps = count_f64(n) * pattern.gaps;
        let ons = count_f64(n) * period + ends - gaps;
        let off = (length - MAX_STRETCH * ons) / gaps;
        return Layout::Fitted {
            n,
            on: MAX_STRETCH,
            off,
        };
    }
    Layout::Plain
}

/// Appends the spans of `section` on the walk to `out`.
fn lay(section: &Section, pattern: &Pattern, out: &mut Vec<(f64, f64)>) {
    let end = section.from + section.length;
    let (n, on, off) = match layout(section, pattern) {
        Layout::Solid => {
            out.push((section.from, end));
            return;
        }
        Layout::Plain => {
            lay_plain(section.from, end, pattern, out);
            return;
        }
        Layout::Fitted { n, on, off } => (n, on, off),
    };
    let mut at = section.from;
    let dash = |at: &mut f64, length: f64, out: &mut Vec<(f64, f64)>| {
        if length > 0.0 || pattern.dots {
            out.push((*at, (*at + length).min(end)));
        }
        *at += length;
    };
    dash(&mut at, pattern.dash() * on * section.lead, out);
    for rep in 0..n {
        for (index, &run) in pattern.runs.iter().enumerate().skip(1) {
            if index % 2 == 1 {
                at += run * off;
            } else {
                dash(&mut at, run * on, out);
            }
        }
        let share = if rep + 1 == n { section.tail } else { 1.0 };
        if share > 0.0 {
            dash(&mut at, pattern.dash() * on * share, out);
        }
    }
    if let Some(last) = out.last_mut().filter(|last| (last.1 - end).abs() <= 1e-6) {
        last.1 = end;
    }
}

/// The unfitted pattern from `from`, cut at `end`. The dash count of the section bounds the walk.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn lay_plain(from: f64, end: f64, pattern: &Pattern, out: &mut Vec<(f64, f64)>) {
    let steps = pattern.runs.len() * (((end - from) / pattern.period).ceil() as usize + 1);
    let mut at = from;
    for step in 0..steps {
        if at >= end {
            break;
        }
        let run = pattern.runs[step % pattern.runs.len()];
        if step % 2 == 0 && (run > 0.0 || pattern.dots) {
            out.push((at, (at + run).min(end)));
        }
        at += run;
    }
}

/// The spans with every two that touch (the halves of a corner dash) joined into one.
fn touching_joined(spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(spans.len());
    for span in spans {
        match out.last_mut() {
            Some(last) if span.0 - last.1 <= TOUCH_MM => last.1 = last.1.max(span.1),
            _ => out.push(span),
        }
    }
    out
}

/// The walked spans moved to the outline's own arc length (the walk starts at `origin`), a dash
/// across the first node split in two, sorted. On a closed outline the walk's last and first span
/// meet at the first corner and are joined first.
fn on_outline(
    mut walked: Vec<(f64, f64)>,
    origin: f64,
    total: f64,
    closed: bool,
) -> Vec<(f64, f64)> {
    if closed && walked.len() >= 2 {
        let (first, last) = (walked[0], walked[walked.len() - 1]);
        if first.0 <= TOUCH_MM && last.1 >= total - TOUCH_MM {
            walked.pop();
            walked[0] = (last.0, total + first.1);
        }
    }
    let mut out = Vec::with_capacity(walked.len() + 1);
    for (start, end) in walked {
        let (start, end) = (start + origin, end + origin);
        let (start, end) = if start >= total - TOUCH_MM {
            (start - total, end - total)
        } else {
            (start, end)
        };
        if end > total + TOUCH_MM {
            out.push((start, total));
            out.push((0.0, end - total));
        } else {
            out.push((start, end.min(total)));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
