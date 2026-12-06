//! The scan lines of a segment list: where each sits across the scan axis, how far it drifts,
//! how often the head reverses inside it and how many program lines per second it asks for
//! (`specs/0174` J1, criterion 3).

// µm and mm values here stay far below 2^52; report numbers are never fed back into a job.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::job_analysis::Segment;
use crate::job_motion::Limits;

/// Rows closer than this across the scan axis are one position (criterion 3: 0.005 mm).
pub const TOLERANCE_UM: i64 = 5;
/// A segment is part of a scan line when it runs along the axis within 0.1 rad.
const SLOPE: f64 = 0.1;

/// The numbers of the scan lines of a segment list.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanNumbers {
    /// Whether the lines run along X (their position is a Y) or along Y.
    pub along_x: bool,
    /// How many lines.
    pub lines: usize,
    /// How many different positions across (exact µm).
    pub distinct_positions: usize,
    /// How many positions after merging those within 0.005 mm.
    pub merged_positions: usize,
    /// The lines whose across delta inside the line exceeds 0.005 mm.
    pub drifting_lines: usize,
    /// The largest across delta inside one line in µm.
    pub largest_delta_um: i64,
    /// The pitch the positions agree on in µm, with how many gaps agree.
    pub pitch: Option<(i64, usize)>,
    /// The lines off the pitch grid that starts at the first line.
    pub off_pitch: usize,
    /// Reversals of the head along the axis inside lines.
    pub reversals: usize,
    /// Every line in file order (criterion 3).
    pub rows: Vec<ScanRow>,
    /// Program lines per second the feed asks for, per line: the median and the 95th percentile.
    pub line_rate: Option<(f64, f64)>,
}

/// One scan line: where it starts and ends across the scan axis and how far it drifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanRow {
    /// The across coordinate at its start in µm.
    pub start_um: i64,
    /// The across coordinate at its end in µm.
    pub end_um: i64,
    /// The largest across delta inside the line in µm.
    pub delta_um: i64,
}

struct Line {
    start: i64,
    end: i64,
    low: i64,
    high: i64,
    moves: usize,
    seconds: f64,
}

/// The most frequent value of `values` with how many fall within `tol` of it (greedy clusters
/// from the smallest); ties go to the smaller value.
fn modal(values: &mut [i64], tol: i64) -> Option<(i64, usize)> {
    values.sort_unstable();
    let mut best: Option<(i64, usize)> = None;
    let mut i = 0;
    while i < values.len() {
        let rep = values[i];
        let mut j = i;
        while j < values.len() && values[j] - rep <= tol {
            j += 1;
        }
        if best.is_none_or(|(_, n)| j - i > n) {
            best = Some((rep, j - i));
        }
        i = j;
    }
    best
}

fn percentile(sorted: &[f64], share: f64) -> f64 {
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// The scan numbers of `segments`, `None` when no burn runs along X or Y within 0.1 rad.
#[must_use]
pub fn scan_numbers(segments: &[Segment], limits: &Limits) -> Option<ScanNumbers> {
    let (mut x_len, mut y_len) = (0.0, 0.0);
    for s in segments.iter().filter(|s| s.burning) {
        x_len += ((s.to.x - s.from.x) as f64).abs();
        y_len += ((s.to.y - s.from.y) as f64).abs();
    }
    if x_len <= 0.0 && y_len <= 0.0 {
        return None;
    }
    let along_x = x_len >= y_len;
    let split = |s: &Segment| {
        let (dx, dy) = (s.to.x - s.from.x, s.to.y - s.from.y);
        if along_x { (dx, dy) } else { (dy, dx) }
    };
    let across_of = |p: crate::job_input::PointUm| if along_x { p.y } else { p.x };
    let mut lines: Vec<Line> = Vec::new();
    let mut open: Option<(Line, bool, i64)> = None;
    let mut reversals = 0;
    for s in segments {
        let (along, across) = split(s);
        if along == 0 && across == 0 {
            continue;
        }
        let inside = along != 0 && (across.abs() as f64) <= SLOPE * (along.abs() as f64);
        if !inside {
            if let Some((line, true, _)) = open.take() {
                lines.push(line);
            }
            continue;
        }
        let end = across_of(s.to);
        let seconds = {
            let speed = if s.rapid {
                f64::from(limits.rapid_x.get().min(limits.rapid_y.get()))
            } else {
                f64::from(s.feed.get())
            };
            s.length_mm() / speed * 60.0
        };
        if let Some((line, burns, last)) = open.as_mut() {
            if *last != 0 && (*last > 0) != (along > 0) {
                reversals += 1;
            }
            *last = along;
            *burns |= s.burning;
            line.end = end;
            line.low = line.low.min(end);
            line.high = line.high.max(end);
            line.moves += 1;
            line.seconds += seconds;
        } else {
            let start = across_of(s.from);
            open = Some((
                Line {
                    start,
                    end,
                    low: start.min(end),
                    high: start.max(end),
                    moves: 1,
                    seconds,
                },
                s.burning,
                along,
            ));
        }
    }
    if let Some((line, true, _)) = open {
        lines.push(line);
    }
    Some(summarise(along_x, &lines, reversals))
}

fn summarise(along_x: bool, lines: &[Line], reversals: usize) -> ScanNumbers {
    let mut positions: Vec<i64> = lines.iter().map(|l| l.start).collect();
    positions.sort_unstable();
    positions.dedup();
    let distinct_positions = positions.len();
    let mut merged: Vec<i64> = Vec::new();
    for p in positions {
        if merged.last().is_none_or(|&m| p - m > TOLERANCE_UM) {
            merged.push(p);
        }
    }
    // The pitch is read in file order: consecutive lines of one object step by it, while the
    // sorted positions of several objects interleave.
    let mut gaps: Vec<i64> = lines
        .windows(2)
        .map(|w| (w[1].start - w[0].start).abs())
        .filter(|&d| d > TOLERANCE_UM)
        .collect();
    let pitch = modal(&mut gaps, TOLERANCE_UM);
    let first = lines.first().map_or(0, |l| l.start);
    let off_pitch = pitch.map_or(0, |(p, _)| {
        lines
            .iter()
            .filter(|l| {
                let r = (l.start - first).rem_euclid(p);
                r.min(p - r) > TOLERANCE_UM
            })
            .count()
    });
    let mut rates: Vec<f64> = lines
        .iter()
        .filter(|l| l.seconds > 0.0)
        .map(|l| l.moves as f64 / l.seconds)
        .collect();
    rates.sort_by(f64::total_cmp);
    ScanNumbers {
        along_x,
        lines: lines.len(),
        distinct_positions,
        merged_positions: merged.len(),
        drifting_lines: lines
            .iter()
            .filter(|l| l.high - l.low > TOLERANCE_UM)
            .count(),
        largest_delta_um: lines.iter().map(|l| l.high - l.low).max().unwrap_or(0),
        pitch,
        off_pitch,
        reversals,
        rows: lines
            .iter()
            .map(|l| ScanRow {
                start_um: l.start,
                end_um: l.end,
                delta_um: l.high - l.low,
            })
            .collect(),
        line_rate: (!rates.is_empty()).then(|| (percentile(&rates, 0.5), percentile(&rates, 0.95))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_analysis::Segment;
    use crate::job_input::PointUm;
    use crate::machine_profile::{Acceleration, FeedRate};

    /// One move of a hand-built row: (x, y) in mm, burning or not, rapid or not.
    fn mv(from: (f64, f64), to: (f64, f64), burning: bool, rapid: bool) -> Segment {
        let um = |p: (f64, f64)| {
            PointUm::new((p.0 * 1000.0).round() as i64, (p.1 * 1000.0).round() as i64)
        };
        Segment {
            from: um(from),
            to: um(to),
            burning,
            rapid,
            feed: FeedRate::new(1000).unwrap(),
            stop: false,
        }
    }

    fn numbers(segments: &[Segment]) -> ScanNumbers {
        let limits = Limits::uniform(Acceleration::DEFAULT, FeedRate::DEFAULT);
        scan_numbers(segments, &limits).unwrap()
    }

    use crate::job_motion::Limits;

    /// Criterion 3: a burn, its lead-out, a rapid back and a lead-in are two reversals in one line.
    #[test]
    fn a_gap_inside_a_row_reverses_the_head_twice() {
        let y = 1.0;
        let n = numbers(&[
            mv((0.0, y), (2.0, y), true, false),
            mv((2.0, y), (3.0, y), false, false),
            mv((3.0, y), (2.5, y), false, true),
            mv((2.5, y), (3.5, y), false, false),
            mv((3.5, y), (5.0, y), true, false),
        ]);
        assert_eq!((n.lines, n.reversals), (1, 2));
        assert!(n.along_x);
    }

    #[test]
    fn rows_on_a_grid_agree_on_the_pitch_and_a_stray_row_is_off_it() {
        let mut rows = Vec::new();
        for (i, y) in [0.0, 0.1, 0.2, 0.3, 0.437].iter().enumerate() {
            let (a, b) = if i % 2 == 0 { (0.0, 5.0) } else { (5.0, 0.0) };
            if i > 0 {
                // The step to the next row: along the axis it has no run, so it ends the line.
                rows.push(mv((a, y - 0.1), (a, *y), false, true));
            }
            rows.push(mv((a, *y), (b, *y), true, false));
        }
        let n = numbers(&rows);
        assert_eq!(n.lines, 5);
        assert_eq!(n.pitch.map(|p| p.0), Some(100));
        assert_eq!(n.off_pitch, 1);
        assert_eq!(n.drifting_lines, 0);
    }
}
