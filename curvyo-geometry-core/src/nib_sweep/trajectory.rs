//! The paths of the nib's corners along the centre line (ADR 0095 amendment B3): a corner's path
//! is the centre segment translated where the nib length is constant, else a cubic fit, from one
//! break to the next across smooth junctions, of points of that path at most [`SAMPLE_MM`] apart
//! within 0.004 mm ([`pair`]).

use kurbo::{Affine, Line, ParamCurve, ParamCurveArclen, PathSeg, Point, Vec2};

use super::Nib;
use super::folds;
use super::pair::Pair;
use crate::WidthProfile;

/// The points a varying corner path is fitted through lie at most this far apart (mm).
const SAMPLE_MM: f64 = 0.25;
/// The arc length of a segment is measured to this (mm).
const ARCLEN_ACCURACY_MM: f64 = 1e-4;
/// At most this many parameter steps per centre segment.
const MAX_STEPS: usize = 1 << 14;
/// Parameters closer than this are one break.
const BREAK_GAP: f64 = 1e-9;
/// Stations closer than this (mm) to a break are the break.
const BREAK_MM: f64 = 1e-9;
/// Folds of a varying length closer than this (mm) along the line to each other or to an end or
/// corner are one break: the opposite edges of a nib fold about a step apart there, and an edge
/// near a fold lies nearly along a corner's path, which the fitted pieces must not cross.
const FOLD_MERGE_MM: f64 = 0.5;
/// A junction of centre segments turning by more than this sine (about 0.5 degrees) is a corner.
const CORNER_SINE: f64 = 0.009;
/// The parameter step of a direction at a junction.
const TURN_STEP: f64 = 1e-6;

/// The centre line's segments, the nib length along them, and for a varying length the arc
/// length at each parameter step.
pub(super) struct Centre<'p> {
    segments: Vec<PathSeg>,
    width: f64,
    /// `None` when the nib length is constant (`width`).
    profile: Option<&'p WidthProfile>,
    /// Per segment the arc length from the start of the line at `t = j / steps`.
    tables: Vec<Vec<f64>>,
    total: f64,
}

impl<'p> Centre<'p> {
    /// `None` when the line has no length.
    pub(super) fn new(
        segments: Vec<PathSeg>,
        width: f64,
        profile: Option<&'p WidthProfile>,
    ) -> Option<Self> {
        let (width, profile) = match profile.map(|p| (p, p.constant_multiplier())) {
            None => (width, None),
            Some((_, Some(multiplier))) => (width * multiplier, None),
            Some((p, None)) => (width, Some(p)),
        };
        let mut tables = Vec::new();
        let mut total = 0.0;
        for segment in &segments {
            let table = if profile.is_some() {
                arc_table(segment, total)
            } else {
                vec![total, total + segment.arclen(ARCLEN_ACCURACY_MM)]
            };
            total = *table.last()?;
            tables.push(table);
        }
        (total > 0.0 && total.is_finite()).then_some(Self {
            segments,
            width,
            profile,
            tables,
            total,
        })
    }

    pub(super) fn start(&self) -> Point {
        self.segments[0].start()
    }

    pub(super) fn end(&self) -> Point {
        self.segments[self.segments.len() - 1].end()
    }

    pub(super) fn start_width(&self) -> f64 {
        self.width_at(0, 0.0)
    }

    pub(super) fn end_width(&self) -> f64 {
        self.width_at(self.segments.len() - 1, 1.0)
    }

    pub(super) const fn is_constant(&self) -> bool {
        self.profile.is_none()
    }

    /// The nib length on segment `index` at parameter `t`.
    pub(super) fn width_at(&self, index: usize, t: f64) -> f64 {
        let Some(profile) = self.profile else {
            return self.width;
        };
        let table = &self.tables[index];
        let steps = table.len() - 1;
        #[allow(clippy::cast_precision_loss)]
        let x = t.clamp(0.0, 1.0) * steps as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let j = (x.floor() as usize).min(steps - 1);
        #[allow(clippy::cast_precision_loss)]
        let s = table[j] + (table[j + 1] - table[j]) * (x - j as f64);
        self.width
            * profile
                .sample((s / self.total).clamp(0.0, 1.0))
                .unwrap_or(0.0)
    }

    /// Where `corner` (at `W` = 1) of the nib is on segment `index` at parameter `t`.
    pub(super) fn corner_at(&self, index: usize, t: f64, corner: Vec2) -> Point {
        self.segments[index].eval(t) + corner * self.width_at(index, t)
    }

    /// The arc length on segment `index` at parameter `t` (a varying length only).
    pub(super) fn arc_at(&self, index: usize, t: f64) -> f64 {
        let table = &self.tables[index];
        let steps = table.len() - 1;
        #[allow(clippy::cast_precision_loss)]
        let x = t.clamp(0.0, 1.0) * steps as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let j = (x.floor() as usize).min(steps - 1);
        #[allow(clippy::cast_precision_loss)]
        let s = table[j] + (table[j + 1] - table[j]) * (x - j as f64);
        s
    }

    /// The loops of every edge's strip between the breaks.
    pub(super) fn strip_loops(&self, nib: &Nib) -> Vec<Vec<PathSeg>> {
        let mut loops = Vec::new();
        if self.is_constant() {
            for index in 0..self.segments.len() {
                let breaks = breaks(folds::constant_folds(&self.segments[index], nib));
                for range in breaks.windows(2) {
                    let paths: Vec<Vec<PathSeg>> = nib
                        .corners
                        .iter()
                        .map(|&u| self.translated(index, (range[0], range[1]), u))
                        .collect();
                    for k in 0..4 {
                        loops.push(strip(&paths[k], &paths[(k + 1) % 4]));
                    }
                }
            }
        } else {
            let stations = self.stations();
            let cuts = self.varying_breaks(&stations, nib);
            let u = nib.corners;
            let (mid, half_edge) = ((u[0] + u[3]) * 0.5, (u[0] - u[3]) * 0.5);
            for range in cuts.windows(2) {
                let places = places_between(&stations, (range[0], range[1]));
                let front = Pair::new(self, &places, mid, half_edge);
                let back = Pair::new(self, &places, -mid, half_edge);
                loops.push(strip(&front.plus(), &back.plus()));
                loops.push(strip(&back.minus(), &front.minus()));
                loops.extend(front.thin_strips());
                loops.extend(back.thin_strips());
            }
        }
        loops
    }

    /// The path of `corner` over `(a, b)` of segment `index` at the constant length.
    fn translated(&self, index: usize, (a, b): (f64, f64), corner: Vec2) -> Vec<PathSeg> {
        let piece = self.segments[index].subsegment(a..b);
        vec![Affine::translate(corner * self.width) * piece]
    }

    /// Every parameter step of the arc tables in order, each junction once.
    fn stations(&self) -> Vec<Place> {
        let mut out = Vec::new();
        for (index, table) in self.tables.iter().enumerate() {
            let steps = table.len() - 1;
            let first = usize::from(index > 0);
            #[allow(clippy::cast_precision_loss)]
            out.extend((first..=steps).map(|j| Place {
                index,
                t: j as f64 / steps as f64,
                s: table[j],
            }));
        }
        out
    }

    /// The breaks of a varying length: the ends, the corners of the centre line and the folds of
    /// every edge, folds within [`FOLD_MERGE_MM`] of each other or of another break merged.
    fn varying_breaks(&self, stations: &[Place], nib: &Nib) -> Vec<Place> {
        let mut fixed = vec![stations[0]];
        for index in 1..self.segments.len() {
            let (before, after) = (&self.segments[index - 1], &self.segments[index]);
            if turn(before, after) > CORNER_SINE {
                fixed.push(Place {
                    index,
                    t: 0.0,
                    s: self.tables[index][0],
                });
            }
        }
        fixed.push(stations[stations.len() - 1]);
        let mut folds = folds::varying_folds(self, stations, nib);
        folds.sort_by(|a, b| a.s.total_cmp(&b.s));
        let near_fixed = |s: f64| fixed.iter().any(|f| (f.s - s).abs() <= FOLD_MERGE_MM);
        folds.retain(|f| !near_fixed(f.s));
        let mut groups: Vec<Vec<Place>> = Vec::new();
        for fold in folds {
            match groups.last_mut() {
                Some(group) if fold.s - group[group.len() - 1].s <= FOLD_MERGE_MM => {
                    group.push(fold);
                }
                _ => groups.push(vec![fold]),
            }
        }
        let mut out = fixed;
        out.extend(groups.iter().map(|group| group[group.len() / 2]));
        out.sort_by(|a, b| a.s.total_cmp(&b.s));
        out
    }
}

/// `a`, the stations strictly between `a` and `b`, `b`.
fn places_between(stations: &[Place], (a, b): (Place, Place)) -> Vec<Place> {
    let from = stations.partition_point(|p| p.s <= a.s + BREAK_MM);
    let to = stations.partition_point(|p| p.s < b.s - BREAK_MM);
    std::iter::once(a)
        .chain(stations[from..to.max(from)].iter().copied())
        .chain(std::iter::once(b))
        .collect()
}

/// A place on the centre line: its segment, the parameter there, the arc length from the start.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub(super) index: usize,
    pub(super) t: f64,
    pub(super) s: f64,
}

/// The sine of the turn between the end of `before` and the start of `after`.
fn turn(before: &PathSeg, after: &PathSeg) -> f64 {
    let direction = |segment: &PathSeg, t: f64, sign: f64| {
        let v = (segment.eval(t + sign * TURN_STEP) - segment.eval(t)) * sign;
        v / v.hypot().max(f64::MIN_POSITIVE)
    };
    let (a, b) = (direction(before, 1.0, -1.0), direction(after, 0.0, 1.0));
    if a.dot(b) < 0.0 {
        1.0
    } else {
        a.cross(b).abs()
    }
}

/// The arc length from the line's start at `j / steps` of `segment`, `steps` chosen so that no
/// two neighbouring points lie more than [`SAMPLE_MM`] apart.
fn arc_table(segment: &PathSeg, start: f64) -> Vec<f64> {
    let length = segment.arclen(ARCLEN_ACCURACY_MM);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut steps = ((length / SAMPLE_MM).ceil() as usize).clamp(4, MAX_STEPS);
    loop {
        #[allow(clippy::cast_precision_loss)]
        let points: Vec<Point> = (0..=steps)
            .map(|j| segment.eval(j as f64 / steps as f64))
            .collect();
        let chords: Vec<f64> = points.windows(2).map(|w| (w[1] - w[0]).hypot()).collect();
        let longest = chords.iter().copied().fold(0.0, f64::max);
        if longest <= SAMPLE_MM || steps >= MAX_STEPS {
            let mut table = Vec::with_capacity(steps + 1);
            let mut s = start;
            table.push(s);
            for chord in chords {
                s += chord;
                table.push(s);
            }
            return table;
        }
        steps = (steps * 2).min(MAX_STEPS);
    }
}

/// `0`, the sorted `folds` inside the segment, `1`.
fn breaks(mut folds: Vec<f64>) -> Vec<f64> {
    folds.retain(|t| *t > BREAK_GAP && *t < 1.0 - BREAK_GAP);
    folds.sort_by(f64::total_cmp);
    let mut out = vec![0.0];
    for t in folds {
        if out.last().is_some_and(|last| t - last > BREAK_GAP) {
            out.push(t);
        }
    }
    if 1.0 - out[out.len() - 1] <= BREAK_GAP {
        out.pop();
    }
    out.push(1.0);
    out
}

/// The strip between the paths `from` and `to` of one edge's corners: `from` forward, the edge at
/// the end, `to` back, the edge at the start.
pub(super) fn strip(from: &[PathSeg], to: &[PathSeg]) -> Vec<PathSeg> {
    let mut pieces: Vec<PathSeg> = from.to_vec();
    let (from_start, from_end) = (from[0].start(), from[from.len() - 1].end());
    let (to_start, to_end) = (to[0].start(), to[to.len() - 1].end());
    pieces.push(PathSeg::Line(Line::new(from_end, to_end)));
    pieces.extend(to.iter().rev().map(PathSeg::reverse));
    pieces.push(PathSeg::Line(Line::new(to_start, from_start)));
    pieces
}
