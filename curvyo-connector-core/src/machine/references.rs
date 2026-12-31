//! `SetJobReference`: the head's place becomes reference point 1 or 2 of the job Start would start
//! next (`specs/x0k2-continue-job` criterion 27, adrs X15).

use uuid::Uuid;

use super::workpiece::PointSource;
use super::{ErrorCode, ListLog, Machine, Output, Peer, State};
use crate::admin::Role;
use crate::job_list::{HandPoints, Item};
use crate::millimetres::Millimetres;
use crate::turn::MIN_SPREAD;

/// The cause when the job is no longer one that has not run.
pub(super) const STARTED: &str = "The job has started";

/// The cause while the head is on its way.
const MOVING: &str = "Machine is moving";

impl Machine {
    /// `SetJobReference { job_id, index }` from an owner: the head's machine X and Y, as the
    /// controller reported them, are stored for the entry. The held job in `Ready` and a waiting
    /// job take it; any other state of the job, or of the machine, is a refusal in words.
    pub(super) fn set_job_reference(
        &mut self,
        job_id: Uuid,
        index: u8,
        peer: &Peer,
        out: &mut Output,
    ) {
        if peer.role == Role::Member {
            Self::error(
                out,
                ErrorCode::OwnerRequired,
                "Only an owner may set a point.",
            );
            return;
        }
        let Some(slot) = usize::from(index).checked_sub(1).filter(|i| *i < 2) else {
            Self::error(out, ErrorCode::Malformed, "A job has reference 1 and 2");
            return;
        };
        let (name, points) = match self.unstarted(job_id) {
            Ok(found) => found,
            Err((code, cause)) => return Self::error(out, code, cause),
        };
        if !matches!(self.state, State::Idle | State::Ready | State::Done { .. }) {
            Self::error(out, ErrorCode::WrongState, MOVING);
            return;
        }
        // A hand point is a machine place: only a homed machine has one that stays (a machine that
        // cannot home drops its hand points at every break instead, see `Machine::broke`).
        if !self.homed && !self.no_home() {
            Self::error(out, ErrorCode::WrongState, "Not homed");
            return;
        }
        let Some(at) = self.mpos.map(|m| [m[0], m[1]]) else {
            Self::error(out, ErrorCode::WrongState, "No position from the machine");
            return;
        };
        if let Some(other) = too_close(points, slot, at) {
            Self::error(
                out,
                ErrorCode::WrongState,
                &format!("Too close to reference {other}"),
            );
            return;
        }
        let stored = match self.held.as_mut().filter(|h| h.job.job_id == job_id) {
            Some(h) if self.state == State::Ready => {
                h.references[slot] = Some(at);
                true
            }
            _ => self.list.set_reference(job_id, slot, at),
        };
        if !stored {
            Self::error(out, ErrorCode::WrongState, STARTED);
            return;
        }
        let wco = self.wco.map_or([0.0; 2], |w| [w[0].0, w[1].0]);
        out.list_log.push(ListLog::JobReference {
            job_id,
            name,
            index,
            machine: at,
            work: [Millimetres(at[0].0 - wco[0]), Millimetres(at[1].0 - wco[1])],
            by: peer.name.clone(),
        });
        self.refresh_list(out);
    }
}

impl Machine {
    /// The name and hand points of the job `job_id` while it has not run: the held job in `Ready`
    /// or a waiting, never interrupted one. Any other state of the job is the refusal.
    fn unstarted(&self, job_id: Uuid) -> Result<(String, HandPoints), (ErrorCode, &'static str)> {
        let held = self.held.as_ref().filter(|h| h.job.job_id == job_id);
        match (held, self.list.get(job_id)) {
            (Some(h), _) if self.state == State::Ready => Ok((h.job.name.clone(), h.references)),
            (None, Some(w)) if w.entry.interrupted_at.is_none() => {
                Ok((w.entry.name.clone(), w.entry.references))
            }
            (Some(_), _) | (None, Some(_)) => Err((ErrorCode::WrongState, STARTED)),
            (None, None) => Err((ErrorCode::UnknownJob, "No job with this id.")),
        }
    }

    /// The position of the controller means something else from now on (a reset, an alarm, a
    /// connect, a loss): the count of breaks goes up, and on a machine that cannot home the hand
    /// points of the jobs that have not started are dropped, for they were set in a frame that is
    /// gone. Slice 6 review, architect must 2.
    pub(super) fn broke(&mut self) {
        self.breaks = self.breaks.wrapping_add(1);
        if self.no_home() {
            self.drop_hand_points();
        }
    }

    /// Clears the hand points of the waiting jobs that never ran and of the held job in `Ready`.
    pub(super) fn drop_hand_points(&mut self) {
        self.list.clear_hand_points();
        if self.state == State::Ready
            && let Some(held) = self.held.as_mut()
        {
            held.references = [None, None];
        }
    }

    /// The two reference points of the interrupted `item` for a continue at `line`, machine X and Y
    /// (`specs/x0k2-continue-job` criterion 38, adrs X14). A pair the operator set by hand counts
    /// first. Otherwise the centres of the marks the job made count, where the job map names them
    /// and `line` lies after the last of them: a stop before that may have left the second cross
    /// half burned; then a single hand point is dropped (X15). With no marks to use, a point a hand
    /// set alone is kept as it is, with the other one empty. The source says which it is.
    pub(super) fn entry_references(&self, item: &Item, line: u32) -> (HandPoints, PointSource) {
        let hand = item.entry.references;
        if hand.iter().all(Option::is_some) {
            return (hand, PointSource::Hand);
        }
        let made = self.job_maps.get(&item.entry.job_id).and_then(|map| {
            let (points, [_, last]) = (map.references?, map.marks?);
            (line > last).then_some(points)
        });
        let run = item.entry.run_offset.or_else(|| {
            let stored = item.entry.stop.as_ref()?.work_offset?;
            Some([stored[0], stored[1]])
        });
        match (made, run) {
            (Some(points), Some(run)) => (
                points.map(|p| {
                    Some([
                        Millimetres(p[0].0 + run[0].0),
                        Millimetres(p[1].0 + run[1].0),
                    ])
                }),
                PointSource::Marks,
            ),
            _ => (hand, PointSource::Hand),
        }
    }
}

/// The number of the other point when `at` lies within [`MIN_SPREAD`] of it.
fn too_close(points: HandPoints, slot: usize, at: [Millimetres; 2]) -> Option<usize> {
    let other = 1 - slot;
    let o = points[other]?;
    (libm::hypot(at[0].0 - o[0].0, at[1].0 - o[1].0) < MIN_SPREAD).then_some(other + 1)
}
