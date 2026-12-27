//! Executes one line on the virtual GRBL: the planner queue, the probe cycle, the soft limits.

use super::{
    Action, MAX_LINE, Modal, VirtualGrbl, arc_segments, block, codes, parse_line_for, probe,
    status, system,
};

impl VirtualGrbl {
    /// Answers one line; `false` when it must wait until the planner is empty.
    pub(super) fn execute(&mut self, line: &str) -> bool {
        if line.is_empty() {
            self.print("ok");
            return true;
        }
        if line.len() > MAX_LINE {
            self.print(&format!("error:{}", codes::LINE_OVERFLOW));
            return true;
        }
        if line.starts_with('$') {
            return system::run(self, line);
        }
        if self.alarmed() {
            self.print(&format!("error:{}", codes::GCODE_LOCK));
            return true;
        }
        if let Some((prefix, code)) = &self.scripted_error
            && line.starts_with(prefix.as_str())
        {
            let code = *code;
            self.print(&format!("error:{code}"));
            return true;
        }
        let mut modal = self.modal;
        match parse_line_for(line, &mut modal, self.planned, self.hal) {
            Err(code) => {
                self.print(&format!("error:{code}"));
                true
            }
            Ok(actions) => self.queue_actions(&actions, &modal),
        }
    }

    /// Queues the moves through `points`; `false` after a soft limit alarm (criterion 16: GRBL
    /// checks the whole motion before it queues any of it).
    pub(super) fn queue_move(
        &mut self,
        points: &[[f64; 3]],
        rapid: bool,
        feed: f64,
        modal: &Modal,
    ) -> bool {
        if points.iter().any(|&p| self.outside_soft_limits(p)) {
            self.modal = *modal;
            self.alarm(codes::ALARM_SOFT_LIMIT);
            return false;
        }
        for &target in points {
            if let Some(b) = block(self.planned, target, rapid, feed, &self.settings) {
                self.queue.push_back((b, false));
            }
            self.planned = target;
        }
        true
    }

    pub(super) fn queue_actions(&mut self, actions: &[Action], modal: &Modal) -> bool {
        let syncs = actions.iter().any(|a| {
            matches!(
                a,
                Action::Spindle(..) | Action::Dwell(_) | Action::Probe { .. } | Action::Pause
            )
        });
        if syncs && self.moving() {
            return false;
        }
        let mut answer = true;
        for action in actions {
            match *action {
                Action::Spindle(s, rpm) => self.spindle = (s, rpm),
                Action::Dwell(s) => self.dwell = Some(s.max(0.0)),
                Action::Move {
                    target,
                    rapid,
                    feed_mm_min,
                } => {
                    if !self.queue_move(&[target], rapid, feed_mm_min, modal) {
                        return true;
                    }
                }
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
                    if !self.queue_move(&points, false, feed_mm_min, modal) {
                        return true;
                    }
                }
                Action::Probe {
                    target,
                    feed_mm_min,
                    kind,
                } => {
                    self.modal = *modal;
                    let Some(end) = probe(kind, self.planned, target, &self.scene) else {
                        // GRBL 1.1's `mc_probe_cycle` raises the alarm and bails; the line is
                        // still answered `ok`.
                        self.probe_alarm(codes::ALARM_PROBE_FAIL_INITIAL);
                        self.print("ok");
                        return true;
                    };
                    if let Some(b) = block(self.planned, end.at, false, feed_mm_min, &self.settings)
                    {
                        self.queue.push_back((b, false));
                    }
                    self.probing = Some((kind, end));
                    answer = false;
                }
                Action::Output { pin, value, now } => {
                    if now || (self.queue.is_empty() && self.running.is_none()) {
                        self.set_pin(pin, value);
                    } else {
                        let ahead = self.started + self.queue.len() as u64;
                        self.pin_queue.push_back((ahead, pin, value));
                    }
                }
                Action::Pause => {
                    // Every queued move finished: GRBL holds with nothing to decelerate.
                    self.hold = Some(0.0);
                    self.paused = true;
                    answer = false;
                }
            }
        }
        self.modal = *modal;
        if answer {
            self.print("ok");
        }
        true
    }

    /// A probe alarm (4 or 5): motion stops and the machine locks until `$X` or `$H`.
    pub(super) fn probe_alarm(&mut self, code: u16) {
        self.pos = status::position_of(self);
        self.queue.clear();
        self.running = None;
        self.probing = None;
        self.planned = self.pos;
        self.locked = true;
        self.print(&format!("ALARM:{code}"));
    }

    /// The end of the probe move that ran: `[PRB:...]` and the line's `ok`, or alarm 5.
    pub(super) fn probe_done(&mut self) {
        let Some((kind, end)) = self.probing.take() else {
            return;
        };
        self.pos = end.at;
        self.planned = end.at;
        let p = end.at;
        self.last_prb = (p, end.contact);
        if !end.contact && kind.alarm {
            // Alarm 5, the probe report with no contact, and the line's `ok`, in GRBL 1.1's order.
            self.probe_alarm(codes::ALARM_PROBE_FAIL_CONTACT);
            self.print(&format!("[PRB:{:.3},{:.3},{:.3}:0]", p[0], p[1], p[2]));
            self.print("ok");
            return;
        }
        let contact = u8::from(end.contact);
        self.print(&format!(
            "[PRB:{:.3},{:.3},{:.3}:{contact}]",
            p[0], p[1], p[2]
        ));
        self.print("ok");
    }

    /// Whether `target` lies outside GRBL's soft-limit box `[-travel, 0]` with `$20=1`.
    pub(super) fn outside_soft_limits(&self, target: [f64; 3]) -> bool {
        self.settings.soft_limits()
            && (0..3).any(|i| target[i] > 1e-6 || target[i] < -self.settings.travel(i) - 1e-6)
    }
}
