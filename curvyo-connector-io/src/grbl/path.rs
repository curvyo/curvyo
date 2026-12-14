//! A path of legs in machine coordinates as `$J=` lines (`specs/3q0n` S4c-C7 to C9, C11, S4b-C9,
//! ADR sznq decision 4), written on the jog's own run so the cancel (`0x85`) and the dead man hold
//! for it unchanged. One leg is in GRBL's buffer at a time: GRBL 1.1 answers a feed hold or a
//! door during a jog by flushing the jog it runs and taking the next `$J=` line it holds, so a
//! second leg in the buffer would run on unseen. The next leg is written only after a report,
//! read after the last leg's `ok`, shows the head standing at that leg's end (`leg_check`); any
//! other report ends the path with the cancel and no further line.

use std::fmt::Write as _;
use std::time::Duration;

use curvyo_connector_core::{Event, JogAxis, JogTally, Leg, LegCheck, Millimetres, leg_check};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::jog::Jog;
use crate::grbl::reply::Report;
use crate::grbl::texts;

/// The sentence of a path that cannot start because the head's place is not known.
const NO_POSITION: &str = "The head's position is not known yet.";

impl GrblController {
    /// `ControllerCommand::MovePath`: the legs become `$J=G90 G53 G21 ...` lines, one at a time,
    /// the laser guaranteed off first.
    pub(super) fn move_path_command(&mut self, legs: &[Leg], homed: bool, at: Duration) {
        if self.jog_blocked() || self.jog.is_some() {
            self.events.push(Event::JogEnded);
            return;
        }
        let Some(from) = self.mpos else {
            self.events.push(Event::JogFailed {
                detail: NO_POSITION.to_owned(),
            });
            return;
        };
        let mut run = Jog::new(homed, self.sampled);
        run.planned = Some(from);
        run.legs = legs.iter().copied().collect();
        self.jog = Some(run);
        self.pump_path(at);
        let nothing_written = self
            .jog
            .as_ref()
            .is_some_and(|j| j.unanswered.is_empty() && j.legs.len() == legs.len());
        if nothing_written {
            self.jog = None;
            self.events.push(Event::JogFailed {
                detail: texts::PATH_NO_ROOM.to_owned(),
            });
        }
    }

    /// The feed of `leg` capped at the slowest maximum rate of the axes it moves.
    fn leg_feed(&self, leg: &Leg) -> f64 {
        [
            (leg.x, JogAxis::X),
            (leg.y, JogAxis::Y),
            (leg.z, JogAxis::Z),
        ]
        .into_iter()
        .filter(|(value, _)| value.is_some())
        .map(|(_, axis)| self.capped(axis, leg.feed.0))
        .fold(leg.feed.0.round().max(1.0), f64::min)
    }

    /// Writes the next leg of the running path when GRBL holds none of it.
    pub(super) fn pump_path(&mut self, at: Duration) {
        let in_buffer = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        let Some(run) = self.jog.as_ref().filter(|r| r.cancelling_is_none()) else {
            return;
        };
        if in_buffer || !run.unanswered.is_empty() {
            return;
        }
        let (Some(leg), Some(from)) = (run.legs.front().copied(), run.planned) else {
            return;
        };
        let target = leg.target(from);
        let feed = self.leg_feed(&leg);
        let mut line = String::from("$J=G90 G53 G21");
        for (letter, value, moves) in [
            ('X', target[0], leg.x.is_some()),
            ('Y', target[1], leg.y.is_some()),
            ('Z', target[2], leg.z.is_some()),
        ] {
            if moves {
                let _ = write!(line, " {letter}{value:.3}");
            }
        }
        let _ = writeln!(line, " F{feed:.0}");
        if self.owed_bytes() + 6 + line.len() > self.rx_size {
            return;
        }
        self.laser_off_first();
        self.note_moved();
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Jog(line.len()));
        let motion = [0, 1, 2].map(|i| target[i] - from[i]);
        let length = motion.iter().map(|d| d * d).sum::<f64>().sqrt();
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        run.legs.pop_front();
        run.leg_end = Some((target, [leg.x, leg.y, leg.z].map(|v| v.is_some())));
        run.unanswered.push_back(motion);
        run.planned = Some(target);
        run.busy_until = run.busy_until.max(at) + Duration::from_secs_f64(length * 60.0 / feed);
    }

    /// Whether a path runs: the status is asked for as often as during a hold.
    pub(super) fn pathing(&self) -> bool {
        self.jog
            .as_ref()
            .is_some_and(|run| run.leg_end.is_some() && run.cancelling_is_none())
    }

    /// GRBL answered a leg `ok`: a report is asked for at once, and only a report read after
    /// this answer may let the next leg out.
    pub(super) fn path_answered(&mut self, at: Duration) {
        if self.pathing() {
            self.out.push(b'?');
            self.last_poll = Some(at);
        }
    }

    /// The last written leg's end against the reported machine position, on the axes it moves:
    /// the targets are absolute, so the head stands at them whatever it stood at before.
    fn leg_tally(&self) -> Option<JogTally> {
        let (target, axes) = self.jog.as_ref()?.leg_end?;
        let now = self.mpos?;
        let on = |p: [f64; 3]| [0, 1, 2].map(|i| Millimetres(if axes[i] { p[i] } else { 0.0 }));
        Some(JogTally {
            answered: on(target),
            moved: on(now),
            step: self.settings.step_length().map(|s| s.map(Millimetres)),
            lines: 1,
        })
    }

    /// A status report while a path runs and no cancel was sent: the next leg, the end of the
    /// path, nothing yet, or the end of the path at once with the cancel and the cause.
    pub(super) fn path_report(&mut self, report: &Report, at: Duration) {
        let reports = self.reports;
        let in_buffer = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        let Some(run) = self.jog.as_ref() else {
            return;
        };
        let answered = !in_buffer && run.unanswered.is_empty() && run.answered_before(reports);
        let Some(tally) = self.leg_tally() else {
            // No position to compare with: only a state outside the jog decides.
            if !matches!(report.state.as_str(), "Jog" | "Idle") {
                self.jog_interrupted(&report.state, at);
            }
            return;
        };
        let more = !run.legs.is_empty();
        match leg_check(&report.state, &tally, answered) {
            LegCheck::Wait => {}
            LegCheck::Reached if more => self.pump_path(at),
            LegCheck::Reached => self.finish_jog(),
            LegCheck::Ended => self.jog_interrupted(&report.state, at),
        }
    }
}
