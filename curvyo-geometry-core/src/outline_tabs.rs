//! Where the tabs of one outline lie (`specs/0139` criteria 2, 5, 6, adrs L8, L12; `0159`
//! `adrs.md` S3): tab spans by arc length, the automatic spans for a count, the spans of own tabs
//! and the edit rules of a tab handle, the shortest piece between two tabs passed in (1 mm on the
//! laser, the tool diameter on the mill).

use curvyo_document_core::own_tabs::PathFraction;

use crate::MeasuredPolyline;

/// One tab as a stretch of an outline: its centre and its width, in µm of arc length from the
/// outline's first point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabSpan {
    /// The centre.
    pub centre: f64,
    /// The width.
    pub width: f64,
}

impl TabSpan {
    /// Where it starts.
    #[must_use]
    pub fn start(self) -> f64 {
        self.centre - self.width / 2.0
    }

    /// Where it ends.
    #[must_use]
    pub fn end(self) -> f64 {
        self.centre + self.width / 2.0
    }
}

/// The arc of `fraction` on `outline`.
#[must_use]
pub fn arc_of(outline: &MeasuredPolyline, fraction: PathFraction) -> f64 {
    fraction.get() * outline.length()
}

/// The fraction of `arc` on `outline`.
#[must_use]
pub fn fraction_of(outline: &MeasuredPolyline, arc: f64) -> PathFraction {
    let length = outline.length();
    if length <= 0.0 {
        return PathFraction::of(0.0);
    }
    PathFraction::of(outline.wrap(arc) / length)
}

/// `k` tabs of `width` µm on a path of `length` µm, centred at (i + 0.5) / k of the length.
#[must_use]
pub fn spread_spans(length: f64, k: usize, width: f64) -> Vec<TabSpan> {
    (0..k)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)] // at most a few dozen tabs
            let centre = (i as f64 + 0.5) / k as f64 * length;
            TabSpan { centre, width }
        })
        .collect()
}

/// The spans of own tabs `(centre, width in µm)` on `outline`.
#[must_use]
pub fn own_spans(
    outline: &MeasuredPolyline,
    tabs: impl IntoIterator<Item = (PathFraction, f64)>,
) -> Vec<TabSpan> {
    tabs.into_iter()
        .map(|(at, width)| TabSpan {
            centre: arc_of(outline, at),
            width,
        })
        .collect()
}

/// The pieces `spans` (in centre order) leave on `outline`, as arc stretches; a closed outline's
/// first piece starts at the end of its first tab and the last wraps to the start of it.
fn gaps(outline: &MeasuredPolyline, spans: &[TabSpan]) -> Vec<f64> {
    let length = outline.length();
    let mut out = Vec::with_capacity(spans.len() + 1);
    if outline.closed() {
        for (i, span) in spans.iter().enumerate() {
            let next = spans[(i + 1) % spans.len()];
            let next_start = if i + 1 == spans.len() {
                next.start() + length
            } else {
                next.start()
            };
            out.push(next_start - span.end());
        }
    } else {
        let mut from = 0.0;
        for span in spans {
            out.push(span.start() - from);
            from = span.end();
        }
        out.push(length - from);
    }
    out
}

/// Whether two of `spans` (in centre order) overlap on `outline` (damage, `0139` criterion 11).
#[must_use]
pub fn overlap(outline: &MeasuredPolyline, spans: &[TabSpan]) -> bool {
    if spans.is_empty() {
        return false;
    }
    let found = gaps(outline, spans);
    if outline.closed() {
        spans.len() > 1 && found.iter().any(|&gap| gap < 0.0)
            || spans.iter().map(|s| s.width).sum::<f64>() > outline.length()
    } else {
        found[1..found.len() - 1].iter().any(|&gap| gap < 0.0)
    }
}

/// Whether `spans` (in centre order) leave every piece at least `min_piece` µm.
#[must_use]
pub fn has_room(outline: &MeasuredPolyline, spans: &[TabSpan], min_piece: f64) -> bool {
    gaps(outline, spans)
        .iter()
        .all(|&gap| gap >= min_piece - 1e-6)
}

/// Where a dragged handle lands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// The new centre in µm of arc.
    pub centre: f64,
    /// Whether it snapped to a node.
    pub snapped: bool,
    /// Whether the shortest piece stopped it.
    pub limited: bool,
}

/// Slides tab `index` of `spans` (in centre order) towards arc `target`, snapping to a node
/// within `snap` µm of arc (0 for none) and stopping where a neighbour's piece would fall under
/// `min_piece` µm.
#[must_use]
pub fn slide(
    outline: &MeasuredPolyline,
    spans: &[TabSpan],
    index: usize,
    target: f64,
    snap: f64,
    min_piece: f64,
) -> Slide {
    let length = outline.length();
    let span = spans[index];
    let mut target = outline.wrap(target);
    let mut snapped = false;
    if snap > 0.0 {
        let near = outline
            .vertex_arcs()
            .iter()
            .copied()
            .chain(outline.closed().then_some(length))
            .map(|node| (distance(outline, node, target), node))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, node)) = near
            && d <= snap
        {
            target = outline.wrap(node);
            snapped = true;
        }
    }
    let half = span.width / 2.0;
    let (low, high, delta) = if outline.closed() {
        let mut delta = target - span.centre;
        if delta > length / 2.0 {
            delta -= length;
        } else if delta < -length / 2.0 {
            delta += length;
        }
        if spans.len() == 1 {
            (f64::NEG_INFINITY, f64::INFINITY, delta)
        } else {
            let found = gaps(outline, spans);
            let back = found[(index + spans.len() - 1) % spans.len()];
            let forward = found[index];
            (-(back - min_piece), forward - min_piece, delta)
        }
    } else {
        let prev = if index == 0 {
            0.0
        } else {
            spans[index - 1].end()
        };
        let next = spans.get(index + 1).map_or(length, |s| s.start());
        let low = prev + min_piece + half - span.centre;
        let high = next - min_piece - half - span.centre;
        (low, high, target - span.centre)
    };
    let clamped = delta.clamp(low.min(0.0), high.max(0.0));
    Slide {
        centre: outline.wrap(span.centre + clamped),
        snapped: snapped && (clamped - delta).abs() < 1e-9,
        limited: (clamped - delta).abs() >= 1e-9,
    }
}

fn distance(outline: &MeasuredPolyline, a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    if outline.closed() {
        d.min(outline.length() - d)
    } else {
        d
    }
}

/// `spans` with a new tab of `width` centred at `arc`, in centre order, and its index; `None`
/// when a piece would fall under `min_piece` µm there.
#[must_use]
pub fn add(
    outline: &MeasuredPolyline,
    spans: &[TabSpan],
    arc: f64,
    width: f64,
    min_piece: f64,
) -> Option<(Vec<TabSpan>, usize)> {
    let centre = outline.wrap(arc);
    let index = spans.partition_point(|s| s.centre < centre);
    let mut next = spans.to_vec();
    next.insert(index, TabSpan { centre, width });
    has_room(outline, &next, min_piece).then_some((next, index))
}

/// `spans` with tab `index` at `width`; `None` when a piece would fall under `min_piece` µm.
#[must_use]
pub fn with_width(
    outline: &MeasuredPolyline,
    spans: &[TabSpan],
    index: usize,
    width: f64,
    min_piece: f64,
) -> Option<Vec<TabSpan>> {
    let mut next = spans.to_vec();
    next[index].width = width;
    has_room(outline, &next, min_piece).then_some(next)
}
