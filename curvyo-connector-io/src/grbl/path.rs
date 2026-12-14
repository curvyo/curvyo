//! A path of legs in machine coordinates as `$J=` lines (`specs/3q0n` S4c-C7 to C9, C11, ADR sznq
//! decision 4): written in order on the jog's own run, so the cancel (`0x85`), the dead man and
//! the end check of a jog hold for it unchanged.

use std::fmt::Write as _;
use std::time::Duration;

use curvyo_connector_core::{Event, JogAxis, Leg};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::jog::Jog;
use crate::grbl::texts;

/// The sentence of a path that cannot start because the head's place is not known.
const NO_POSITION: &str = "The head's position is not known yet.";

impl GrblController {
    /// `ControllerCommand::MovePath`: the legs become `$J=G90 G53 G21 ...` lines, as many at a
    /// time as GRBL's buffer holds, the laser guaranteed off first.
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

    /// Writes the next legs of the running path while the receive buffer has room; each answer
    /// calls it again.
    pub(super) fn pump_path(&mut self, at: Duration) {
        loop {
            let Some(run) = self.jog.as_ref().filter(|r| r.cancelling_is_none()) else {
                return;
            };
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
            run.unanswered.push_back(motion);
            run.planned = Some(target);
            run.busy_until = run.busy_until.max(at) + Duration::from_secs_f64(length * 60.0 / feed);
        }
    }
}
