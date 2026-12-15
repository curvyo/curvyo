//! The jog lines the GRBL controller writes: steps, holds, the cancel, the laser guard.

use super::{
    ControllerCommand, Duration, EDGE, Event, GrblController, HOLD_AHEAD, HOLD_SLICE, Held,
    JOG_CANCEL, Jog, JogAxis, JogDirection, LASER_OFF, Millimetres, Owed, TravelBox, clamp,
};

impl GrblController {
    /// The jog commands of the job machine; events that follow at once are queued.
    pub(in crate::grbl) fn jog_command(&mut self, command: &ControllerCommand, at: Duration) {
        match *command {
            ControllerCommand::Jog {
                axis,
                direction,
                distance,
                feed,
                homed,
            } => self.jog_step(axis, direction, distance.0, (feed.0, homed), at),
            ControllerCommand::JogHold {
                axis,
                direction,
                feed,
                homed,
            } => self.jog_hold(axis, direction, (feed.0, homed), at),
            ControllerCommand::JogCancel => self.jog_cancel(at),
            _ => {}
        }
    }

    /// Whether another motion or a stop owns the link, so no jog may be written.
    pub(in crate::grbl) fn jog_blocked(&self) -> bool {
        self.stream_owns_link()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.alarmed
            || self.pulsing()
            || self.write.is_some()
    }

    pub(in crate::grbl) fn capped(&self, axis: JogAxis, feed: f64) -> f64 {
        let cap = self.settings.max_rate(axis).unwrap_or(f64::INFINITY);
        feed.min(cap).round().max(1.0)
    }

    pub(super) fn jog_step(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        distance: f64,
        (feed, homed): (f64, bool),
        at: Duration,
    ) {
        if self.jog_blocked() {
            self.events.push(Event::JogEnded);
            return;
        }
        let feed = self.capped(axis, feed);
        let start = self.sampled;
        let run = self.jog.get_or_insert_with(|| Jog::new(homed, start));
        if run.cancelling.is_some() {
            // The machine takes no press while its own cancel runs, so this one came after a
            // jog the controller ended itself: nothing moves.
            self.events.push(Event::JogEnded);
            return;
        }
        run.homed = homed;
        let written = self.write_jog(axis, direction, distance, feed, at);
        if !written && self.nothing_to_wait_for() {
            self.jog = None;
            self.events.push(Event::JogEnded);
        }
    }

    pub(super) fn jog_hold(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        (feed, homed): (f64, bool),
        at: Duration,
    ) {
        if self.jog_blocked() || self.jog.is_some() {
            self.events.push(Event::JogEnded);
            return;
        }
        let feed = self.capped(axis, feed);
        let mut run = Jog::new(homed, self.sampled);
        run.hold = Some(Held {
            axis,
            direction,
            feed,
        });
        self.jog = Some(run);
        self.pump_hold(at);
    }

    /// No line is owed and none ran: the jog has nothing left to end.
    pub(super) fn nothing_to_wait_for(&self) -> bool {
        let owed = self.owed.iter().any(|o| matches!(o, Owed::Jog(_)));
        self.jog
            .as_ref()
            .is_some_and(|j| j.hold.is_none() && j.answered_at.is_none() && !owed)
    }

    pub(super) fn jog_cancel(&mut self, at: Duration) {
        match self.jog.as_ref() {
            None => self.events.push(Event::JogEnded),
            Some(run) if run.cancelling.is_none() => self.start_cancel(at),
            Some(_) => {}
        }
    }

    /// Sends the cancel once: no further line, and the reports asked for before it are noted.
    pub(in crate::grbl) fn start_cancel(&mut self, at: Duration) {
        let asked =
            self.reports + u64::from(self.last_poll.is_some_and(|poll| poll >= self.last_report));
        let Some(run) = self.jog.as_mut() else {
            return;
        };
        run.hold = None;
        run.legs.clear();
        if run.cancelling.is_none() {
            run.cancelling = Some(at);
            run.asked_before_cancel = asked;
            self.out.push(JOG_CANCEL);
        }
    }

    /// The travel box of the controller, when `$130` and `$131` are known: `[-travel, 0]`, or
    /// `[0, travel]` on an axis `$23` homes towards its positive end and that sat at 0 after
    /// homing (a build that forces the origin).
    pub(in crate::grbl) fn travel_box(&self) -> Option<TravelBox> {
        let travel = self.settings.travel()?;
        let mask = self.settings.homing_dir_mask();
        let positive = [0, 1].map(|i| {
            mask & (1 << i) != 0 && self.home_mpos.is_some_and(|home| home[i].abs() <= EDGE)
        });
        let within = TravelBox::new(travel, positive);
        Some(
            self.settings
                .travel_z()
                .map_or(within, |z| within.with_z(z)),
        )
    }

    /// The size of the travel along `axis` (`$130` to `$132`), when it is known.
    pub(super) fn travel_size(&self, axis: JogAxis) -> Option<f64> {
        match axis {
            JogAxis::X => self.settings.travel().map(|t| t[0]),
            JogAxis::Y => self.settings.travel().map(|t| t[1]),
            JogAxis::Z => self.settings.travel_z(),
        }
    }

    /// The laser guarantee: `M5` and `M9` go out before the first motion line unless they were
    /// the last spindle words the connector wrote (`specs/0118` criterion 9).
    pub(in crate::grbl) fn laser_off_first(&mut self) {
        if !self.spindle_off {
            self.out.extend_from_slice(LASER_OFF);
            self.owed.extend([Owed::Line(3), Owed::Line(3)]);
            self.spindle_off = true;
        }
    }

    /// Writes one `$J=` line for `distance` mm along `axis`, clamped to the travel when homed;
    /// false when nothing was written (at the edge, or no room in GRBL's buffer).
    pub(super) fn write_jog(
        &mut self,
        axis: JogAxis,
        direction: JogDirection,
        distance: f64,
        feed: f64,
        at: Duration,
    ) -> bool {
        let Some(run) = self.jog.as_ref() else {
            return false;
        };
        let base = run.planned.or(self.mpos);
        let delta = direction.sign() * distance;
        let allowed = match (run.homed, base, self.travel_box()) {
            (true, Some(base), Some(within)) => {
                clamp(base, axis, Millimetres(delta), &within).map(|m| m.0)
            }
            // Not homed: the position is not tied to the travel, so only the size of the move
            // is held to it; GRBL's soft limits (`error:15`) decide the rest (ADR 3yy1 4).
            _ => Some(
                self.travel_size(axis)
                    .map_or(delta, |size| delta.clamp(-size, size)),
            ),
        };
        // The motion is counted as written: three decimals.
        let Some(delta) = allowed.map(|d| (d * 1000.0).round() / 1000.0) else {
            return false;
        };
        let line = format!("$J=G91 G21 {}{delta:.3} F{feed:.0}\n", axis.letter());
        if self.owed_bytes() + LASER_OFF.len() + line.len() > self.rx_size {
            return false;
        }
        self.laser_off_first();
        self.note_moved();
        // A report asked for right before the line shows the machine as the line meets it: a jog
        // a stop from outside ended stands short of the answered motion there (S4-C7).
        self.out.push(b'?');
        self.last_poll = Some(at);
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Jog(line.len()));
        let seconds = delta.abs() / (feed / 60.0);
        if let Some(run) = self.jog.as_mut() {
            let mut motion = [0.0; 3];
            motion[axis.index()] = delta;
            run.unanswered.push_back(motion);
            run.planned = base.map(|mut p| {
                p[axis.index()] += delta;
                p
            });
            run.busy_until = run.busy_until.max(at) + Duration::from_secs_f64(seconds);
        }
        true
    }

    /// A hold writes increments of a tenth of a second while less than `HOLD_AHEAD` is queued:
    /// at its start and then only right after a status report was read, so a GRBL that ended the
    /// jog by itself is seen standing before a new line could start it again (S4-C7).
    pub(in crate::grbl) fn pump_hold(&mut self, at: Duration) {
        loop {
            let Some(run) = self.jog.as_ref() else {
                return;
            };
            let (Some(held), None) = (run.hold, run.cancelling) else {
                return;
            };
            if run.busy_until > at + HOLD_AHEAD.saturating_sub(HOLD_SLICE) {
                return;
            }
            let increment = held.feed * HOLD_SLICE.as_secs_f64() / 60.0;
            if !self.write_jog(held.axis, held.direction, increment, held.feed, at) {
                return;
            }
        }
    }

    /// Whether a hold runs: the status is asked for every `HOLD_SLICE`.
    pub(in crate::grbl) fn holding(&self) -> bool {
        self.jog
            .as_ref()
            .is_some_and(|run| run.hold.is_some() && run.cancelling.is_none())
    }
}
