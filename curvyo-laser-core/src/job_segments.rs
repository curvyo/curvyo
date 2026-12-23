//! The job's moves as the straight segments the analysis reads (`specs/0174` J1, adapter 2): the
//! numbers of a built job without writing its text.

use crate::job_analysis::Segment;
use crate::job_moves::{Job, MoveKind};
use crate::machine_profile::FeedRate;
use crate::operation_settings::Role;

/// The segments of `job` in machine µm; a raster sweep is not read (its runs live in
/// [`Job::sweeps`]).
#[must_use]
pub fn segments_of_job(job: &Job) -> Vec<Segment> {
    let mut at = job.machine_point(job.home);
    let mut stop = false;
    let mut out = Vec::with_capacity(job.moves.len());
    for m in &job.moves {
        let to = job.machine_point(m.to);
        let feed_of = |role: Role| {
            job.blocks
                .get(m.block)
                .map_or(job.machine.max_feed, |b| b.of(role).feed)
        };
        let (burning, rapid, feed) = match m.kind {
            MoveKind::Burn { role, .. } => (true, false, feed_of(role)),
            MoveKind::Mark => (true, false, feed_of(Role::Main)),
            MoveKind::RunOut(role) => (false, false, feed_of(role)),
            MoveKind::Travel => (false, true, job.machine.max_feed),
            MoveKind::Z(_) => {
                stop = true;
                continue;
            }
            MoveKind::Sweep { .. } => continue,
        };
        out.push(Segment {
            from: at,
            to,
            burning,
            rapid,
            feed: FeedRate::new(u64::from(feed.get())).unwrap_or(FeedRate::DEFAULT),
            stop: std::mem::take(&mut stop),
        });
        at = to;
    }
    out
}
