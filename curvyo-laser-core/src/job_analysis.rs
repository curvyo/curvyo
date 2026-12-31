//! The numbers of a segment list: counts, lengths, the segment-length histogram, feeds, scan
//! lines, strokes and the time estimates (`specs/0174` J1, criteria 1 to 4).

// µm and mm values here stay far below 2^52; report numbers are never fed back into a job.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::collections::BTreeMap;

use crate::job_analysis_lines::{ScanNumbers, scan_numbers};
use crate::job_input::PointUm;
use crate::job_motion::{Limits, Stroke, constant_seconds, planned_seconds};
use crate::machine_profile::FeedRate;

/// One straight move of the head in machine µm, as the analysis reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// Where the head was.
    pub from: PointUm,
    /// Where it goes.
    pub to: PointUm,
    /// Laser on.
    pub burning: bool,
    /// A rapid: it runs at the rapid rate, not at `feed`.
    pub rapid: bool,
    /// The programmed feed in force.
    pub feed: FeedRate,
    /// The head comes to rest before it.
    pub stop: bool,
}

impl Segment {
    /// The length in mm.
    #[must_use]
    pub fn length_mm(&self) -> f64 {
        let (dx, dy) = (self.to.x - self.from.x, self.to.y - self.from.y);
        ((dx as f64) * (dx as f64) + (dy as f64) * (dy as f64)).sqrt() / 1000.0
    }
}

/// A kind of input line the reader did not take, with how many times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotRead {
    /// The word that made it unreadable.
    pub word: String,
    /// How many lines.
    pub lines: usize,
    /// The first of them, 1-based.
    pub first_line: usize,
}

/// The upper edges of the histogram bins in mm; the last bin is open.
pub const BIN_EDGES_MM: [f64; 5] = [0.05, 0.1, 0.5, 1.0, 5.0];

/// A count of moves and their length.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tally {
    /// The moves.
    pub moves: usize,
    /// Their total length in mm.
    pub mm: f64,
}

impl Tally {
    fn add(&mut self, mm: f64) {
        self.moves += 1;
        self.mm += mm;
    }
}

/// Everything the report says.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Every XY move.
    pub all: Tally,
    /// Laser on.
    pub burning: Tally,
    /// Rapid moves.
    pub rapids: Tally,
    /// Feed moves with the laser off (overscan leads and joined gaps).
    pub leads: Tally,
    /// Moves per histogram bin of the burning moves.
    pub histogram: [usize; 6],
    /// Feed moves per programmed feed, with how many of them burn.
    pub feeds: Vec<(u32, Tally, usize)>,
    /// The scan lines, `None` when no burn runs along an axis.
    pub scan: Option<ScanNumbers>,
    /// Maximal runs of one direction: the rest-to-rest strokes of the planner.
    pub strokes: usize,
    /// Z moves in the file (stops).
    pub z_moves: usize,
    /// The seconds at constant feed.
    pub constant_s: f64,
    /// The seconds under the machine's acceleration.
    pub planned_s: f64,
    /// What the reader did not take.
    pub not_read: Vec<NotRead>,
    /// The limits the estimates used.
    pub limits: Limits,
}

/// The highest programmed feed of the feed moves, the default rapid of `curvyoctl analyse`.
#[must_use]
pub fn highest_feed(segments: &[Segment]) -> FeedRate {
    segments
        .iter()
        .filter(|s| !s.rapid)
        .map(|s| s.feed)
        .max_by_key(|f| f.get())
        .unwrap_or(FeedRate::DEFAULT)
}

fn bin(mm: f64) -> usize {
    BIN_EDGES_MM.iter().take_while(|&&edge| mm >= edge).count()
}

/// Whether `b` continues in the direction of `a` (exact integer arithmetic).
fn same_direction(a: &Segment, b: &Segment) -> bool {
    let (ax, ay) = (i128::from(a.to.x - a.from.x), i128::from(a.to.y - a.from.y));
    let (bx, by) = (i128::from(b.to.x - b.from.x), i128::from(b.to.y - b.from.y));
    ax * by == ay * bx && ax * bx + ay * by > 0
}

fn strokes_of(segments: &[Segment]) -> usize {
    let mut count = 0;
    let mut last: Option<&Segment> = None;
    for s in segments.iter().filter(|s| s.from != s.to) {
        if last.is_none_or(|p| s.stop || !same_direction(p, s)) {
            count += 1;
        }
        last = Some(s);
    }
    count
}

/// The numbers of `segments` under `limits`.
#[must_use]
pub fn analyse(
    segments: &[Segment],
    z_moves: usize,
    not_read: Vec<NotRead>,
    limits: Limits,
) -> Analysis {
    let mut a = Analysis {
        all: Tally::default(),
        burning: Tally::default(),
        rapids: Tally::default(),
        leads: Tally::default(),
        histogram: [0; 6],
        feeds: Vec::new(),
        scan: scan_numbers(segments, &limits),
        strokes: strokes_of(segments),
        z_moves,
        constant_s: 0.0,
        planned_s: 0.0,
        not_read,
        limits,
    };
    let mut feeds: BTreeMap<u32, (Tally, usize)> = BTreeMap::new();
    for s in segments {
        let mm = s.length_mm();
        a.all.add(mm);
        if s.burning {
            a.burning.add(mm);
            a.histogram[bin(mm)] += 1;
        } else if s.rapid {
            a.rapids.add(mm);
        } else {
            a.leads.add(mm);
        }
        if !s.rapid {
            let entry = feeds.entry(s.feed.get()).or_default();
            entry.0.add(mm);
            entry.1 += usize::from(s.burning);
        }
    }
    a.feeds = feeds.into_iter().map(|(f, (t, b))| (f, t, b)).collect();
    let strokes: Vec<Stroke> = segments
        .iter()
        .map(|s| Stroke {
            from: s.from,
            to: s.to,
            rapid: s.rapid,
            feed: s.feed,
            stop: s.stop,
        })
        .collect();
    a.constant_s = constant_seconds(&strokes, &limits);
    a.planned_s = planned_seconds(&strokes, &limits);
    a
}
