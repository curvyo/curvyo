//! How the virtual GRBL runs (`specs/0161-cnc-output` criterion 15, `adrs.md` CN29): the loop
//! that takes lines while the planner has room and lets the queued moves run for the time given.

use super::planner::{Seconds, durations};
use super::{Block, Executed, Running, Spindle, VirtualGrbl};
use crate::gcode_line::strip;

impl VirtualGrbl {
    /// Lets `seconds` pass: lines are taken while the planner has room, the moves run.
    pub fn advance(&mut self, seconds: f64) -> Vec<u8> {
        self.parse_ready();
        let mut left = seconds.max(0.0);
        while left > 0.0 && self.run_for(&mut left) {
            self.parse_ready();
        }
        self.parse_ready();
        self.take_output()
    }

    /// Takes every complete line the planner has room for.
    fn parse_ready(&mut self) {
        while self.homing.is_none()
            && self.dwell.is_none()
            && !self.paused
            && self.probing.is_none()
            && self.planner_free()
        {
            let Some(end) = self.rx.iter().position(|b| *b == b'\n') else {
                return;
            };
            let raw: Vec<u8> = self.rx.drain(..=end).collect();
            let text = String::from_utf8_lossy(&raw[..end])
                .trim_end_matches('\r')
                .to_owned();
            self.lines.push(text.clone());
            let line = strip(&text).to_ascii_uppercase();
            if !self.execute(&line) {
                // A line that waits for the planner to run empty goes back to the front.
                let mut back = text.into_bytes();
                back.push(b'\n');
                self.rx.splice(0..0, back);
                self.lines.pop();
                return;
            }
        }
    }

    /// Runs the machine for up to `left` seconds; `false` when nothing more happens now.
    fn run_for(&mut self, left: &mut f64) -> bool {
        if self.critical || self.locked && self.homing.is_none() {
            return false;
        }
        if let Some(h) = self.homing.as_mut() {
            let step = left.min(*h);
            *h -= step;
            *left -= step;
            if *h <= 0.0 {
                self.homing = None;
                self.locked = false;
                self.pos = [0.0; 3];
                self.planned = self.pos;
                self.print("ok");
            }
            return true;
        }
        if let Some(h) = self.hold.as_mut() {
            *h -= *left;
            *left = 0.0;
            return false;
        }
        if let Some(d) = self.dwell.as_mut() {
            let step = left.min(*d);
            *d -= step;
            *left -= step;
            self.busy += step;
            if *d <= 0.0 {
                self.dwell = None;
            }
            return true;
        }
        if self.running.is_none() && self.queue.is_empty() && self.probing.is_some() {
            self.probe_done();
            return true;
        }
        if self.running.is_none() && !self.start_next() {
            self.speed_sq = 0.0;
            // every block ahead of a queued output word has run: it acts now
            while let Some((_, pin, value)) = self.pin_queue.pop_front() {
                self.set_pin(pin, value);
            }
            return false;
        }
        let Some(r) = self.running.as_mut() else {
            return false;
        };
        let step = left.min(r.duration - r.elapsed);
        r.elapsed += step;
        *left -= step;
        self.busy += step;
        if r.elapsed >= r.duration {
            let done = *r;
            self.running = None;
            self.pos = done.block.target;
            self.speed_sq = done.exit_sq;
            self.executed.push(Executed {
                target: done.block.target,
                spindle_on: self.spindle.0 != Spindle::Off,
                at: Seconds::new(self.busy),
            });
        }
        true
    }

    /// Starts the queue's front block, planned over the queued moves (GRBL replans each block).
    fn start_next(&mut self) -> bool {
        let Some((first, jog)) = self.queue.front().copied() else {
            return false;
        };
        let blocks: Vec<Block> = self.queue.iter().map(|q| q.0).collect();
        let plan = durations(&blocks, self.speed_sq, &self.settings);
        self.queue.pop_front();
        self.started += 1;
        while let Some(&(ahead, pin, value)) = self.pin_queue.front() {
            if ahead >= self.started {
                break;
            }
            self.pin_queue.pop_front();
            self.set_pin(pin, value);
        }
        let (duration, exit_sq) = plan.first().copied().unwrap_or((0.0, 0.0));
        self.running = Some(Running {
            from: self.pos,
            block: first,
            jog,
            duration,
            elapsed: 0.0,
            exit_sq,
        });
        true
    }
}
