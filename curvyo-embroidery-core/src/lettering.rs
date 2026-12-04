//! A text item sewn letter by letter in reading order (`specs/0160-embroidery` criteria 158 to
//! 160, `adrs.md` EM54): each letter one block of runs entered at its point nearest the previous
//! letter's end, so the joins between close letters stay jumps under Trim over.

use crate::fill_ends::FillTargets;
use crate::glyph_satin::{glyph_columns, nearest_chain};
use crate::item_direction::{corners, rotated};
use crate::item_runs::{KindRuns, LeftOut, item_runs_toward, polyline};
use crate::operation::OpKind;
use crate::operation_settings::EmbroiderySettings;
use crate::pattern_input::PatternInput;
use crate::plan::{ItemOutline, Lettering, PlanItem};

/// The runs of the text `item` with `lettering` in an operation of `kind` with the numbers `s`:
/// its letters in reading order, each starting nearest where the last one ended; a fill letter
/// with the operation's `travel`. A Satin column sews an outline font's glyphs along their
/// centre lines (criterion 159) and a single-line font's strokes as columns of the text's stroke
/// width (criterion 160). Manual and Ripple sew the whole item as built. `targets` are the
/// text's own Start and End (a fill's markers or its operation's side, criteria 108, 109): the
/// first letter is entered nearest Start, the last aims at End.
pub(crate) fn letter_runs(
    (kind, s, pattern): (OpKind, EmbroiderySettings, &PatternInput),
    item: &PlanItem,
    lettering: &Lettering,
    targets: FillTargets,
) -> KindRuns {
    let travel = targets.travel;
    let mut out = KindRuns {
        tied: true,
        ..KindRuns::default()
    };
    let mut at: Option<kurbo::Point> = targets.start;
    let mut sewn = 0_usize;
    let mut left_out = None;
    let mut coloured = true;
    let mut first = 0;
    let mut slices: Vec<&[ItemOutline]> = Vec::with_capacity(lettering.letters.len());
    for &count in &lettering.letters {
        let end = (first + count).min(item.outlines.len());
        if end > first {
            slices.push(&item.outlines[first..end]);
        }
        first = end;
    }
    for (k, outlines) in slices.iter().enumerate() {
        let toward = match slices.get(k + 1) {
            Some(next) => nearest_anchor(next, outlines),
            None => targets.end,
        };
        let letter = letter_runs_of(
            (kind, s, pattern),
            item,
            (outlines, lettering.single_line),
            (at, toward),
            travel,
        );
        out.too_wide |= letter.too_wide;
        out.narrow |= letter.narrow;
        if letter.runs.is_empty() {
            left_out = left_out.or(letter.left_out);
            continue;
        }
        sewn += 1;
        coloured &= letter.colours.len() == letter.runs.len();
        at = letter
            .runs
            .iter()
            .rev()
            .find_map(|r| r.last().copied())
            .or(at);
        out.colours.extend(letter.colours);
        out.runs.extend(letter.runs);
    }
    if !coloured {
        out.colours.clear();
    }
    if sewn == 0 {
        out.left_out = left_out;
    }
    out
}

/// The anchor of `next` nearest any anchor of `outlines`: where a fill letter aims to end so the
/// next letter is entered close by.
fn nearest_anchor(next: &[ItemOutline], outlines: &[ItemOutline]) -> Option<kurbo::Point> {
    let anchors = |o: &[ItemOutline]| -> Vec<kurbo::Point> {
        o.iter()
            .flat_map(|o| o.anchors.iter().map(|a| kurbo::Point::new(a.0.x, a.0.y)))
            .collect()
    };
    let mine = anchors(outlines);
    let gap = |p: kurbo::Point| {
        mine.iter()
            .map(|q| p.distance(*q))
            .fold(f64::INFINITY, f64::min)
    };
    anchors(next)
        .into_iter()
        .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
}

/// One letter's runs: `outlines` of `item`, entered nearest `at`; a fill aims to end nearest
/// `toward`, the next letter.
fn letter_runs_of(
    (kind, s, pattern): (OpKind, EmbroiderySettings, &PatternInput),
    item: &PlanItem,
    (outlines, single_line): (&[ItemOutline], bool),
    (at, toward): (Option<kurbo::Point>, Option<kurbo::Point>),
    travel: bool,
) -> KindRuns {
    let letter = |outlines: Vec<ItemOutline>| PlanItem {
        outlines,
        stroke_width: item.stroke_width,
        width_points: Vec::new(),
        stacking: item.stacking,
        guide: None,
        centre: None,
        sewing: crate::plan::ItemSewing::default(),
        lettering: None,
    };
    if kind == OpKind::SatinColumn && !single_line {
        let columns = glyph_columns(outlines, s, at);
        return KindRuns {
            left_out: columns.runs.is_empty().then_some(LeftOut::NoRails),
            runs: columns.runs,
            tied: true,
            too_wide: columns.too_wide,
            ..KindRuns::default()
        };
    }
    if kind == OpKind::SatinColumn {
        // Each stroke its own one-path column at the text's stroke width (criterion 160).
        let mut parts = Vec::new();
        for o in outlines {
            let runs = item_runs_toward(
                kind,
                s,
                &letter(vec![o.clone()]),
                FillTargets::default(),
                pattern,
            );
            parts.extend(runs.runs.into_iter().filter(|r| r.len() >= 2));
        }
        return KindRuns {
            left_out: parts.is_empty().then_some(LeftOut::NoRails),
            runs: nearest_chain(parts, at),
            tied: true,
            ..KindRuns::default()
        };
    }
    if kind.is_fill() {
        // Each area of the letter on its own (the stem and the dot of an "i"), nearest first,
        // each aiming at the next so the letter ends toward the next letter.
        let mut left = areas(outlines);
        let mut out = KindRuns::default();
        let mut here = at;
        let mut left_out = None;
        while !left.is_empty() {
            let k = here.map_or(0, |p| nearest_area(&left, p));
            let area = left.remove(k);
            let aim = if left.is_empty() {
                toward
            } else {
                let next = nearest_area_to(&left, &area);
                nearest_anchor(&left[next], &area)
            };
            let targets = FillTargets {
                start: here,
                end: aim.filter(|_| kind.takes_end()),
                travel,
            };
            let runs = item_runs_toward(kind, s, &letter(area), targets, pattern);
            out.tied = runs.tied;
            out.narrow |= runs.narrow;
            left_out = left_out.or(runs.left_out);
            if let Some(end) = runs.runs.iter().rev().find_map(|r| r.last().copied()) {
                here = Some(end);
            }
            if runs.colours.len() == runs.runs.len() {
                out.colours.extend(runs.colours);
            }
            out.runs.extend(runs.runs);
        }
        if out.runs.is_empty() {
            out.left_out = left_out;
        }
        if out.colours.len() != out.runs.len() {
            out.colours.clear();
        }
        return out;
    }
    item_runs_toward(
        kind,
        s,
        &letter(turned(outlines, at)),
        FillTargets::default(),
        pattern,
    )
}

/// A line letter's outlines in nearest-next order from `at`, each entered at its nearest end
/// (open) or nearest point (closed), as corner outlines of their flattened points.
fn turned(outlines: &[ItemOutline], at: Option<kurbo::Point>) -> Vec<ItemOutline> {
    let mut left: Vec<(Vec<kurbo::Point>, bool)> = outlines
        .iter()
        .map(|o| (polyline(o), o.closed))
        .filter(|(l, _)| l.len() >= 2)
        .collect();
    let mut out = Vec::with_capacity(left.len());
    let mut here = at;
    while !left.is_empty() {
        let Some(from) = here else {
            let (line, closed) = left.remove(0);
            here = line.last().copied();
            out.push(corners(&line, closed));
            continue;
        };
        let mut best = (0, Entry::Start, f64::INFINITY);
        for (k, (line, closed)) in left.iter().enumerate() {
            let entry = nearest_entry(line, *closed, from);
            if entry.1 < best.2 - 1e-9 {
                best = (k, entry.0, entry.1);
            }
        }
        let (line, closed) = left.remove(best.0);
        let line = match best.1 {
            Entry::Start => line,
            Entry::End => line.into_iter().rev().collect(),
            Entry::Arc(arc) => rotated(&line, arc),
        };
        here = line.last().copied();
        out.push(corners(&line, closed));
    }
    out
}

/// Where a line is entered.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// At its first point.
    Start,
    /// At its last point, sewn backwards.
    End,
    /// A closed ring at this arc length.
    Arc(f64),
}

/// The entry of `line` nearest `from` and its distance: an open line's nearer end, a closed
/// ring's nearest point.
fn nearest_entry(line: &[kurbo::Point], closed: bool, from: kurbo::Point) -> (Entry, f64) {
    if !closed {
        let (a, b) = (from.distance(line[0]), from.distance(line[line.len() - 1]));
        return if b < a - 1e-9 {
            (Entry::End, b)
        } else {
            (Entry::Start, a)
        };
    }
    let (mut best, mut best_arc, mut walked) = (f64::INFINITY, 0.0, 0.0);
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let t = if length > 0.0 {
            ((from - pair[0]).dot(pair[1] - pair[0]) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = from.distance(pair[0].lerp(pair[1], t));
        if d < best - 1e-9 {
            (best, best_arc) = (d, walked + t * length);
        }
        walked += length;
    }
    (Entry::Arc(best_arc), best)
}

/// Whether the closed `ring` (ending on its start) holds `p` (even-odd).
fn ring_holds(ring: &[kurbo::Point], p: kurbo::Point) -> bool {
    let mut inside = false;
    for pair in ring.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// A letter's closed outlines grouped into areas: each outer outline with the holes directly
/// inside it, in outline order.
fn areas(outlines: &[ItemOutline]) -> Vec<Vec<ItemOutline>> {
    let closed: Vec<&ItemOutline> = outlines.iter().filter(|o| o.closed).collect();
    let rings: Vec<Vec<kurbo::Point>> = closed.iter().map(|o| polyline(o)).collect();
    let containers = |i: usize| -> Vec<usize> {
        let Some(&p) = rings[i].first() else {
            return Vec::new();
        };
        (0..rings.len())
            .filter(|&j| j != i && rings[j].len() >= 3 && ring_holds(&rings[j], p))
            .collect()
    };
    let depth: Vec<usize> = (0..rings.len()).map(|i| containers(i).len()).collect();
    let mut groups: Vec<(usize, Vec<ItemOutline>)> = Vec::new();
    for i in 0..rings.len() {
        if depth[i].is_multiple_of(2) {
            groups.push((i, vec![closed[i].clone()]));
        }
    }
    for i in 0..rings.len() {
        if !depth[i].is_multiple_of(2)
            && let Some(outer) = containers(i)
                .into_iter()
                .find(|&j| depth[j] + 1 == depth[i])
            && let Some(group) = groups.iter_mut().find(|(o, _)| *o == outer)
        {
            group.1.push(closed[i].clone());
        }
    }
    groups.into_iter().map(|(_, g)| g).collect()
}

/// The distance from `p` to the nearest anchor of `area`.
fn area_distance(area: &[ItemOutline], p: kurbo::Point) -> f64 {
    area.iter()
        .flat_map(|o| o.anchors.iter())
        .map(|a| p.distance(kurbo::Point::new(a.0.x, a.0.y)))
        .fold(f64::INFINITY, f64::min)
}

/// The index of the area of `areas` nearest `p`.
fn nearest_area(areas: &[Vec<ItemOutline>], p: kurbo::Point) -> usize {
    (0..areas.len())
        .min_by(|&a, &b| area_distance(&areas[a], p).total_cmp(&area_distance(&areas[b], p)))
        .unwrap_or(0)
}

/// The index of the area of `areas` nearest `area`'s anchors.
fn nearest_area_to(areas: &[Vec<ItemOutline>], area: &[ItemOutline]) -> usize {
    let gap = |other: &[ItemOutline]| {
        area.iter()
            .flat_map(|o| o.anchors.iter())
            .map(|a| area_distance(other, kurbo::Point::new(a.0.x, a.0.y)))
            .fold(f64::INFINITY, f64::min)
    };
    (0..areas.len())
        .min_by(|&a, &b| gap(&areas[a]).total_cmp(&gap(&areas[b])))
        .unwrap_or(0)
}
