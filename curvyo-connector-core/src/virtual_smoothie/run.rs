//! How the virtual Smoothie runs: the loop that takes lines while the queue has room, answers
//! them, and lets the queued moves run for the time given.
//!
//! Assumptions (the pages the ADR cites do not say; unverified against a board): a line is
//! answered `ok` when it is queued, not when it has run; a halted board answers `!!`; a
//! comment-only line answers `ok`; `G4 S` is seconds and `G4 P` milliseconds (Smoothie's default
//! mode); `M600` is answered once the queue is empty and then holds until a line `M601`;
//! `?` is not followed by an `ok`; Ctrl-X prints nothing.

use super::{Executed, PLANNER_BLOCKS, Running, VirtualSmoothie};
use crate::gcode_line::strip;
use crate::virtual_grbl::{
    Action, Block, Seconds, Spindle, arc_segments, block, durations, parse_line,
};

impl VirtualSmoothie {
    /// Lets `seconds` pass: lines are taken while the queue has room, the moves run.
    pub fn advance(&mut self, seconds: f64) -> Vec<u8> {
        self.parse_ready();
        let mut left = seconds.max(0.0);
        while left > 0.0 && self.run_for(&mut left) {
            self.parse_ready();
        }
        self.parse_ready();
        self.take_output()
    }

    /// Takes every complete line the board can take now.
    fn parse_ready(&mut self) {
        loop {
            if self.suspended && !self.resume_line() {
                return;
            }
            if self.dwell.is_some() || !self.planner_free() {
                return;
            }
            let Some(end) = self.rx.iter().position(|b| *b == b'\n') else {
                return;
            };
            let raw: Vec<u8> = self.rx.drain(..=end).collect();
            let text = String::from_utf8_lossy(&raw[..end])
                .trim_end_matches('\r')
                .to_owned();
            self.lines.push(text.clone());
            if !self.take(&text) {
                // A line that waits for the queue to run empty goes back to the front.
                let mut back = text.into_bytes();
                back.push(b'\n');
                self.rx.splice(0..0, back);
                self.lines.pop();
                return;
            }
        }
    }

    /// While suspended: takes the first complete line `M601` out of the buffer and resumes.
    fn resume_line(&mut self) -> bool {
        let mut at = 0;
        while let Some(len) = self.rx[at..].iter().position(|b| *b == b'\n') {
            let line = String::from_utf8_lossy(&self.rx[at..at + len]).into_owned();
            if strip(&line).eq_ignore_ascii_case("M601") {
                self.rx.drain(at..=at + len);
                self.lines.push(line);
                self.suspended = false;
                self.print("ok");
                return true;
            }
            at += len + 1;
        }
        false
    }

    /// Answers one line; `false` when it must wait until the queue is empty.
    fn take(&mut self, text: &str) -> bool {
        let raw = text.trim();
        if self.halted {
            let line = strip(raw).to_ascii_uppercase();
            if line == "M999" || line == "$X" {
                self.halted = false;
                self.print("ok");
            } else if !raw.is_empty() {
                self.print("!!");
            }
            return true;
        }
        if self.error_at_line == Some(self.lines.len()) {
            self.print("error:Scripted failure");
            return true;
        }
        if self.console(raw) {
            return true;
        }
        let line = strip(raw).to_ascii_uppercase();
        match line.as_str() {
            "" | "M999" => self.print("ok"),
            "M112" => {
                self.halt();
                self.print("ok");
            }
            "M600" => {
                if self.moving() {
                    return false;
                }
                self.suspended = true;
                self.print("ok");
            }
            _ => return self.gcode(&line),
        }
        true
    }

    fn gcode(&mut self, line: &str) -> bool {
        if let Some(rest) = line.strip_prefix("G4") {
            return self.dwell_line(rest);
        }
        let mut modal = self.modal;
        let Ok(actions) = parse_line(line, &mut modal, self.planned) else {
            self.print(&format!("error:Unsupported command {line}"));
            return true;
        };
        // A bare `S` while the spindle is off is a laser power word: it rides with the next
        // move and waits for nothing (the golden writes one per `G1`).
        let syncs = actions.iter().any(|a| match *a {
            Action::Spindle(state, _) => state != Spindle::Off || self.spindle.0 != Spindle::Off,
            Action::Pause | Action::Probe { .. } => true,
            _ => false,
        });
        if syncs && self.moving() {
            return false;
        }
        for action in &actions {
            match *action {
                Action::Spindle(s, rpm) => self.spindle = (s, rpm),
                Action::Move {
                    target,
                    rapid,
                    feed_mm_min,
                } => self.queue_points(&[target], rapid, feed_mm_min),
                Action::Arc {
                    target,
                    offset,
                    radius,
                    clockwise,
                    feed_mm_min,
                } => {
                    let tolerance = self.settings.arc_tolerance();
                    let points =
                        arc_segments(self.planned, target, offset, radius, clockwise, tolerance);
                    self.queue_points(&points, false, feed_mm_min);
                }
                Action::Dwell(_) | Action::Pause | Action::Probe { .. } | Action::Output { .. } => {
                    self.print(&format!("error:Unsupported command {line}"));
                    return true;
                }
            }
        }
        self.modal = modal;
        self.print("ok");
        true
    }

    /// `G4 S<seconds>` or `G4 P<milliseconds>`: waits for the queue, then dwells.
    fn dwell_line(&mut self, words: &str) -> bool {
        let value = |letter: char| -> Option<f64> {
            words
                .strip_prefix(letter)
                .and_then(|v| v.parse::<f64>().ok())
        };
        let Some(seconds) = value('S').or_else(|| value('P').map(|ms| ms / 1000.0)) else {
            self.print("error:Unsupported command G4");
            return true;
        };
        if self.moving() {
            return false;
        }
        self.dwell = Some(seconds.max(0.0));
        self.print("ok");
        true
    }

    /// Queues the moves to `points`; a feed move burns at the laser power when the spindle is
    /// off and `S` is above zero (Smoothieware's laser module takes `S` as a fraction on `G1`).
    fn queue_points(&mut self, points: &[[f64; 3]], rapid: bool, feed: f64) {
        let power = (!rapid && self.spindle.0 == Spindle::Off && self.spindle.1 > 0.0)
            .then_some(self.spindle.1);
        for &target in points {
            if let Some(b) = block(self.planned, target, rapid, feed, &self.settings) {
                self.queue.push_back((b, power));
            }
            self.planned = target;
        }
    }

    /// Runs the machine for up to `left` seconds; `false` when nothing more happens now.
    fn run_for(&mut self, left: &mut f64) -> bool {
        if self.halted {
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
        if self.running.is_none() && !self.start_next() {
            self.speed_sq = 0.0;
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
                power: done.power,
                at: Seconds::new(self.busy),
            });
        }
        true
    }

    /// Starts the queue's front block, planned over the queued moves.
    fn start_next(&mut self) -> bool {
        let Some((first, power)) = self.queue.front().copied() else {
            return false;
        };
        let blocks: Vec<Block> = self
            .queue
            .iter()
            .map(|(b, _)| *b)
            .take(PLANNER_BLOCKS)
            .collect();
        let plan = durations(&blocks, self.speed_sq, &self.settings);
        self.queue.pop_front();
        let (duration, exit_sq) = plan.first().copied().unwrap_or((0.0, 0.0));
        self.running = Some(Running {
            from: self.pos,
            block: first,
            power,
            duration,
            elapsed: 0.0,
            exit_sq,
        });
        true
    }
}
