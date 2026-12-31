//! How the GRBL controller takes the reports of a running jog, the answers to its lines.

use super::{
    CANCEL_LIMIT, Duration, Event, GO_TO_REACHED_MM, GrblController, JOG_CANCEL, Jog, JogAxis,
    LASER_OFF, Owed, Report, stopped_short, texts,
};

impl GrblController {
    /// A status report while jogging: the cancel is repeated while GRBL could still run a line,
    /// and the jog ends at the first `Idle` after its last answer with nothing owed. A state
    /// outside the jog or an early `Idle` ends it at once (S4-C7).
    pub(in crate::grbl) fn jog_report(&mut self, report: &Report, at: Duration) {
        let reports = self.reports;
        let owed = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        let Some(run) = self.jog.as_ref() else {
            return;
        };
        if report.state == "Alarm" {
            return;
        }
        if run.leg_end.is_some() && run.cancelling.is_none() {
            self.path_report(report, at);
            return;
        }
        let later = run.answered_at.is_none_or(|n| reports > n);
        if !matches!(report.state.as_str(), "Jog" | "Idle") {
            self.jog_interrupted(&report.state, at);
            return;
        }
        if report.state == "Idle" && run.cancelling.is_none() && self.stood_short() {
            // A feed hold or a cancel from elsewhere: GRBL 1.1 ends the jog, flushes the lines it
            // had answered and stands Idle; the lines still in its buffer would start it again.
            self.jog_interrupted("Idle", at);
            if self.jog.is_none() {
                return;
            }
        }
        let Some(run) = self.jog.as_ref() else {
            return;
        };
        let stands = report.state == "Idle" && !owed;
        let has_legs = !run.legs.is_empty();
        let (cancelling, holding, answered) = (
            run.cancelling.is_some(),
            run.hold.is_some(),
            run.answered_at.is_some(),
        );
        let fresh = reports > run.asked_before_cancel;
        if cancelling {
            if owed || (report.state == "Jog" && fresh) {
                // GRBL ignores `0x85` outside a jog, so a `$J=` still in its buffer would run.
                self.out.push(JOG_CANCEL);
            } else if stands && later {
                self.finish_jog();
            }
        } else if stands && later && !holding && answered && !has_legs {
            self.finish_jog();
        }
    }

    /// GRBL left the jog by itself (`state`): no further line, the cancel at once, and the job
    /// machine is told now with the cause. In a state that refuses `$J=` (anything but `Idle`,
    /// `Home` and `Run`) the lines left in GRBL's buffer cannot move, so the jog is over; else
    /// the cancel is repeated until GRBL stands with nothing owed.
    pub(in crate::grbl) fn jog_interrupted(&mut self, state: &str, at: Duration) {
        self.start_cancel(at);
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        if !run.told {
            run.told = true;
            let detail = run.failure.take().unwrap_or_else(|| {
                if state == "Idle" {
                    texts::JOG_STOPPED_ELSEWHERE.to_owned()
                } else {
                    format!("Jog stopped: controller state {state}.")
                }
            });
            self.events.push(Event::JogFailed { detail });
        }
        // A state from elsewhere is no cancel that hangs: the stop of G12 does not follow it.
        // After an early `Idle` it stays the backstop for a line GRBL still runs.
        run.escalated |= state != "Idle";
        if !matches!(state, "Idle" | "Home" | "Run") {
            self.jog = None;
        }
    }

    /// Whether GRBL stands short of the relative motion it answered (never a go to point, whose
    /// end is checked against its target): only a stop from outside flushes answered lines.
    pub(super) fn stood_short(&self) -> bool {
        let Some(run) = self.jog.as_ref().filter(|run| run.target.is_none()) else {
            return false;
        };
        run.tally(self.sampled, self.settings.step_length())
            .is_some_and(|tally| stopped_short(&tally))
    }

    pub(in crate::grbl) fn finish_jog(&mut self) {
        let Some(run) = self.jog.take() else {
            return;
        };
        if run.told {
            return;
        }
        // A cancel the connector sent ends the move short on purpose; only a stand it did not
        // ask for is a failure.
        let asked = run.cancelling.is_some();
        let short = !asked
            && run.target.zip(self.position).is_some_and(|(target, at)| {
                libm::hypot(target[0] - at[0], target[1] - at[1]) > GO_TO_REACHED_MM
            });
        let failure = run
            .failure
            .or_else(|| short.then(|| texts::GO_TO_SHORT.to_owned()));
        self.events.push(match failure {
            Some(detail) => Event::JogFailed { detail },
            None => Event::JogEnded,
        });
    }

    /// The cancel that does not settle in `CANCEL_LIMIT` is the stop of G12 (hold, reset, banner).
    pub(in crate::grbl) fn jog_time(&mut self, at: Duration) {
        let late = self.jog.as_mut().is_some_and(|run| {
            let late = !run.escalated
                && run
                    .cancelling
                    .is_some_and(|since| at >= since + CANCEL_LIMIT);
            run.escalated |= late;
            late
        });
        if late {
            self.begin_stop(None, at);
        }
    }

    /// GRBL's answer to a `$J=` line; an error starts the cancel and names itself when it ends.
    pub(in crate::grbl) fn on_jog_answer(&mut self, code: Option<u16>, at: Duration) {
        let reports = self.reports;
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        run.answered_at = Some(reports);
        if let Some(motion) = run.unanswered.pop_front()
            && code.is_none()
        {
            for (sum, d) in run.answered_move.iter_mut().zip(motion) {
                *sum += d;
            }
            run.answered_lines += 1;
        }
        if let Some(code) = code {
            run.failure.get_or_insert_with(|| texts::error_text(code));
            self.start_cancel(at);
        } else {
            self.path_answered(at);
        }
    }

    /// Whether a jog runs or is being cancelled.
    pub(in crate::grbl) fn jogging(&self) -> bool {
        self.jog.is_some()
    }

    /// Writes the go to point's one `line` (an absolute `$J=`) that takes `seconds`, as a jog
    /// GRBL ends at Idle or cancels with `0x85`; false when another motion owns the link or the
    /// line does not fit GRBL's buffer.
    pub(in crate::grbl) fn jog_absolute(
        &mut self,
        line: &str,
        (seconds, target): (f64, [f64; 2]),
        at: Duration,
    ) -> bool {
        if self.jog_blocked() || self.jog.is_some() {
            return false;
        }
        if self.owed_bytes() + LASER_OFF.len() + line.len() > self.rx_size {
            return false;
        }
        self.laser_off_first();
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Jog(line.len()));
        let mut run = Jog::new(true, self.sampled);
        run.busy_until = at + Duration::from_secs_f64(seconds.max(0.0));
        run.target = Some(target);
        self.jog = Some(run);
        true
    }

    /// The jog feed `feed` capped at the slower of `$110` and `$111`, whole, at least 1.
    pub(in crate::grbl) fn capped_both(&self, feed: f64) -> f64 {
        self.capped(JogAxis::X, feed)
            .min(self.capped(JogAxis::Y, feed))
    }
}
