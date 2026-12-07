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

use super::chunks::Chunk;
pub use super::chunks::ChunkView;
use super::consolidate::{Joined, consolidated};
use super::runs::{Ends, corner_reach, corners, ladder_fit};
pub use super::seams::SEAM_SPACING_MM;
use super::seams::{CORNER_SNAP_MM, FINAL_FLOOR_MM, Seam, seam_at};
use super::{COINCIDENT_MM, FittedStroke, MIN_ACCURACY_MM, MIN_WIDTH_BOUND_MM, StrokeSample};
use crate::centre_line::{fit_profile_pinned, fit_profile_within};
use crate::cubic_fit::anchors_of;
use crate::medial_axis::AxisSample;
use crate::{OutlineTriple, WidthProfile};

/// How many corner reaches back a chunk looks for corners.
const CORNER_WINDOW: f64 = 4.0;

/// Where a continuing stroke starts: the end node it continues and, for a smooth join, the
/// direction it must leave that node in (`specs/0158-pen-display` criteria 14, 15).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartPin {
    /// The first tip.
    pub point: DocPoint,
    /// The forced first direction, `None` for a free one.
    pub tangent: Option<DocVec>,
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
    ///
    /// # Panics
    /// If `all` is shorter than the tip list of an earlier call: the list only grows.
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
        let catch = self.accepted_catch_up(catch_up);
        let open = self.open.clone().or_else(|| self.open_chunk());
        let mut pieces = self.joined_chunks(open.as_ref());
        let (tips, widths) = self.with_catch_up(catch, &mut pieces);
        if tips.len() < 2 || pieces.is_empty() {
            return None;
        }
        self.fitted(&pieces, &tips, &widths)
    }

    /// The catch-up sample and its width when it is finite and apart from the last tip.
    fn accepted_catch_up(&self, catch_up: Option<StrokeSample>) -> Option<(Point, f64)> {
        let c = catch_up?;
        let p = Point::new(c.point.x, c.point.y);
        let apart = self
            .tips
            .last()
            .is_some_and(|&l| (p - l).hypot() >= COINCIDENT_MM);
        (p.x.is_finite() && p.y.is_finite() && apart).then_some((p, c.width.as_mm()))
    }

    /// The final chunks and `open` as pieces to consolidate; a seam that is smooth joins smoothly.
    fn joined_chunks(&self, open: Option<&Chunk>) -> Vec<Joined> {
        self.chunks
            .iter()
            .chain(open)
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
            .collect()
    }

    /// All tips and widths, with the `catch` point as one more tip and a straight piece to it.
    fn with_catch_up(
        &self,
        catch: Option<(Point, f64)>,
        pieces: &mut Vec<Joined>,
    ) -> (Vec<Point>, Vec<f64>) {
        let mut tips = self.tips.clone();
        let mut widths = self.widths.clone();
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
        (tips, widths)
    }

    /// Consolidates `pieces` and fits the width profile over all `tips`.
    fn fitted(&self, pieces: &[Joined], tips: &[Point], widths: &[f64]) -> Option<FittedStroke> {
        let path = consolidated(pieces, tips, self.accuracy);
        let anchors = anchors_of(&path, false);
        if anchors.len() < 2 {
            return None;
        }
        let base = widths.iter().copied().fold(0.0_f64, f64::max);
        let profile = match self.width_tolerance {
            Some(bound) if base > 0.0 => {
                let axis = axis_of(tips, widths);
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
            let seam = seam_at(&self.tips, &self.arc, self.accuracy, candidate, last.index);
            let chunk = self.fit_chunk(last, seam);
            self.chunks.push(chunk);
            self.seams.push(seam);
            self.pending = None;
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
