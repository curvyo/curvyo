//! Counts the time the spindle turned while a job ran (`specs/zxzg-machine-maintenance` MM13): fed
//! with each line the controller acknowledged and the job state changes, at the monotonic times the
//! caller passes in; no clock of its own.

use std::time::Duration;

use crate::gcode_words::{number, strip, words};

/// An `M` code as a whole number (`M03` is 3); `None` for a fraction or no number.
fn m_code(value: &str) -> Option<u32> {
    value.parse().ok()
}
use crate::message::State;

/// The spindle word in force and whether it turns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpindleClock {
    /// `M3` or `M4` is in force (`M5`, `M2` and `M30` end it).
    on: bool,
    /// The last `S` is above 0.
    speed: bool,
    /// The job is `Running` (not paused, not held at a tool change).
    running: bool,
    /// When the spindle began to turn in a running job.
    since: Option<Duration>,
    /// Time turned and not yet handed out.
    counted: Duration,
}

impl SpindleClock {
    fn turning(&self) -> bool {
        self.running && self.on && self.speed
    }

    /// Applies `change` at `at`: a span opens when the spindle starts to turn in a running job
    /// and closes when it stops or the job stops running.
    fn change(&mut self, at: Duration, change: impl FnOnce(&mut Self)) {
        let was = self.turning();
        change(self);
        match (was, self.turning()) {
            (false, true) => self.since = Some(at),
            (true, false) => {
                if let Some(since) = self.since.take() {
                    self.counted += at.saturating_sub(since);
                }
            }
            (true, true) | (false, false) => {}
        }
    }

    /// A line the controller acknowledged at `at`: its spindle word and `S`.
    pub fn line(&mut self, text: &str, at: Duration) {
        let stripped = strip(text);
        let Some(words) = words(&stripped) else {
            return;
        };
        let (mut on, mut speed) = (self.on, self.speed);
        for (letter, value) in words {
            match letter {
                'M' => match m_code(value) {
                    Some(3 | 4) => on = true,
                    Some(2 | 5 | 30) => on = false,
                    _ => {}
                },
                'S' => {
                    if let Some(s) = number(value) {
                        speed = s > 0.0;
                    }
                }
                _ => {}
            }
        }
        self.change(at, |clock| {
            clock.on = on;
            clock.speed = speed;
        });
    }

    /// A change of the job state from `before` to `after` at `at`: only `Running` counts, so a
    /// feed hold and the hold at a tool change (both `Paused`) stop the count while the spindle
    /// may still turn.
    pub fn observe(&mut self, _before: State, after: State, at: Duration) {
        self.change(at, |clock| clock.running = after == State::Running);
    }

    /// The whole seconds turned up to `at`; the rest stays for the next call.
    pub fn take(&mut self, at: Duration) -> u64 {
        if self.turning()
            && let Some(since) = self.since.replace(at)
        {
            self.counted += at.saturating_sub(since);
        }
        let seconds = self.counted.as_secs();
        self.counted -= Duration::from_secs(seconds);
        seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::JobResult;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn running(clock: &mut SpindleClock, at: u64) {
        clock.observe(State::Ready, State::Running, secs(at));
    }

    #[test]
    fn ac31_six_minutes_of_a_turning_spindle_read_360_seconds() {
        let mut clock = SpindleClock::default();
        running(&mut clock, 0);
        clock.line("G21 G90", secs(1));
        clock.line("M3 S12000 (spindle on)", secs(10));
        clock.line("G1 X10 F600", secs(11));
        clock.line("M5", secs(370));
        let done = State::Done {
            result: JobResult::Completed,
        };
        clock.observe(State::Running, done, secs(400));
        assert_eq!(clock.take(secs(400)), 360);
        assert_eq!(clock.take(secs(500)), 0);
    }

    #[test]
    fn ac31_a_pause_and_a_tool_change_hold_are_not_counted_with_the_spindle_on() {
        let mut clock = SpindleClock::default();
        running(&mut clock, 0);
        clock.line("m4 s500", secs(0));
        // A feed hold of ten minutes.
        clock.observe(State::Running, State::Paused, secs(60));
        clock.observe(State::Paused, State::Running, secs(660));
        // The hold at a tool change (`M0`) is `Paused` too.
        clock.observe(State::Running, State::Paused, secs(720));
        clock.observe(State::Paused, State::Running, secs(1_320));
        clock.observe(State::Running, State::Alarm, secs(1_380));
        assert_eq!(clock.take(secs(2_000)), 180);
    }

    #[test]
    fn ac31_s0_or_no_m3_counts_nothing() {
        let mut clock = SpindleClock::default();
        running(&mut clock, 0);
        clock.line("G1 X10 S1000", secs(0));
        clock.line("M3 S0", secs(5));
        clock.line("G1 X20", secs(500));
        assert_eq!(clock.take(secs(600)), 0);
        // S0 then a speed: it turns from that line.
        clock.line("S100", secs(600));
        clock.line("M30", secs(660));
        assert_eq!(clock.take(secs(900)), 60);
    }

    #[test]
    fn ac38_a_checkpoint_hands_out_whole_seconds_and_keeps_the_rest() {
        let mut clock = SpindleClock::default();
        clock.line("M3 S1", Duration::ZERO);
        // Not running yet: a line read before the run counts nothing.
        assert_eq!(clock.take(secs(30)), 0);
        running(&mut clock, 30);
        assert_eq!(clock.take(Duration::from_millis(31_500)), 1);
        assert_eq!(clock.take(secs(32)), 1, "0.5 + 0.5");
    }
}
