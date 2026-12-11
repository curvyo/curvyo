//! Counts the time a job ran from the state changes the hub sees: it is given the monotonic time
//! of each change and holds no clock of its own.

use std::time::Duration;

use crate::message::State;

/// When the current run began, if one is in progress.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunClock {
    entered: Option<Duration>,
}

fn seconds(span: Duration) -> u64 {
    span.as_secs() + u64::from(span.subsec_millis() >= 500)
}

impl RunClock {
    /// A change of the job state from `before` to `after` at `at`. Returns the seconds a run that
    /// just left `Running` lasted. Only `Running` counts: a pause, a frame, a jog or a homing is
    /// another state, and a job that never ran never entered `Running`.
    pub fn observe(&mut self, before: State, after: State, at: Duration) -> Option<u64> {
        let was = before == State::Running;
        let is = after == State::Running;
        if is && !was {
            self.entered = Some(at);
            None
        } else if was && !is {
            self.entered
                .take()
                .map(|start| seconds(at.saturating_sub(start)))
        } else {
            None
        }
    }

    /// The seconds of a run still in progress up to `at`; the run goes on counting from `at`.
    pub fn checkpoint(&mut self, at: Duration) -> Option<u64> {
        let start = self.entered?;
        self.entered = Some(at);
        Some(seconds(at.saturating_sub(start)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::JobResult;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn every_way_a_run_ends_counts_its_time() {
        let ends = [
            State::Done {
                result: JobResult::Completed,
            },
            State::Done {
                result: JobResult::Stopped,
            },
            State::Done {
                result: JobResult::Failed,
            },
            State::Alarm,
            State::NoController,
        ];
        for end in ends {
            let mut clock = RunClock::default();
            assert_eq!(clock.observe(State::Ready, State::Running, secs(100)), None);
            assert_eq!(clock.observe(State::Running, end, secs(280)), Some(180));
        }
    }

    #[test]
    fn paused_time_is_not_counted() {
        let mut clock = RunClock::default();
        clock.observe(State::Ready, State::Running, secs(0));
        let first = clock.observe(State::Running, State::Paused, secs(120));
        assert_eq!(first, Some(120));
        assert_eq!(
            clock.observe(State::Paused, State::Running, secs(720)),
            None
        );
        let second = clock.observe(
            State::Running,
            State::Done {
                result: JobResult::Completed,
            },
            secs(780),
        );
        assert_eq!(second, Some(60));
    }

    #[test]
    fn frames_jogs_homing_and_an_unstarted_job_count_nothing() {
        let mut clock = RunClock::default();
        for state in [
            State::Framing,
            State::Jogging,
            State::Homing,
            State::Focusing,
        ] {
            assert_eq!(clock.observe(State::Idle, state, secs(0)), None);
            assert_eq!(clock.observe(state, State::Idle, secs(999)), None);
        }
        // Rejected or discarded: Receiving or AwaitingLocalStart back to Idle.
        assert_eq!(
            clock.observe(State::AwaitingLocalStart, State::Idle, secs(50)),
            None
        );
    }

    #[test]
    fn a_checkpoint_adds_the_time_so_far_and_the_run_goes_on() {
        let mut clock = RunClock::default();
        assert_eq!(clock.checkpoint(secs(5)), None);
        clock.observe(State::Ready, State::Running, secs(10));
        assert_eq!(clock.checkpoint(secs(70)), Some(60));
        assert_eq!(
            clock.observe(State::Running, State::Alarm, secs(100)),
            Some(30)
        );
    }

    #[test]
    fn a_run_that_began_before_the_clock_saw_it_counts_nothing() {
        let mut clock = RunClock::default();
        assert_eq!(clock.observe(State::Running, State::Alarm, secs(9)), None);
    }
}
