//! The live fit of a stroke in progress (ADR 0095 amendment S2, `specs/0158-pen-display` slice 3
//! criteria 8 to 10): the tips are cut at seams into chunks that are fitted once, and only the
//! open last chunk is refitted on each update.
//!
//! A seam is the first tip past every [`SEAM_SPACING_MM`] of arc; a corner within
//! [`CORNER_SNAP_MM`] of it takes its place. It is final once the tips run `max(1 mm, corner
//! reach)` past it; its tangent is the chord between the tips 1 mm before and after it, which does
//! not depend on Smoothing. Every decision is made per tip, so how the tips were split into
//! updates never changes the result.

use curvyo_document_core::{Length, Point as DocPoint, Vec2 as DocVec};
use kurbo::{BezPath, Point, Vec2};

use super::consolidate::{Joined, consolidated};
use super::runs::{Ends, corner_reach, corners, ladder_fit};
use super::{COINCIDENT_MM, FittedStroke, MIN_ACCURACY_MM, MIN_WIDTH_BOUND_MM, StrokeSample};
use crate::centre_line::{fit_profile_pinned, fit_profile_within};
use crate::cubic_fit::anchors_of;
use crate::medial_axis::AxisSample;
use crate::{OutlineTriple, PathMeasure, WidthProfile};

/// The arc length between two seams, in millimetres (Proposal).
pub const SEAM_SPACING_MM: f64 = 6.0;
/// How far before and after a seam its tangent chord reaches, in millimetres.
const SEAM_TANGENT_MM: f64 = 1.0;
/// A corner this close to a seam (mm of arc) takes its place.
const CORNER_SNAP_MM: f64 = 1.0;
/// How many corner reaches back a chunk looks for corners.
const CORNER_WINDOW: f64 = 4.0;
/// The least run past a seam before it is final, in millimetres.
const FINAL_FLOOR_MM: f64 = 1.0;

/// Where a continuing stroke starts: the end node it continues and, for a smooth join, the
/// direction it must leave that node in (`specs/0158-pen-display` criteria 14, 15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartPin {
    /// The first tip.
    pub point: DocPoint,
    /// The forced first direction, `None` for a free one.
    pub tangent: Option<DocVec>,
}

/// A seam: the tip it sits on and its tangent, `None` at a corner or a free end.
#[derive(Debug, Clone, Copy)]
struct Seam {
    index: usize,
    tangent: Option<Vec2>,
}

/// One fitted chunk: its tips, its curve and the preview widths along it.
#[derive(Debug, Clone)]
struct Chunk {
    from: usize,
    to: usize,
    path: BezPath,
    /// Per segment: whether its end is a corner of the chunk's runs.
    corner_after: Vec<bool>,
    anchors: Vec<OutlineTriple>,
    profile: Option<(WidthProfile, f64)>,
    stale: bool,
}

/// One chunk of the preview: its anchors and its widths (`None` without a width tolerance).
#[derive(Debug, Clone, Copy)]
pub struct ChunkView<'a> {
    /// The anchors as `(point, handle_in, handle_out)`.
    pub anchors: &'a [OutlineTriple],
    profile: Option<&'a (WidthProfile, f64)>,
}

impl ChunkView<'_> {
    /// Points along the chunk every `step` of arc (both ends included) with the width there.
    #[must_use]
    pub fn samples(&self, step: Length) -> Vec<(DocPoint, Option<f64>)> {
        let measure = PathMeasure::new(self.anchors, false);
        let total = measure.length().as_mm();
        let step = step.as_mm().max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = ((total / step).ceil() as usize).max(1);
        (0..=count)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let s = total * k as f64 / count as f64;
                let point = measure.at(Length::from_mm(s)).point;
                let width = self.profile.map(|(profile, base)| {
                    let at = if total > 0.0 { s / total } else { 0.0 };
                    profile.sample(at).unwrap_or(1.0) * base
                });
                (point, width)
            })
            .collect()
    }
}

/// The live fit of one stroke.
#[derive(Debug, Clone)]
pub struct LiveFit {
    accuracy: f64,
    width_tolerance: Option<f64>,
    tips: Vec<Point>,
    widths: Vec<f64>,
    arc: Vec<f64>,
    /// The caller's index of each kept tip.
    source: Vec<usize>,
    seen: usize,
    seams: Vec<Seam>,
    pending: Option<usize>,
    chunks: Vec<Chunk>,
    open: Option<Chunk>,
    start_tangent: Option<Vec2>,
    /// Counts the refits of final chunks' widths, so a cache of their views knows when to rebuild.
    revision: u64,
}

impl LiveFit {
    /// An empty fit within `accuracy` (floored at [`MIN_ACCURACY_MM`]); with a
    /// `width_tolerance`, widths within half of it.
    #[must_use]
    pub fn new(accuracy: Length, width_tolerance: Option<Length>) -> Self {
        Self {
            accuracy: accuracy.as_mm().max(MIN_ACCURACY_MM),
            width_tolerance: width_tolerance.map(|t| t.as_mm().max(MIN_WIDTH_BOUND_MM)),
            tips: Vec::new(),
            widths: Vec::new(),
            arc: Vec::new(),
            source: Vec::new(),
            seen: 0,
            seams: Vec::new(),
            pending: None,
            chunks: Vec::new(),
            open: None,
            start_tangent: None,
            revision: 0,
        }
    }

    /// Moves the first tip onto `pin.point` and forces its direction (a continue, criterion 15).
    /// Only before the first seam is final.
    pub fn pin_start(&mut self, pin: StartPin) {
        if !self.chunks.is_empty() {
            return;
        }
        self.start_tangent = pin.tangent.map(|t| Vec2::new(t.x, t.y));
        if let Some(first) = self.tips.first_mut() {
            *first = Point::new(pin.point.x, pin.point.y);
            for i in 1..self.tips.len() {
                self.arc[i] = self.arc[i - 1] + (self.tips[i] - self.tips[i - 1]).hypot();
            }
        }
        if let Some(seam) = self.seams.first_mut() {
            seam.tangent = self.start_tangent;
        }
        self.open = None;
    }

    /// Takes the caller's whole tip list: the tips past the ones seen are new, and the widths of
    /// those from `widths_from` on may have changed.
    pub fn extend(&mut self, all: &[StrokeSample], widths_from: usize) {
        if widths_from < self.seen {
            for k in (0..self.tips.len()).rev() {
                if self.source[k] < widths_from {
                    break;
                }
                let width = all[self.source[k]].width.as_mm();
                if width.to_bits() != self.widths[k].to_bits() {
                    self.widths[k] = width;
                    for chunk in self.chunks.iter_mut().rev() {
                        if chunk.to < k {
                            break;
                        }
                        chunk.stale |= chunk.from <= k;
                    }
                }
            }
        }
        for (i, sample) in all.iter().enumerate().skip(self.seen) {
            self.push_tip(sample, i);
        }
        self.seen = self.seen.max(all.len());
        self.open = None;
    }

    /// Refits the open chunk and the widths of chunks whose tips changed width.
    pub fn refresh(&mut self) {
        let stale: Vec<usize> = (0..self.chunks.len())
            .filter(|&k| self.chunks[k].stale)
            .collect();
        for k in stale {
            let (from, to) = (self.chunks[k].from, self.chunks[k].to);
            let profile = self.chunk_profile(&self.chunks[k].anchors, from, to);
            self.chunks[k].profile = profile;
            self.chunks[k].stale = false;
            self.revision += 1;
        }
        if self.open.is_none() {
            self.open = self.open_chunk();
        }
    }

    /// The final chunks, then the open chunk (after [`Self::refresh`]).
    #[must_use]
    pub fn chunks(&self) -> Vec<ChunkView<'_>> {
        self.chunks
            .iter()
            .chain(self.open.as_ref())
            .map(|chunk| ChunkView {
                anchors: &chunk.anchors,
                profile: chunk.profile.as_ref(),
            })
            .collect()
    }

    /// How many chunks are final: their views never change but for their widths.
    #[must_use]
    pub fn final_count(&self) -> usize {
        self.chunks.len()
    }

    /// Changes whenever a final chunk's widths were refitted.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// The last tip, if any.
    #[must_use]
    pub fn last_tip(&self) -> Option<DocPoint> {
        self.tips.last().map(|p| DocPoint::new(p.x, p.y))
    }

    /// The fitted stroke: the chunks, the open chunk over all tips and the `catch_up` as one
    /// straight stretch, consolidated, with a profile within half the width tolerance of every
    /// tip's width. `None` for fewer than two distinct points.
    #[must_use]
    pub fn finish(&self, catch_up: Option<StrokeSample>) -> Option<FittedStroke> {
        let mut tips = self.tips.clone();
        let mut widths = self.widths.clone();
        let catch = catch_up.and_then(|c| {
            let p = Point::new(c.point.x, c.point.y);
            let apart = tips
                .last()
                .is_some_and(|&l| (p - l).hypot() >= COINCIDENT_MM);
            (p.x.is_finite() && p.y.is_finite() && apart).then_some((p, c.width.as_mm()))
        });
        let open = self.open.clone().or_else(|| self.open_chunk());
        let mut pieces: Vec<Joined> = self
            .chunks
            .iter()
            .chain(open.as_ref())
            .zip(
                self.seams
                    .iter()
                    .skip(1)
                    .map(|s| s.tangent.is_some())
                    .chain([false]),
            )
            .map(|(chunk, smooth_end)| {
                let mut joins: Vec<bool> = chunk.corner_after.iter().map(|c| !c).collect();
                if let Some(last) = joins.last_mut() {
                    *last = smooth_end;
                }
                Joined {
                    path: chunk.path.clone(),
                    tips: (chunk.from, chunk.to),
                    joins,
                }
            })
            .collect();
        if let Some((point, width)) = catch {
            let last = tips.len() - 1;
            let mut line = BezPath::new();
            line.move_to(tips[last]);
            line.line_to(point);
            tips.push(point);
            widths.push(width);
            pieces.push(Joined {
                path: line,
                tips: (last, last + 1),
                joins: vec![false],
            });
        }
        if tips.len() < 2 || pieces.is_empty() {
            return None;
        }
        let path = consolidated(&pieces, &tips, self.accuracy);
        let anchors = anchors_of(&path, false);
        if anchors.len() < 2 {
            return None;
        }
        let base = widths.iter().copied().fold(0.0_f64, f64::max);
        let profile = match self.width_tolerance {
            Some(bound) if base > 0.0 => {
                let axis = axis_of(&tips, &widths);
                fit_profile_within(&anchors, &axis, base, (bound / 2.0).max(MIN_WIDTH_BOUND_MM))
            }
            _ => None,
        };
        Some(FittedStroke {
            anchors,
            width: Length::from_mm(base),
            profile,
        })
    }

    fn push_tip(&mut self, sample: &StrokeSample, index: usize) {
        let p = Point::new(sample.point.x, sample.point.y);
        let finite = p.x.is_finite() && p.y.is_finite();
        let apart = self
            .tips
            .last()
            .is_none_or(|&last| (p - last).hypot() >= COINCIDENT_MM);
        if !finite || !apart {
            return;
        }
        let along = self.tips.last().map_or(0.0, |&last| {
            self.arc[self.arc.len() - 1] + (p - last).hypot()
        });
        self.tips.push(p);
        self.widths.push(sample.width.as_mm());
        self.arc.push(along);
        self.source.push(index);
        if self.seams.is_empty() {
            self.seams.push(Seam {
                index: 0,
                tangent: self.start_tangent,
            });
        }
        self.advance();
    }

    /// Decides the seams the newest tip makes final and fits their chunks.
    fn advance(&mut self) {
        let end = self.tips.len() - 1;
        let reach = FINAL_FLOOR_MM.max(corner_reach(self.accuracy));
        loop {
            let Some(&last) = self.seams.last() else {
                return;
            };
            let candidate = match self.pending {
                Some(j) => j,
                None if self.arc[end] >= self.arc[last.index] + SEAM_SPACING_MM => end,
                None => return,
            };
            self.pending = Some(candidate);
            if self.arc[end] < self.arc[candidate] + reach {
                return;
            }
            let seam = self.seam_at(candidate, last.index);
            let chunk = self.fit_chunk(last, seam);
            self.chunks.push(chunk);
            self.seams.push(seam);
            self.pending = None;
        }
    }

    /// The seam for the candidate tip `j`: a corner within 1 mm of arc takes its place, else
    /// `j` with the chord of the tips 1 mm before and after it as its tangent.
    fn seam_at(&self, j: usize, last: usize) -> Seam {
        let end = self.tips.len() - 1;
        let reach = corner_reach(self.accuracy);
        let mut low = j;
        while low > last && self.arc[low] > self.arc[j] - CORNER_SNAP_MM - reach {
            low -= 1;
        }
        let corner = corners(&self.tips[low..=end], self.accuracy)
            .into_iter()
            .map(|c| c + low)
            .filter(|&c| c > last && c < end)
            .filter(|&c| (self.arc[c] - self.arc[j]).abs() <= CORNER_SNAP_MM)
            .min_by(|&a, &b| {
                let (da, db) = (
                    (self.arc[a] - self.arc[j]).abs(),
                    (self.arc[b] - self.arc[j]).abs(),
                );
                da.total_cmp(&db).then(a.cmp(&b))
            });
        if let Some(index) = corner {
            return Seam {
                index,
                tangent: None,
            };
        }
        let mut before = j;
        while before > 0 && self.arc[before] > self.arc[j] - SEAM_TANGENT_MM {
            before -= 1;
        }
        let mut after = j;
        while after < end && self.arc[after] < self.arc[j] + SEAM_TANGENT_MM {
            after += 1;
        }
        let chord = self.tips[after] - self.tips[before];
        Seam {
            index: j,
            tangent: (chord.hypot() > COINCIDENT_MM).then_some(chord),
        }
    }

    /// The fitted chunk from seam `from` to seam `to`: corners inside, then the ladder per run,
    /// the seams' tangents forced at the chunk's ends.
    fn fit_chunk(&self, from: Seam, to: Seam) -> Chunk {
        let reach = corner_reach(self.accuracy) + CORNER_SNAP_MM;
        let end = self.tips.len() - 1;
        // The corner window reaches far back, so that a chunk sees the corners its neighbour saw.
        let mut low = from.index;
        while low > 0 && self.arc[low] > self.arc[from.index] - CORNER_WINDOW * reach {
            low -= 1;
        }
        let mut high = to.index;
        while high < end && self.arc[high] < self.arc[to.index] + reach {
            high += 1;
        }
        let near_corner_seam = |c: usize, seam: Seam| {
            seam.tangent.is_none() && (self.arc[c] - self.arc[seam.index]).abs() < reach
        };
        let mut cuts = vec![from.index];
        cuts.extend(
            corners(&self.tips[low..=high], self.accuracy)
                .into_iter()
                .map(|c| c + low)
                .filter(|&c| c > from.index && c < to.index)
                .filter(|&c| !near_corner_seam(c, from) && !near_corner_seam(c, to)),
        );
        cuts.push(to.index);
        let mut path = BezPath::new();
        path.move_to(self.tips[from.index]);
        let runs = cuts.len() - 1;
        let mut corner_after = Vec::new();
        for (k, pair) in cuts.windows(2).enumerate() {
            let ends = Ends {
                start: if k == 0 { from.tangent } else { None },
                end: if k + 1 == runs { to.tangent } else { None },
            };
            let run = ladder_fit(&self.tips[pair[0]..=pair[1]], self.accuracy, ends);
            for element in run.elements().iter().skip(1) {
                path.push(*element);
                corner_after.push(false);
            }
            if let Some(last) = corner_after.last_mut() {
                *last = k + 1 < runs;
            }
        }
        let anchors = anchors_of(&path, false);
        let profile = self.chunk_profile(&anchors, from.index, to.index);
        Chunk {
            from: from.index,
            to: to.index,
            path,
            corner_after,
            anchors,
            profile,
            stale: false,
        }
    }

    /// The open chunk: from the last final seam to the last tip.
    fn open_chunk(&self) -> Option<Chunk> {
        let last = *self.seams.last()?;
        let end = self.tips.len().checked_sub(1)?;
        (end > last.index).then(|| {
            self.fit_chunk(
                last,
                Seam {
                    index: end,
                    tangent: None,
                },
            )
        })
    }

    /// The preview widths of a chunk, both ends at their tips' widths.
    fn chunk_profile(
        &self,
        anchors: &[OutlineTriple],
        from: usize,
        to: usize,
    ) -> Option<(WidthProfile, f64)> {
        let bound = self.width_tolerance?;
        let widths = &self.widths[from..=to];
        let base = widths.iter().copied().fold(0.0_f64, f64::max);
        if base <= 0.0 || anchors.len() < 2 {
            return None;
        }
        let axis = axis_of(&self.tips[from..=to], widths);
        fit_profile_pinned(anchors, &axis, base, (bound / 2.0).max(MIN_WIDTH_BOUND_MM))
            .map(|profile| (profile, base))
    }
}

fn axis_of(tips: &[Point], widths: &[f64]) -> Vec<AxisSample> {
    tips.iter()
        .zip(widths)
        .map(|(&point, &w)| AxisSample {
            point,
            radius: w / 2.0,
        })
        .collect()
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
