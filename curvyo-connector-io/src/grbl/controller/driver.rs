//! The `Controller` trait of the GRBL controller: info, commands, advance and the addon hooks.

use super::{
    Advance, Controller, ControllerCommand, ControllerInfo, Duration, Event, Gated, GrblController,
    Job, LOST, ProbeAsk, Stop, Stream,
};

impl Controller for GrblController {
    fn info(&self) -> Option<ControllerInfo> {
        self.info.clone()
    }

    fn loops_frames(&self) -> bool {
        true
    }

    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        if self.closed || self.identify.is_some() {
            return Vec::new();
        }
        self.now = at;
        if let Some(stream) = self.stream.as_mut() {
            stream.tick(at);
        }
        match command {
            ControllerCommand::Start { .. } => self.start(job, at),
            ControllerCommand::StartAt {
                from_line,
                entry,
                target,
                homed,
                ..
            } => {
                let start = crate::grbl::restart::StartAt {
                    from_line: *from_line,
                    entry,
                    target: *target,
                    homed: *homed,
                };
                self.start_at(job, &start);
            }
            ControllerCommand::Pause => self.pause(at),
            ControllerCommand::Resume => self.resume(),
            ControllerCommand::ResumePlanned { to_safe_z } => {
                if !self.resume_planned(*to_safe_z) {
                    self.resume();
                }
            }
            ControllerCommand::ChangeRanges(ranges) => self.change_ranges(ranges),
            ControllerCommand::ChangeLine(line) => self.change_line(line),
            ControllerCommand::ChangeOffsets => self.change_offsets(),
            ControllerCommand::ChangeReplay { first, safe_z, .. } => {
                let _ = self.change_replay(*first, *safe_z);
            }
            ControllerCommand::Stop => self.begin_stop(None, at),
            ControllerCommand::Unlock => self.unlock(),
            ControllerCommand::Home => self.home(),
            ControllerCommand::Frame { homed, looped, .. } => self.frame(job, *homed, *looped, at),
            ControllerCommand::FrameLap { .. } => self.frame_lap(job),
            ControllerCommand::Jog { .. }
            | ControllerCommand::JogHold { .. }
            | ControllerCommand::JogCancel => self.jog_command(command, at),
            ControllerCommand::SetZero { axes } => self.zero_command(*axes),
            ControllerCommand::SetPin { line } => self.set_pin(line),
            ControllerCommand::ReadPoints => self.read_points_command(),
            ControllerCommand::SetPoint { key, how } => self.set_point_command(*key, *how),
            ControllerCommand::MovePath { legs, homed } => self.move_path_command(legs, *homed, at),
            ControllerCommand::GoTo { target, feed } => self.go_to(*target, feed.0, at),
            ControllerCommand::Pulse { power, length } => self.gate(
                Gated::Pulse {
                    power: *power,
                    length: *length,
                },
                at,
            ),
            ControllerCommand::Probe {
                axis,
                direction,
                travel,
                feed,
            } => self.gate(
                Gated::Probe(ProbeAsk {
                    axis: *axis,
                    direction: *direction,
                    travel: *travel,
                    feed: feed.0,
                }),
                at,
            ),
            ControllerCommand::Fire { s, dwell_ms } => self.gate(
                Gated::Fire {
                    s: *s,
                    dwell_ms: *dwell_ms,
                },
                at,
            ),
            ControllerCommand::ReadSettings => self.read_settings(),
            ControllerCommand::WriteSettings { rows, .. } => self.write_settings(rows),
        }
        std::mem::take(&mut self.events)
    }

    fn advance(&mut self, read: &[u8], at: Duration) -> Advance {
        if self.closed {
            return Advance::default();
        }
        self.now = at;
        let lines = self.lines.push(read);
        self.during_homing(at);
        let answered = lines.iter().any(|l| l.starts_with('<'));
        if self.stale(at) && !answered {
            // Judged before anything else is read, so no status of a stale link goes out. During
            // the stop's reset it ends as the unconfirmed stop it is.
            if self.stop.as_ref().is_some_and(Stop::confirms) {
                self.unconfirmed();
            } else {
                self.give_up(LOST.to_owned(), true);
            }
            return self.take();
        }
        if let Some(stream) = self.stream.as_mut() {
            stream.tick(at);
        }
        for line in &lines {
            if self.closed {
                break;
            }
            self.on_line(line, at);
        }
        if !self.closed && self.homing_capped(at) {
            // Judged after the step's input is read: an `ok` in the same step wins (HC5).
            return self.take();
        }
        if !self.closed {
            self.on_time(at);
        }
        let owed = self.owed_bytes();
        if !self.closed
            && self.stop.is_none()
            && let Some(stream) = self.stream.as_mut()
        {
            let before = stream.answered();
            stream.fill(owed, &mut self.out);
            self.relative |= stream.take_sent_relative();
            if stream.answered() != before {
                let (line, elapsed_ms) = (stream.answered(), stream.elapsed_ms());
                self.events.push(Event::Progress { line, elapsed_ms });
            }
            if stream.drained() && stream.finished_at_report.is_none() {
                stream.finished_at_report = Some(self.reports);
            }
        }
        self.note_lap();
        self.note_pins();
        if !self.closed {
            self.note_homing(at);
            self.note_arrival();
        }
        self.take()
    }

    fn pins(&self) -> Vec<(u32, u8)> {
        self.pin_track.values()
    }

    fn set_locked_points(&mut self, keys: Vec<curvyo_connector_core::PointKey>) {
        self.locked_points = keys;
    }

    fn set_addons(&mut self, ids: Vec<String>) {
        self.addon_ids = ids;
        if self.addon_ids.is_empty()
            && let Some(stream) = self.stream.as_mut()
        {
            stream.skip_addons();
        }
    }

    fn addon_wait(&self) -> Option<crate::grbl::stream::AddonWait> {
        self.stream.as_ref().and_then(Stream::addon_wait)
    }

    fn addon_passed(&mut self) {
        let owed = self.owed_bytes();
        if let Some(stream) = self.stream.as_mut() {
            stream.addon_passed();
            stream.fill(owed, &mut self.out);
            self.relative |= stream.take_sent_relative();
        }
        self.note_pins();
    }
}
