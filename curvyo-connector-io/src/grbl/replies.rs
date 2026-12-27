//! How `GrblController` reads GRBL's replies once identified: status reports (position, state
//! words, hold, alarm, completion), answers to lines, alarms and banners.

use std::time::Duration;

use curvyo_connector_core::{Event, Millimetres};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::identify::RESET;
use crate::grbl::jog::JOG_CANCEL;
use crate::grbl::reply::Report;
use crate::grbl::stream::Hold;
use crate::grbl::texts;

/// GRBL 1.1's real-time Toggle Spindle Stop, accepted only in a completed hold (addendum C7).
pub const SPINDLE_STOP: u8 = 0x9E;
/// The tolerance below which a position counts as unchanged, in millimetres.
const SAME_POSITION_MM: f64 = 1e-6;

/// GRBL's alarm when the probe is closed before the probing move.
const PROBE_NOT_OPEN: u16 = 4;
/// GRBL's alarm when the probe did not touch within its travel.
const PROBE_NO_CONTACT: u16 = 5;
/// GRBL's alarm for a reset while moving.
const RESET_WHILE_MOVING: u16 = 3;

/// GRBL 1.1's `Bf:` count may be one low when its ring buffer has wrapped, so one byte more than
/// the connector has in flight is no foreign answer.
const BF_SLACK: usize = 1;

/// The states of GRBL that map to the job machine's own states (G4).
const OWN_STATES: [&str; 5] = ["Idle", "Run", "Hold", "Alarm", "Jog"];

impl GrblController {
    fn alarm_words(&self) -> String {
        match self.alarm_code {
            Some(code) => texts::alarm_text(code),
            None if self.locked => texts::LOCKED_NOT_HOMED.to_owned(),
            None => texts::LOCKED.to_owned(),
        }
    }

    /// The machine position and the work offset, told to the job machine when they changed.
    fn update_machine_position(&mut self, report: &Report) {
        if let Some(wco) = report.wco {
            self.wco = wco.map(|v| self.settings.to_mm(v));
            self.wco_seen = true;
        }
        let machine = match (report.mpos, report.wpos) {
            (Some(m), _) => Some(m.map(|v| self.settings.to_mm(v))),
            (None, Some(w)) if self.wco_seen => {
                let w = w.map(|v| self.settings.to_mm(v));
                Some([w[0] + self.wco[0], w[1] + self.wco[1], w[2] + self.wco[2]])
            }
            _ => None,
        };
        self.mpos = machine;
        if let Some(m) = machine.filter(|_| self.home_pending) {
            self.home_pending = false;
            self.home_mpos = Some([m[0], m[1]]);
        }
        let told = (machine, self.wco_seen.then_some(self.wco));
        let near = |a: Option<[f64; 3]>, b: Option<[f64; 3]>| match (a, b) {
            (Some(a), Some(b)) => a
                .iter()
                .zip(b)
                .all(|(x, y)| (x - y).abs() <= SAME_POSITION_MM),
            (a, b) => a.is_none() == b.is_none(),
        };
        if machine.is_some() && !(near(told.0, self.told.0) && near(told.1, self.told.1)) {
            self.told = told;
            self.events.push(Event::MachinePosition {
                machine: machine.map(|m| m.map(Millimetres)),
                offset: told.1.map(|o| o.map(Millimetres)),
            });
        }
        let travel = self.travel_box();
        if travel != self.told_travel {
            self.told_travel = travel;
            self.events.push(Event::Travel(travel));
        }
    }

    fn update_position(&mut self, report: &Report) {
        self.update_machine_position(report);
        self.sampled = report
            .mpos
            .or(report.wpos)
            .map(|p| p.map(|v| self.settings.to_mm(v)));
        let work = match (report.wpos, report.mpos) {
            (Some(w), _) => Some(w.map(|v| self.settings.to_mm(v))),
            (None, Some(m)) => {
                let m = m.map(|v| self.settings.to_mm(v));
                Some([m[0] - self.wco[0], m[1] - self.wco[1], m[2] - self.wco[2]])
            }
            (None, None) => None,
        };
        let Some(work) = work else {
            return;
        };
        let changed = self.position.is_none_or(|old| {
            old.iter()
                .zip(work.iter())
                .any(|(a, b)| (a - b).abs() > SAME_POSITION_MM)
        });
        if changed {
            self.position = Some(work);
            self.events.push(Event::Position(work.map(Millimetres)));
        }
    }

    fn update_word(&mut self, report: &Report) {
        let word = (!OWN_STATES.contains(&report.state.as_str())).then(|| report.state.clone());
        if word != self.word {
            if let Some(w) = &word {
                self.notices.push(format!("Controller state: {w}"));
            }
            self.word.clone_from(&word);
            self.events.push(Event::ControllerWord(word));
        }
    }

    /// A status report.
    pub(super) fn on_report(&mut self, report: &Report, at: Duration) {
        self.last_report = at;
        self.reports += 1;
        self.state.clone_from(&report.state);
        self.pins.clone_from(&report.pins);
        self.report_laser_on = report.spindle_report() == Some(true);
        self.update_position(report);
        self.update_word(report);
        if report.state != "Alarm" {
            self.parked = false;
        }
        self.restore_when_parked();
        if self.change_planned {
            self.events.push(Event::ChangeReport {
                spindle_on: report.spindle_report(),
                probe_pin: Some(report.probe_closed()),
            });
        }
        if report.state == "Alarm" && !self.alarmed && !self.parked {
            self.raise_alarm();
        } else if report.state == "Idle" && self.alarmed {
            self.alarmed = false;
            self.alarm_code = None;
            self.locked = false;
            self.events.push(Event::AlarmCleared);
            self.notices.push("Alarm cleared".to_owned());
        }
        self.pins_off_after_alarm(&report.state);
        self.fresh_report(at);
        if let Some(stop) = self.stop.as_mut() {
            stop.on_report(report, at, &mut self.out);
            return;
        }
        self.pulse_report(&report.state, at);
        self.probe_report(&report.state, at);
        if self.stop.is_some() {
            return;
        }
        if self.buffer_disagrees(report) {
            // GRBL holds more than the connector sent and was not answered for: an `ok` it
            // did not ask for was taken as a line's answer (G28's second guard).
            self.begin_stop(Some(texts::UNEXPECTED_ANSWER.to_owned()), at);
            return;
        }
        self.on_job_report(report);
        self.change_report(report);
        self.jog_report(report, at);
        self.pump_hold(at);
    }

    /// Whether `Bf:` shows more bytes in GRBL's receive buffer than the job's lines in flight
    /// plus the owed `M5`, `M9` and `$X`. Every byte GRBL holds was written before the report
    /// was read, and an answer read before it freed its line, so the count can only be lower.
    fn buffer_disagrees(&self, report: &Report) -> bool {
        let (Some(free), Some(stream)) = (report.rx_free, self.stream.as_ref()) else {
            return false;
        };
        let held = self.rx_size.saturating_sub(free);
        held > stream.in_flight() + self.owed_bytes() + BF_SLACK
    }

    fn on_job_report(&mut self, report: &Report) {
        let laser_off = self.settings.laser_mode() == Some(false);
        let reports = self.reports;
        let Some(stream) = self.stream.as_mut() else {
            return;
        };
        match stream.hold {
            Hold::Running | Hold::Requested(_) if report.hold_complete() => {
                // Asked for or not (a hold button on the machine): the laser must be off. With
                // `$32=0` GRBL leaves the spindle on in a hold, and a build without
                // `DISABLE_LASER_DURING_HOLD` does with `$32=1`, which `A:` shows: the connector
                // stops it. Never when GRBL turned it off itself: the toggle would turn it on.
                let stop = laser_off || report.spindle_on();
                if stop {
                    self.out.push(SPINDLE_STOP);
                }
                stream.hold = Hold::Held {
                    spindle_stopped: stop,
                };
                self.events.push(Event::Held);
            }
            Hold::Held {
                spindle_stopped: false,
            } if report.spindle_on() => {
                // `A:` comes now and then, not in every report: the first that shows it on.
                self.out.push(SPINDLE_STOP);
                stream.hold = Hold::Held {
                    spindle_stopped: true,
                };
            }
            Hold::Running if report.state == "Tool" => {
                // grblHAL's tool change at the job's `M6`: it waits for a cycle start, which the
                // maker's Resume sends. The job machine shows the same hold as at an `M0`.
                let words = stream.begin_tool_hold();
                self.events.push(Event::ToolHeld { words });
            }
            Hold::Resuming if report.state == "Run" || report.state == "Idle" => {
                stream.hold = Hold::Running;
                self.events.push(Event::Resumed);
            }
            _ => {}
        }
        if stream.at_change() {
            return;
        }
        let complete = stream.hold == Hold::Running
            && stream.all_answered()
            && report.state == "Idle"
            && stream.finished_at_report.is_some_and(|r| reports > r);
        if !complete || !self.length_cleared(reports) || !self.pins_cleared(reports) {
            return;
        }
        if let Some(stream) = self.stream.take() {
            let elapsed_ms = stream.elapsed_ms();
            self.pin_track.ending = false;
            // an off word the controller refused is the cause of the job's final status
            self.events.push(match self.pin_track.take_failure() {
                Some(detail) => Event::JobFailedWith { elapsed_ms, detail },
                None => Event::JobFinished { elapsed_ms },
            });
        }
    }

    /// Whether no tool length the connector set outlives the job: when one is set, `G49` goes
    /// out and the job ends only after its answer and a later report (S7-C6, ADR 5r7c).
    fn length_cleared(&mut self, reports: u64) -> bool {
        if self.tool_length {
            self.write_g49();
            if let Some(stream) = self.stream.as_mut() {
                stream.finished_at_report = Some(reports);
            }
            return false;
        }
        !self.clearing_length || self.owed.is_empty()
    }

    /// `ok` (`code` `None`) or `error:<code>`.
    pub(super) fn on_answer(&mut self, code: Option<u16>, at: Duration) {
        if let Some(owed) = self.owed.pop_front() {
            match owed {
                Owed::Home => self.on_home_answer(code),
                Owed::Jog(_) => self.on_jog_answer(code, at),
                Owed::Pulse { last, .. } => self.on_pulse_answer(code, last, at),
                Owed::Probe { g90, .. } => self.on_probe_answer(code, g90),
                Owed::Settings => {
                    self.on_read_answer(code);
                    self.on_settings_answer(code, at);
                }
                Owed::SettingLine(_) => self.on_write_line_answer(code),
                Owed::Points(_) => self.on_points_answer(code),
                Owed::Offsets => self.offsets_pending = false,
                Owed::Unlock => {
                    if code.is_none() {
                        self.restore_absolute();
                    }
                }
                Owed::Absolute => self.on_absolute_answer(code),
                Owed::Pin { set, hand, .. } => self.on_pin_answer(set, hand, code),
                Owed::Line(_) => {}
            }
            return;
        }
        let stopping = self.stop.is_some();
        let reports = self.reports;
        let Some(stream) = self.stream.as_mut() else {
            return;
        };
        let was_homing = stream.homing();
        let was_change = stream.change_in_flight();
        let Some(job_line) = stream.answer() else {
            if !stopping {
                // A foreign answer would let the count overflow GRBL's buffer (G28).
                self.begin_stop(Some(texts::UNEXPECTED_ANSWER.to_owned()), at);
            }
            return;
        };
        let pin = stream.take_answered_pin();
        if code.is_none() && stream.answered_absolute() {
            // The job's own `G90` was taken: the relative mode a probe left is over.
            self.relative = false;
        }
        if code.is_none() && !stopping && stream.send_deferred_hold() {
            // The `$H` is done and GRBL idle: the pause taken while it homed holds now, before
            // `fill` can send a further line (`specs/0133` P4).
            self.out.push(crate::grbl::stop::HOLD);
        }
        let (line, elapsed_ms) = (stream.answered(), stream.elapsed_ms());
        if stream.drained() {
            stream.finished_at_report = Some(reports);
        }
        self.on_job_pin(pin, code);
        self.events.push(Event::Progress { line, elapsed_ms });
        if was_homing && code.is_none() {
            // The job's own `$H` ended: the controller is homed (`specs/0118` J5).
            self.home_pending = true;
            self.events.push(Event::Homed);
        }
        if let Some(code) = code.filter(|_| !stopping) {
            if self.measuring_line() {
                // A measuring line of a tool change failed: the job stays held (S7-C9).
                self.park_probe(texts::failed_at(job_line, &texts::error_text(code)));
                return;
            }
            let detail = texts::failed_at(job_line, &texts::error_text(code));
            if was_change {
                self.end_refused_change(detail);
                return;
            }
            self.begin_stop(Some(detail), at);
        }
    }

    /// The controller refused a tool change's line (`error:20` without a changer): it was the
    /// only line in flight, so nothing moved with the wrong tool and no hold or reset is
    /// needed, which keeps the position and the homing. The spindle is commanded off and the
    /// job ends with the controller's words (S9-C8).
    fn end_refused_change(&mut self, detail: String) {
        self.spindle_off = true;
        self.out.extend_from_slice(b"M5\n");
        self.owed.push_back(Owed::Line(3));
        let elapsed_ms = self.stream.take().map_or(0, |s| s.elapsed_ms());
        self.end_with_pins(
            vec![Event::JobFailedWith { elapsed_ms, detail }],
            elapsed_ms,
        );
    }

    /// `ALARM:<n>`: the first alarm's number stands, except that a homing alarm while the Home
    /// command's `$H` is in flight supersedes the power-up lock (`specs/0118` M4).
    pub(super) fn on_alarm_line(&mut self, code: u16) {
        self.probe_alarmed(code);
        let homing = self.home_in_flight();
        if homing {
            self.home_alarmed = true;
        }
        if self.alarmed && !homing {
            return;
        }
        if matches!(code, PROBE_NO_CONTACT | PROBE_NOT_OPEN) && self.measuring_line() {
            // The probe did not touch or was closed at the start: the stream stays held at its
            // measuring lines, GRBL is unlocked, and the guide offers Retry (S7-C9).
            self.park_probe(texts::alarm_text(code));
            return;
        }
        self.alarm_code = Some(code);
        self.end_settings(texts::READ_ALARM);
        self.end_points(texts::POINTS_ALARM);
        if code == RESET_WHILE_MOVING
            && self.stop.is_none()
            && let Some(stream) = self.stream.take()
        {
            // Alarm 3 comes only from a reset while moving: one nobody here asked for (the
            // machine's reset button, G29). Its banner follows.
            self.events.push(Event::JobFailedWith {
                elapsed_ms: stream.elapsed_ms(),
                detail: texts::reset_at(stream.answered()),
            });
            self.expect_banner = true;
        }
        self.raise_alarm();
    }

    fn raise_alarm(&mut self) {
        self.alarmed = true;
        // no off word in an alarm: the job's end goes out as it is, the pins follow at Idle
        self.release_pin_end();
        if self.stream.is_some() {
            self.owe_pins_after_alarm();
        }
        self.probe_ended_by_alarm();
        if self.stop.is_some() {
            self.deferred_alarm = true;
            return;
        }
        if self.jog.take().is_some() {
            // GRBL takes no `$J=` in an alarm; the cancel is for a line it may still hold.
            self.out.push(JOG_CANCEL);
        }
        self.fire_ended_by_loss();
        let _waiting = self.recheck.take();
        if self.stream.take().is_some() {
            // Every unsent line is discarded; the reset switches the spindle off (G13).
            self.out.push(RESET);
            self.expect_banner = true;
        }
        let text = self.alarm_words();
        self.events.push(Event::Alarm { text });
    }

    /// A banner: the stop's reset, the reset after an alarm, or a reset nobody here asked for.
    pub(super) fn on_banner(&mut self) {
        self.release_pin_end();
        // a reset leaves nothing known of the pins; the off words of a stop follow it
        self.pin_track.forget_values();
        self.pin_track.ending = false;
        self.owed.clear();
        // A reset puts GRBL's parser back into `G90`.
        self.relative = false;
        // A reset clears GRBL's tool length offset (ADR 5r7c decision 6).
        self.tool_length = false;
        self.clearing_length = false;
        self.end_settings(texts::READ_RESET);
        self.end_points(texts::POINTS_RESET);
        self.locked = false;
        if self.stop.is_some() {
            // The stop's reset, or any reset while a stop waits (even in its hold step): the
            // controller restarted, so the stop is done.
            self.finish_stop();
            return;
        }
        self.end_jog_on_reset();
        if self.expect_banner {
            self.expect_banner = false;
        } else if let Some(recheck) = self.recheck.take() {
            // Reset while the restart waited for its `$$`: nothing of it went out.
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::reset_at(recheck.first_line().saturating_sub(1)),
            });
        } else if let Some(stream) = self.stream.take() {
            let detail = texts::reset_at(stream.answered());
            self.events.push(Event::JobFailedWith {
                elapsed_ms: stream.elapsed_ms(),
                detail,
            });
        } else {
            // A reset nobody here asked for: the position is not trusted, a pulse is over.
            self.fire_ended_by_loss();
            self.probe_ended_by_reset();
            self.events.push(Event::ControllerReset);
        }
    }

    /// A reset the stop did not send ends a jog or path at once: the cancel for good measure,
    /// no further line, and the job machine is told why (`specs/3q0n` S4b-C9).
    fn end_jog_on_reset(&mut self) {
        let Some(run) = self.jog.take() else {
            return;
        };
        self.out.push(JOG_CANCEL);
        if !run.told() {
            self.events.push(Event::JogFailed {
                detail: texts::JOG_RESET.to_owned(),
            });
        }
    }

    fn finish_stop(&mut self) {
        let Some(stop) = self.stop.take() else {
            return;
        };
        self.jog = None;
        self.pulse = None;
        self.probe = None;
        self.fresh = None;
        self.spindle_off = true;
        self.out.extend_from_slice(b"M5\nM9\n");
        self.owed.extend([Owed::Line(3), Owed::Line(3)]);
        let job = self.stream.take();
        let elapsed_ms = job
            .as_ref()
            .map_or(0, crate::grbl::stream::Stream::elapsed_ms);
        let kept = stop.kept_position();
        let mut ended = vec![match stop.failure {
            Some(detail) => Event::JobFailedWith { elapsed_ms, detail },
            None => Event::Stopped,
        }];
        if !kept {
            // The reset did not follow `Hold:0`: GRBL may have lost steps (its `ALARM:3`), so
            // the position is not trusted, as after a reset nobody here asked for (`specs/0118`
            // 13, adrs R4's Stop branch).
            ended.push(Event::ControllerReset);
        }
        if job.is_some() {
            // the pins the job left on are switched off once the controller takes lines (S2b-C8)
            self.end_with_pins(ended, elapsed_ms);
        } else {
            self.events.extend(ended);
        }
        if std::mem::take(&mut self.deferred_alarm) {
            let text = self.alarm_words();
            self.events.push(Event::Alarm { text });
        }
    }
}
