//! The height map at a play position (`specs/0161-cnc-output` criterion 109, `adrs.md` CN45):
//! Play sweeps on from where it was, a scrub back restores the nearest checkpoint first.

use super::build::{MapBuild, stamp};
use super::grid::{Grid, HeightMap};
use super::job::{MapAt, MapSegment};
use crate::work::WorkPoint;

/// The map at one play position: every segment before the head swept whole, the head's
/// segment up to the head.
#[derive(Debug, Clone)]
pub struct MapPlay {
    map: HeightMap,
    /// The segments swept whole.
    whole: usize,
    /// How far the head's segment (the one after the whole ones) is swept, 0 to 1.
    part: f64,
}

impl MapPlay {
    /// Uncut material over `grid`.
    #[must_use]
    pub fn new(grid: Grid) -> Self {
        Self {
            map: HeightMap::new(grid),
            whole: 0,
            part: 0.0,
        }
    }

    /// The map.
    #[must_use]
    pub const fn map(&self) -> &HeightMap {
        &self.map
    }

    /// Where the map stands.
    #[must_use]
    pub const fn at(&self) -> MapAt {
        MapAt {
            segment: self.whole,
            fraction: self.part,
        }
    }

    /// Moves the map to `at` of `build`'s job (criterion 109): on from where it stands, else
    /// from the latest checkpoint at or before `at` when that is nearer or `at` lies behind.
    /// `build` must be built past `at` for a scrub back.
    pub fn go_to(&mut self, build: &MapBuild, at: MapAt) {
        let job = build.job();
        let segments = job.segments();
        let at = MapAt {
            segment: at.segment.min(segments.len()),
            fraction: if at.segment >= segments.len() {
                0.0
            } else {
                at.fraction.clamp(0.0, 1.0)
            },
        };
        if self.map.grid() != job.grid() {
            *self = Self::new(job.grid());
        }
        let behind = (at.segment, at.fraction) < (self.whole, self.part);
        let nearest = build.checkpoints.at[build
            .checkpoints
            .at
            .partition_point(|&s| s <= at.segment)
            .max(1)
            - 1];
        if behind || nearest > self.whole {
            self.whole = build.checkpoints.restore(&mut self.map, at.segment);
            self.part = 0.0;
        }
        self.map.next_stamp();
        for s in &segments[self.whole..at.segment] {
            stamp(&mut self.map, job, s);
        }
        self.whole = at.segment;
        self.part = at.fraction;
        if at.fraction > 0.0 {
            let s = segments[at.segment];
            let lerp = |a: f64, b: f64| a + (b - a) * at.fraction;
            let to = WorkPoint::mm(
                lerp(s.from.x(), s.to.x()),
                lerp(s.from.y(), s.to.y()),
                lerp(s.from.z(), s.to.z()),
            );
            stamp(&mut self.map, job, &MapSegment { to, ..s });
        }
    }
}
