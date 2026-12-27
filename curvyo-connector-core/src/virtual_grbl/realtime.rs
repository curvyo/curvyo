//! The realtime commands of the virtual GRBL: hold, door, resume, spindle stop, jog cancel, reset, alarm.

use super::{Modal, Spindle, VirtualGrbl, codes, status};

impl VirtualGrbl {
    /// `!`: holds a running job; a running jog is cancelled instead and GRBL goes back to Idle
    /// (GRBL 1.1 `protocol.c`: a hold never makes a jog `Hold`, the receive buffer stays). In
    /// `Idle` the hold is complete at once (`Hold:0`) and a `$J=` line is refused until `~`.
    pub(super) fn feed_hold(&mut self) {
        if self.running.is_some_and(|r| r.jog) {
            self.jog_cancel();
            return;
        }
        if self.hold.is_none() && self.homing.is_none() && self.moving() {
            let accel = self.running.map_or(1.0, |r| r.block.accel);
            self.hold = Some(self.speed_now() / accel);
        } else if self.hold.is_none() && self.homing.is_none() && !self.alarmed() {
            self.hold = Some(0.0);
        }
    }

    /// `0x84`, the safety door: a running jog is cancelled (its planned blocks flushed) and GRBL
    /// stands in `Door`; a job decelerates as in a hold. The virtual door has no switch: the
    /// cycle start (`~`) closes it and resumes (GRBL 1.1 `protocol.c`, `EXEC_SAFETY_DOOR`).
    pub(super) fn safety_door(&mut self) {
        if self.homing.is_some() || self.alarmed() {
            return;
        }
        if self.running.is_some_and(|r| r.jog) {
            self.jog_cancel();
        }
        if self.hold.is_none() {
            let accel = self.running.map_or(1.0, |r| r.block.accel);
            self.hold = Some(self.speed_now() / accel);
        }
        self.door = true;
    }

    /// Whether a hold or the door keeps GRBL out of `Idle`: a `$J=` line is refused (`error:8`).
    pub(super) fn suspended(&self) -> bool {
        self.hold.is_some() || self.door
    }

    pub(super) fn cycle_start(&mut self) {
        if self.hold.is_some_and(|left| left <= 0.0) {
            self.hold = None;
            self.door = false;
            if let Some(spindle) = self.spindle_stopped.take() {
                self.spindle = spindle;
            }
            if self.paused {
                // The `M0` line is answered after the resume (`gcode.c`).
                self.paused = false;
                self.print("ok");
            }
        }
    }

    /// Toggle Spindle Stop: in a complete hold the spindle stops, and the resume restores it.
    pub(super) fn toggle_spindle_stop(&mut self) {
        if self.hold.is_some_and(|left| left <= 0.0) {
            if let Some(spindle) = self.spindle_stopped.take() {
                self.spindle = spindle;
            } else {
                self.spindle_stopped = Some(self.spindle);
                self.spindle = (Spindle::Off, self.spindle.1);
            }
        }
    }

    pub(super) fn jog_cancel(&mut self) {
        if self.running.is_some_and(|r| r.jog) {
            self.pos = status::position_of(self);
            self.running = None;
            self.queue.clear();
            self.planned = self.pos;
            self.speed_sq = 0.0;
        }
    }

    /// A soft reset: everything stops; moving loses position (`ALARM:3`).
    pub fn reset(&mut self) {
        let raised = if self.homing.is_some() {
            Some(6)
        } else if self.moving() && !self.running.is_some_and(|r| r.jog) {
            Some(codes::ALARM_RESET_IN_MOTION)
        } else {
            None
        };
        self.pos = status::position_of(self);
        self.rx.clear();
        self.queue.clear();
        self.pin_queue.clear();
        self.running = None;
        self.planned = self.pos;
        self.speed_sq = 0.0;
        self.hold = None;
        self.door = false;
        self.homing = None;
        self.dwell = None;
        self.paused = false;
        self.probing = None;
        self.spindle_stopped = None;
        self.spindle = (Spindle::Off, 0.0);
        // A reset keeps the stored systems and positions but drops G92 and the tool length
        // offset, as GRBL 1.1 does.
        let mut modal = Modal::default();
        modal.coords.systems = self.modal.coords.systems;
        modal.coords.g28 = self.modal.coords.g28;
        modal.coords.g30 = self.modal.coords.g30;
        self.modal = modal;
        self.critical = false;
        if let Some(code) = raised {
            self.locked = true;
            self.print(&format!("ALARM:{code}"));
        }
        self.banner();
    }

    pub(super) fn alarm(&mut self, code: u16) {
        self.pos = status::position_of(self);
        self.queue.clear();
        self.pin_queue.clear();
        self.running = None;
        self.planned = self.pos;
        self.spindle = (Spindle::Off, 0.0);
        self.critical = true;
        self.print(&format!("ALARM:{code}"));
        self.print("[MSG:Reset to continue]");
    }
}
