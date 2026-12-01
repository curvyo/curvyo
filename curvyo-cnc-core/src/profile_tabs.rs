//! The tabs of a Profile item (`specs/0161-cnc-output` criteria 49 to 51, `adrs.md` CN19): placed
//! on the item's outlines by the shared spans of `curvyo_geometry_core::outline_tabs` with the
//! mill's count rule, each mapped to the nearest arc of the tool-centre path as a lift of Width
//! plus the tool's diameter.

use curvyo_document_core::Point;
use curvyo_document_core::own_tabs::{LeafTabs, OwnTab};
use curvyo_geometry_core::outline_tabs::{TabSpan, own_spans, spread_spans};
use curvyo_geometry_core::{MeasuredPolyline, Outline, PointUm, outline_nesting};

use crate::profile_toolpath::{FLATTEN_TOLERANCE_MM, ItemOutline, ToolLoop, polyline};
use crate::units::{TabCount, TabWidth};

/// A tab's lift on a tool-centre path: where its middle lies and how long it is, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabLift {
    /// The middle, on the path.
    pub centre: Point,
    /// The length along the path: the tab's width plus the tool's diameter.
    pub length: f64,
}

/// The tab numbers of a Profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileTabs {
    /// The automatic tabs per path.
    pub count: TabCount,
    /// The width along the outline.
    pub width: TabWidth,
    /// No automatic tabs on inner shapes.
    pub skip_inner: bool,
}

/// An item's own tabs on a mill: by outline index, each with its own [`TabWidth`] or none.
pub type OwnMillTabs = LeafTabs<TabWidth>;

fn um(mm: f64) -> f64 {
    mm * 1_000.0
}

/// How many automatic tabs a path of `length` µm gets with `count`, `width` and a tool of
/// `diameter` mm (criterion 49): min(n, floor(L / (4 (W + D)))).
#[must_use]
pub fn tab_count_for(length: f64, count: TabCount, width: TabWidth, diameter: f64) -> usize {
    let per = 4.0 * um(width.get() + diameter);
    if count.get() == 0 || length <= 0.0 || per <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a finite quotient of two positive lengths
    let limit = (length / per).floor() as usize;
    usize::from(count.get()).min(limit)
}

/// The outline `o` flattened as the tabs measure it, in µm.
#[must_use]
pub fn measured_outline(o: &ItemOutline) -> MeasuredPolyline {
    let points = polyline(&o.anchors, o.closed, FLATTEN_TOLERANCE_MM)
        .into_iter()
        .map(PointUm::of_mm)
        .collect();
    MeasuredPolyline::new(points, o.closed)
}

/// The tab spans of each of `outlines` (by index): its own tabs when `own` has them, else the
/// automatic ones (none on an inner shape with Skip inner shapes).
#[must_use]
pub fn outline_spans(
    outlines: &[ItemOutline],
    tabs: &ProfileTabs,
    own: &OwnMillTabs,
    diameter: f64,
) -> Vec<(MeasuredPolyline, Vec<TabSpan>)> {
    let views: Vec<Outline<'_>> = outlines
        .iter()
        .map(|o| Outline::new(&o.anchors, o.closed))
        .collect();
    let nesting = outline_nesting(&views);
    outlines
        .iter()
        .zip(nesting)
        .enumerate()
        .map(|(index, (o, n))| {
            let measured = measured_outline(o);
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            let spans = if let Some(own) = own.own(index) {
                own_spans(&measured, own.iter().map(|t| own_span(t, tabs.width)))
            } else if tabs.skip_inner && n.depth > 0 {
                Vec::new()
            } else {
                let k = tab_count_for(measured.length(), tabs.count, tabs.width, diameter);
                spread_spans(measured.length(), k, um(tabs.width.get()))
            };
            (measured, spans)
        })
        .collect()
}

fn own_span(
    tab: &OwnTab<TabWidth>,
    width: TabWidth,
) -> (curvyo_document_core::own_tabs::PathFraction, f64) {
    (tab.at, um(tab.width.unwrap_or(width).get()))
}

/// Puts the tabs of `outlines` on their nearest tool-centre path of `loops` as lifts of Width
/// plus `diameter` (criterion 50); returns how many tabs each outline got (for "Placed").
pub fn place_tabs(
    outlines: &[ItemOutline],
    loops: &mut [ToolLoop],
    tabs: &ProfileTabs,
    own: &OwnMillTabs,
    diameter: f64,
) -> Vec<usize> {
    let paths: Vec<MeasuredPolyline> = loops
        .iter()
        .map(|l| {
            MeasuredPolyline::new(
                l.points.iter().copied().map(PointUm::of_mm).collect(),
                l.closed,
            )
        })
        .collect();
    let mut placed = Vec::with_capacity(outlines.len());
    for (measured, spans) in outline_spans(outlines, tabs, own, diameter) {
        placed.push(spans.len());
        for span in spans {
            let at = measured.point_at(span.centre);
            let nearest = paths
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.nearest(at)))
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1));
            if let Some((i, (arc, _))) = nearest {
                let (x, y) = paths[i].point_at(arc);
                loops[i].lifts.push(TabLift {
                    centre: Point::new(x / 1_000.0, y / 1_000.0),
                    length: span.width / 1_000.0 + diameter,
                });
            }
        }
    }
    placed
}

/// The lifts of `lifts` on the path `run` (µm, in run order; a closed run ends on its start) as
/// arc stretches in µm from its start, sorted and merged; a stretch over a closed run's start is
/// split there.
#[must_use]
pub fn lift_stretches(run: &MeasuredPolyline, lifts: &[TabLift], closed: bool) -> Vec<(f64, f64)> {
    let length = run.length();
    let mut out = Vec::new();
    for lift in lifts {
        let (arc, _) = run.nearest((um(lift.centre.x), um(lift.centre.y)));
        let half = um(lift.length) / 2.0;
        let (a, b) = (arc - half, arc + half);
        if closed && a < 0.0 {
            out.push((a + length, length));
            out.push((0.0, b));
        } else if closed && b > length {
            out.push((a, length));
            out.push((0.0, b - length));
        } else {
            out.push((a.max(0.0), b.min(length)));
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(out.len());
    for (a, b) in out {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    merged
}

/// The muted line under Count (`0139` criterion 2, UX 19.4): `None` while every path gets Count
/// tabs (or Count is 0); else "Placed: 3 per path", "Placed: 2 to 4 per path" or "Placed: none"
/// for the per-path numbers `placed`.
#[must_use]
pub fn placed_text(count: TabCount, placed: &[usize]) -> Option<String> {
    let n = usize::from(count.get());
    if n == 0 || placed.iter().all(|&k| k >= n) {
        return None;
    }
    let low = placed.iter().copied().min().unwrap_or(0);
    let high = placed.iter().copied().max().unwrap_or(0);
    Some(if high == 0 {
        "Placed: none".to_owned()
    } else if low == high {
        format!("Placed: {low} per path")
    } else {
        format!("Placed: {low} to {high} per path")
    })
}

/// The pieces of `l` the tool cuts at full depth (criterion 55): the loop itself without
/// lifts, else the stretches between its lifts as open polylines, in page mm.
#[must_use]
pub fn cut_pieces(l: &ToolLoop) -> Vec<(Vec<Point>, bool)> {
    if l.lifts.is_empty() {
        return vec![(l.points.clone(), l.closed)];
    }
    let mut run: Vec<PointUm> = l.points.iter().copied().map(PointUm::of_mm).collect();
    if l.closed
        && let Some(&first) = run.first()
    {
        run.push(first);
    }
    let measured = MeasuredPolyline::new(run, false);
    let length = measured.length();
    let lifted = lift_stretches(&measured, &l.lifts, l.closed);
    // The kept stretches between the lifts, a closed loop's last joined to its first.
    let mut kept: Vec<(f64, f64)> = Vec::new();
    let mut from = 0.0;
    for &(a, b) in &lifted {
        if a > from {
            kept.push((from, a));
        }
        from = from.max(b);
    }
    if from < length {
        kept.push((from, length));
    }
    if l.closed && kept.len() > 1 && kept[0].0 <= 0.0 && kept.last().is_some_and(|k| k.1 >= length)
    {
        let last = kept.pop().unwrap_or((0.0, 0.0));
        kept[0].0 = last.0 - length;
    }
    let vertices = measured.vertex_arcs();
    let point = |arc: f64| {
        let (x, y) = measured.point_at(if arc < 0.0 { arc + length } else { arc });
        Point::new(x / 1_000.0, y / 1_000.0)
    };
    kept.into_iter()
        .map(|(a, b)| {
            let mut points = vec![point(a)];
            let mut inner = |lo: f64, hi: f64, shift: f64| {
                points.extend(
                    vertices
                        .iter()
                        .filter(|&&v| v > lo && v < hi)
                        .map(|&v| point(v + shift)),
                );
            };
            if a < 0.0 {
                inner(a + length, length, -length);
                inner(0.0, b, 0.0);
            } else {
                inner(a, b, 0.0);
            }
            points.push(point(b));
            (points, false)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    #[test]
    fn c49_two_tabs_on_a_rectangle_sit_at_a_quarter_and_three_quarters_of_its_outline() {
        let o = ItemOutline {
            anchors: [(0.0, 30.0), (100.0, 30.0), (100.0, 0.0), (0.0, 0.0)]
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        };
        let tabs = ProfileTabs {
            count: TabCount::new(2).unwrap(),
            width: TabWidth::new(5.0).unwrap(),
            skip_inner: false,
        };
        let spans = outline_spans(&[o], &tabs, &OwnMillTabs::Operation, 3.175);
        let (m, spans) = &spans[0];
        assert!((m.length() - 260_000.0).abs() < 1e-6);
        let centres: Vec<f64> = spans.iter().map(|s| s.centre / 1_000.0).collect();
        assert_eq!(centres, [65.0, 195.0]);
        assert_eq!(
            tab_count_for(260_000.0, TabCount::new(20).unwrap(), tabs.width, 3.175),
            7,
            "floor(260 / 32.7)"
        );
    }

    #[test]
    fn c55_a_loop_with_two_lifts_is_cut_in_two_pieces_without_them() {
        let lift = |x: f64, y: f64| TabLift {
            centre: Point::new(x, y),
            length: 10.0,
        };
        // A 40 x 40 loop, lifts on its first side's middle and over its start.
        let l = ToolLoop {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(40.0, 0.0),
                Point::new(40.0, 40.0),
                Point::new(0.0, 40.0),
            ],
            outer: true,
            closed: true,
            lifts: vec![lift(20.0, 0.0), lift(0.0, 0.0)],
        };
        let pieces = cut_pieces(&l);
        assert_eq!(pieces.len(), 2);
        let length = |p: &[Point]| {
            p.windows(2)
                .map(|w| w[0].vector_to(w[1]).length())
                .sum::<f64>()
        };
        let total: f64 = pieces.iter().map(|(p, _)| length(p)).sum();
        assert!((total - 140.0).abs() < 1e-6, "{total}");
        assert!(pieces.iter().all(|(_, closed)| !closed));
    }
}
