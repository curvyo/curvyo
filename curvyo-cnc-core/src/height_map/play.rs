//! The height map at a play position (`specs/0161-cnc-output` criterion 109, `adrs.md` CN45):
//! Play sweeps on from where it was, a scrub back restores the nearest checkpoint first.

use super::build::{MapBuild, stamp};
use super::grid::Grid;
use super::job::{MapAt, MapSegment};
use super::map::HeightMap;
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

    /// Moves the map toward `at` of `build`'s job, sweeping at most about `visits` cells forward
    /// (`specs/aavx-cnc-3d-preview-panel` criterion 16, Frage 24 A: on a heavy move Play waits for
    /// the map, the map never lags the tool). Where the map stands after it: `at`, or the start
    /// of the first segment the budget did not reach. A move back or one a checkpoint serves
    /// better goes all the way, as [`MapPlay::go_to`].
    pub fn advance(&mut self, build: &MapBuild, at: MapAt, visits: usize) -> MapAt {
        let segments = build.job().segments();
        let forward = self.map.grid() == build.job().grid()
            && (at.segment, at.fraction) >= (self.whole, self.part)
            && at.segment <= segments.len();
        if forward {
            let mut spent = 0;
            let mut end = self.whole;
            // The head's own part sweeps again from its start; count it with the rest.
            while end < at.segment && spent < visits {
                spent += super::sweep::visits_of(&self.map, build.job(), &segments[end]);
                end += 1;
            }
            if spent >= visits && end < at.segment {
                let stop = MapAt {
                    segment: end,
                    fraction: 0.0,
                };
                self.go_to(build, stop);
                return stop;
            }
        }
        self.go_to(build, at);
        self.at()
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::height_map::{MapJob, MapTool, TICK_VISITS, ToolShape};

    fn cut(y: f64) -> MapSegment {
        MapSegment {
            from: WorkPoint::mm(2.0, y, -1.0),
            to: WorkPoint::mm(18.0, y, -1.0),
            rapid: false,
            tool: 0,
            move_index: 0,
            operation: 0,
            drilled: false,
        }
    }

    #[test]
    fn c16_play_waits_for_the_map_on_a_heavy_step_and_never_lags_it() {
        let grid = Grid::for_area(20.0, 20.0);
        let tool = MapTool {
            shape: ToolShape::Flat { r: 1.0 },
            step_down: None,
        };
        let job = MapJob::new(
            grid.clone(),
            vec![tool],
            (0..8).map(|k| cut(2.0 + 2.0 * f64::from(k))).collect(),
        );
        let mut build = MapBuild::new(Arc::new(job));
        while !build.step(TICK_VISITS) {}
        // Each cut visits 72 x 8 cells; a budget under two cuts stops at the third.
        let mut play = MapPlay::new(grid.clone());
        let end = MapAt {
            segment: 8,
            fraction: 0.0,
        };
        let stop = play.advance(&build, end, 1_100);
        assert_eq!(
            stop,
            MapAt {
                segment: 2,
                fraction: 0.0
            }
        );
        assert_eq!(play.at(), stop, "the map stands where Play stands");
        let mut whole = MapPlay::new(grid);
        whole.go_to(&build, stop);
        assert!(play.map().same_cells(whole.map()));
        // A budget that reaches goes all the way; a move back is never cut short.
        assert_eq!(play.advance(&build, end, usize::MAX), end);
        let back = MapAt {
            segment: 1,
            fraction: 0.5,
        };
        assert_eq!(play.advance(&build, back, 1), back);
    }
}
