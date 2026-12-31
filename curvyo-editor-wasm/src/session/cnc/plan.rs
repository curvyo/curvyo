//! The planner's time of a CNC job read from its moves (`specs/0161-cnc-output` criterion 18,
//! `adrs.md` CN5): the virtual GRBL's planner runs each cut between two travels, and each
//! travel, from rest to rest at the micrometre the G-code writes; a cut's plan is held by its
//! steps relative to where it starts, so an unchanged or only moved item is not planned again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use curvyo_cnc_core::{CncJob, Move, MoveKind};
use curvyo_connector_core::virtual_grbl::{GrblSettings, arc_segments, block, durations};

/// One move of a cut relative to the end of the move before, in written µm: its kind (with an
/// arc's sense), the three steps, its feed's bits and an arc's centre from its start.
type Step = (u8, i64, i64, i64, u64, i64, i64);

/// The cuts' plans as last read: per cut's steps, when each step ends from the cut's start, and
/// the last job's cuts by where they lie.
#[derive(Debug, Default)]
pub(in crate::session) struct HeldPlans {
    held: RefCell<Held>,
    #[cfg(test)]
    planned: std::cell::Cell<usize>,
}

/// Where a cut lies: the head before it, its first move's written point and how many moves it has.
type CutKey = ([i64; 3], [i64; 3], usize);

/// What [`HeldPlans`] keeps between two jobs.
#[derive(Debug, Default)]
struct Held {
    /// The machine the plans are for.
    settings: Option<GrblSettings>,
    /// The plans by a cut's steps, so a moved cut keeps its plan.
    plans: Plans,
    /// The last job planned.
    job: Option<Arc<CncJob>>,
    /// Its cuts by where they lie: the first move's index and the plan.
    cuts: HashMap<CutKey, (usize, Arc<[f64]>), std::hash::BuildHasherDefault<StepHasher>>,
}

/// `m`'s end on the micrometre grid the G-code writes (three decimals).
fn written(m: &Move) -> [i64; 3] {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: work coordinates in µm are far below 2^53
    let um = |v: f64| (v * 1000.0).round() as i64;
    [um(m.to.x()), um(m.to.y()), um(m.to.z())]
}

fn mm(p: [i64; 3]) -> [f64; 3] {
    #[allow(clippy::cast_precision_loss)]
    // exact: work coordinates in µm are far below 2^53
    p.map(|v| v as f64 / 1000.0)
}

/// An arc's centre less its written start `from`, in written µm (the `I J` of the G-code).
fn centre_from(m: &Move, from: [i64; 3]) -> Option<[i64; 2]> {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: work coordinates in µm are far below 2^53
    let um = |v: f64| (v * 1000.0).round() as i64;
    m.arc
        .map(|arc| [um(arc.centre.x()) - from[0], um(arc.centre.y()) - from[1]])
}

/// When each of `moves` ends, run from rest at `from` to rest at the last; an arc as GRBL's
/// chords within `$12` (criterion 89).
fn plan(from: [i64; 3], moves: &[Move], settings: &GrblSettings) -> Vec<f64> {
    let mut at = mm(from);
    let mut at_um = from;
    let mut blocks = Vec::with_capacity(moves.len());
    let mut owner = Vec::with_capacity(moves.len());
    for (index, m) in moves.iter().enumerate() {
        let to_um = written(m);
        let to = mm(to_um);
        let feed = m.feed.map_or(0.0, curvyo_cnc_core::FeedMmMin::get);
        let points = match (centre_from(m, at_um), m.arc) {
            (Some(ij), Some(arc)) => {
                let [i, j, _] = mm([ij[0], ij[1], 0]);
                let tolerance = settings.arc_tolerance();
                arc_segments(at, to, [i, j], libm::hypot(i, j), arc.clockwise, tolerance)
            }
            _ => vec![to],
        };
        for p in points {
            if let Some(b) = block(at, p, m.kind == MoveKind::Rapid, feed, settings) {
                blocks.push(b);
                owner.push(index);
            }
            at = p;
        }
        at = to;
        at_um = to_um;
    }
    let mut ends = vec![0.0; moves.len()];
    let mut clock = 0.0;
    for (&index, (t, _)) in owner.iter().zip(durations(&blocks, 0.0, settings)) {
        clock += t;
        ends[index] = clock;
    }
    let mut last = 0.0_f64;
    for end in &mut ends {
        last = last.max(*end);
        *end = last;
    }
    ends
}

/// A quick hash of a cut's steps (the multiply and rotate of `FxHash`): the steps are machine
/// numbers, not input an attacker chooses.
#[derive(Debug, Default, Clone, Copy)]
pub(in crate::session) struct StepHasher(u64);

impl std::hash::Hasher for StepHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_i64(&mut self, n: i64) {
        self.write_u64(n.cast_unsigned());
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

/// The held plans by a cut's steps.
type Plans = HashMap<Box<[Step]>, Arc<[f64]>, std::hash::BuildHasherDefault<StepHasher>>;

/// Whether a move of `kind` from `at` to `to` is a travel: a rapid that moves in X or Y.
fn travel(kind: MoveKind, at: [i64; 3], to: [i64; 3]) -> bool {
    kind == MoveKind::Rapid && (to[0] != at[0] || to[1] != at[1])
}

impl HeldPlans {
    /// The planner's time of `job` on a machine of `settings` in seconds, and when each of its
    /// moves ends: every travel and every cut between two travels from rest to rest, a cut whose
    /// steps were planned last time keeping its plan.
    pub(in crate::session) fn time(
        &self,
        job: &Arc<CncJob>,
        settings: &GrblSettings,
    ) -> (f64, Arc<[f64]>) {
        let mut held = self.held.borrow_mut();
        if held.settings.as_ref() != Some(settings) {
            *held = Held {
                settings: Some(settings.clone()),
                ..Held::default()
            };
        }
        let mut old = std::mem::take(&mut held.plans);
        let old_job = held.job.take();
        let old_cuts = std::mem::take(&mut held.cuts);
        let mut kept =
            Plans::with_capacity_and_hasher(old.len(), std::hash::BuildHasherDefault::default());
        let mut cuts = HashMap::with_capacity_and_hasher(
            old_cuts.len(),
            std::hash::BuildHasherDefault::default(),
        );
        let moves = &job.moves;
        let mut move_end = Vec::with_capacity(moves.len());
        let mut clock = 0.0;
        let mut at = [0_i64; 3];
        let mut steps: Vec<Step> = Vec::new();
        let mut index = 0;
        while index < moves.len() {
            let first = written(&moves[index]);
            if travel(moves[index].kind, at, first) {
                let t = block(mm(at), mm(first), true, 0.0, settings)
                    .map_or(0.0, |b| durations(&[b], 0.0, settings)[0].0);
                clock += t;
                move_end.push(clock);
                at = first;
                index += 1;
                continue;
            }
            // The cut runs to the next travel: only a rapid can be one.
            let (start, from) = (index, at);
            index += 1;
            while index < moves.len()
                && !(moves[index].kind == MoveKind::Rapid
                    && travel(
                        MoveKind::Rapid,
                        written(&moves[index - 1]),
                        written(&moves[index]),
                    ))
            {
                index += 1;
            }
            let cut = &moves[start..index];
            let key = (from, first, cut.len());
            // The same moves from the same head as last time: the plan is the held one, without
            // reading its steps (`specs/0161-cnc-output` criterion 32 (c)).
            let same = old_cuts.get(&key).filter(|(held_at, _)| {
                old_job
                    .as_ref()
                    .and_then(|j| j.moves.get(*held_at..*held_at + cut.len()))
                    == Some(cut)
            });
            let ends = if let Some((_, ends)) = same {
                Arc::clone(ends)
            } else {
                steps.clear();
                let mut was = from;
                for m in cut {
                    let to = written(m);
                    let ij = centre_from(m, was).unwrap_or([0, 0]);
                    let sense = m.arc.map_or(0, |a| 1 + u8::from(a.clockwise));
                    steps.push((
                        m.kind as u8 | sense << 4,
                        to[0] - was[0],
                        to[1] - was[1],
                        to[2] - was[2],
                        m.feed.map_or(0, |f| f.get().to_bits()),
                        ij[0],
                        ij[1],
                    ));
                    was = to;
                }
                if let Some(ends) = kept.get(steps.as_slice()) {
                    Arc::clone(ends)
                } else {
                    let ends = old.remove(steps.as_slice()).unwrap_or_else(|| {
                        #[cfg(test)]
                        self.planned.set(self.planned.get() + 1);
                        plan(from, cut, settings).into()
                    });
                    kept.insert(steps.as_slice().into(), Arc::clone(&ends));
                    ends
                }
            };
            move_end.extend(ends.iter().map(|t| clock + t));
            clock += ends.last().copied().unwrap_or(0.0);
            cuts.insert(key, (start, ends));
            at = written(&moves[index - 1]);
        }
        held.plans = kept;
        held.cuts = cuts;
        held.job = Some(Arc::clone(job));
        (clock, move_end.into())
    }

    /// How many cuts were planned since the last call.
    #[cfg(test)]
    pub(in crate::session) fn planned_for_tests(&self) -> usize {
        self.planned.replace(0)
    }
}

#[cfg(test)]
mod tests {
    use curvyo_cnc_core::{FeedMmMin, WorkPoint};
    use curvyo_connector_core::virtual_grbl::plan_time;

    use super::*;

    fn line(kind: MoveKind, x: f64, y: f64, z: f64) -> Move {
        Move {
            kind,
            to: WorkPoint::mm(x, y, z),
            feed: (kind != MoveKind::Rapid).then(|| FeedMmMin::new(600.0).unwrap()),
            operation: 0,
            pass: 1,
            arc: None,
        }
    }

    /// A square cut at `(x, y)`, entered from safe height and left there.
    fn square(x: f64, y: f64) -> Vec<Move> {
        vec![
            line(MoveKind::Rapid, x, y, 5.0),
            line(MoveKind::Plunge, x, y, -1.0),
            line(MoveKind::Cut, x + 30.000_4, y, -1.0),
            line(MoveKind::Cut, x + 30.0, y + 20.0, -1.0),
            line(MoveKind::Cut, x, y + 20.0, -1.0),
            line(MoveKind::Cut, x, y, -1.0),
            line(MoveKind::Rapid, x, y, 5.0),
        ]
    }

    #[test]
    fn a_cut_takes_the_time_of_its_g_code_and_a_moved_one_is_not_planned_again() {
        let s = GrblSettings::default();
        let held = HeldPlans::default();
        let mut moves = vec![line(MoveKind::Rapid, 0.0, 0.0, 5.0)];
        moves.extend(square(10.0, 10.0));
        let job = Arc::new(CncJob {
            moves: moves.clone(),
            reports: Vec::new(),
            runs: Vec::new(),
            drills: Vec::new(),
            speeds: Vec::new(),
            marks: None,
        });
        let (total, ends) = held.time(&job, &s);
        // The travel and the cut each from rest to rest, as G-code with a dwell between.
        let gcode = "G0Z5\nG4P0\nG0X10Y10\nG4P0\nG1Z-1F600\nX40\nY30\nX10\nY10\nG0Z5\n";
        let text = plan_time(gcode, &s);
        assert!((total - text.total.get()).abs() < 1e-9, "{total}");
        let lines = [0, 2, 4, 5, 6, 7, 8, 9];
        for (end, &line) in ends.iter().zip(&lines) {
            assert!((end - text.line_end[line].get()).abs() < 1e-9);
        }
        assert_eq!(
            held.planned_for_tests(),
            2,
            "the lift to safe height and the cut"
        );
        moves.extend(square(70.0, 15.0));
        let job = Arc::new(CncJob {
            moves,
            reports: Vec::new(),
            runs: Vec::new(),
            drills: Vec::new(),
            speeds: Vec::new(),
            marks: None,
        });
        let (both, _) = held.time(&job, &s);
        assert_eq!(
            held.planned_for_tests(),
            0,
            "the moved cut takes the held plan"
        );
        assert!(both > total);
    }
}
