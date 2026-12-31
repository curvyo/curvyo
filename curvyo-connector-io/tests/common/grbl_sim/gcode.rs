//! How the simulator answers one received line: `$` commands and the G-code words the job
//! writer uses (motion, spindle, air).

use super::{Block, GrblSim, Spindle};

fn words(line: &str) -> Vec<(char, f64)> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let letter = chars[i].to_ascii_uppercase();
        i += 1;
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | '-' | '+'))
        {
            i += 1;
        }
        let number: String = chars[start..i].iter().collect();
        if let Ok(value) = number.parse() {
            out.push((letter, value));
        }
    }
    out
}

impl GrblSim {
    fn system(&mut self, upper: &str) {
        match upper {
            "$I" => {
                let version = self.config.version;
                self.print(&format!("[VER:{version}.20190825:]"));
                self.print("[OPT:V,15,128]");
            }
            "$$" => {
                let lines: Vec<String> = self
                    .settings
                    .iter()
                    .map(|(n, v)| format!("${n}={v}"))
                    .collect();
                for line in lines {
                    self.print(&line);
                }
            }
            "$X" => {
                if self.alarm {
                    self.alarm = false;
                    self.print("[MSG:Caution: Unlocked]");
                }
            }
            "$H" => {
                if self.moving() || self.in_hold() {
                    // GRBL's "not idle": `$H` only in Idle and Alarm (`specs/0118` M7).
                    self.print("error:8");
                } else if !self.start_homing() {
                    self.print("error:5");
                }
                return; // `ok` when homing ends
            }
            "$#" => {
                let mut systems = self.systems;
                systems[self.active] = self.config.wco;
                let rows = [
                    ("G54", systems[0]),
                    ("G55", systems[1]),
                    ("G56", systems[2]),
                    ("G57", systems[3]),
                    ("G58", systems[4]),
                    ("G59", systems[5]),
                    ("G28", self.g28),
                    ("G30", self.g30),
                    ("G92", self.g92),
                ];
                for (name, [x, y, z]) in rows {
                    self.print(&format!("[{name}:{x:.3},{y:.3},{z:.3}]"));
                }
                self.print("[TLO:0.000]");
                self.print("[PRB:0.000,0.000,0.000:0]");
            }
            "$G" if self.no_gcode_state => {}
            "$G" => {
                let text = format!(
                    "[GC:{} G{} G17 G21 {} G94 M5 M9 T0 F0 S0]",
                    if self.motion_g1 { "G1" } else { "G0" },
                    54 + self.active,
                    if self.relative { "G91" } else { "G90" }
                );
                self.print(&text);
            }
            "$C" => {}
            other => {
                let set = other
                    .strip_prefix('$')
                    .and_then(|s| s.split_once('='))
                    .and_then(|(n, v)| Some((n.parse::<u16>().ok()?, v.to_owned())));
                match set {
                    Some((n, v)) => self.set_setting(n, &v),
                    None => {
                        self.print("error:3");
                        return;
                    }
                }
            }
        }
        self.print("ok");
    }

    /// A `$J=` line (relative, or absolute in work coordinates with `G90`; millimetres): refused
    /// while locked, while homing or when soft limits would be crossed; else a jog block that
    /// takes the time its feed asks for. The parser's own motion mode is left as it was.
    fn jog_line(&mut self, text: &str) {
        let mut delta = [0.0; 3];
        let mut absolute = [None; 3];
        let mut g90 = false;
        let mut g53 = false;
        let mut feed = None;
        for (letter, value) in words(text) {
            match letter {
                'G' if value == 90.0 => g90 = true,
                'G' if value == 53.0 => g53 = true,
                'X' | 'Y' | 'Z' => {
                    let axis = usize::from(letter as u8 - b'X');
                    delta[axis] = value;
                    absolute[axis] = Some(value);
                }
                'F' => feed = Some(value),
                _ => {}
            }
        }
        if g90 {
            for axis in 0..3 {
                delta[axis] = absolute[axis].map_or(0.0, |work| {
                    work + if g53 { 0.0 } else { self.offset()[axis] } - self.planned[axis]
                });
            }
        }
        let Some(feed) = feed.filter(|f| *f > 0.0) else {
            self.print("error:22");
            return;
        };
        if self.alarm {
            self.print("error:9");
            return;
        }
        let from = self.planned;
        let target = [from[0] + delta[0], from[1] + delta[1], from[2] + delta[2]];
        let t = self.config.travel;
        let outside = target[0] < -t[0] - 1e-9
            || target[0] > 1e-9
            || target[1] < -t[1] - 1e-9
            || target[1] > 1e-9;
        if self.config.soft_limits && outside {
            self.print("error:15");
            return;
        }
        let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
        // One simulated step is 10 ms.
        let total = ((length * 60.0 / feed) / 0.01).ceil().max(1.0);
        // invariant: a positive finite step count far below u32::MAX in these tests.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let total = total as u32;
        self.planned = target;
        self.note_jog_start();
        // The block starts where the one before it ends.
        self.push_block(Block::Jog {
            from,
            target,
            total,
            left: total,
        });
        self.print("ok");
    }

    /// `G10 L20`/`L2`, `G28.1`, `G30.1`, `G54` to `G59`, `G92` and `G92.1` as GRBL 1.1 takes them
    /// (`specs/3q0n` SIM-P1); false for any other line.
    fn offsets_line(&mut self, upper: &str) -> bool {
        let w = words(upper);
        let first = w.first().copied();
        let axes: Vec<(usize, f64)> = w
            .iter()
            .filter(|(l, _)| matches!(l, 'X' | 'Y' | 'Z'))
            .map(|(l, v)| (usize::from(*l as u8 - b'X'), *v))
            .collect();
        match first {
            Some(('G', 10.0)) => {
                let value = |letter: char| w.iter().find(|(l, _)| *l == letter).map(|(_, v)| *v);
                let (Some(l), Some(p)) = (value('L'), value('P')) else {
                    self.print("error:28");
                    return true;
                };
                // GRBL 1.1: P0 is the coordinate system that is active now.
                #[allow(clippy::cast_precision_loss)]
                let p = if p == 0.0 {
                    self.active as f64 + 1.0
                } else {
                    p
                };
                if !(1.0..=6.0).contains(&p) {
                    self.print("error:29");
                    return true;
                }
                // invariant: p is 1 to 6.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = p as usize - 1;
                if index == self.active {
                    self.systems[index] = self.config.wco;
                }
                let mut offset = self.systems[index];
                for (axis, v) in axes {
                    // L2 sets the offset itself, L20 makes the head's place read `v`.
                    offset[axis] = if l == 20.0 {
                        self.planned[axis] - self.g92[axis] - v
                    } else {
                        v
                    };
                }
                self.systems[index] = offset;
                if index == self.active {
                    self.config.wco = offset;
                }
                self.print("ok");
                true
            }
            Some(('G', 28.1)) => {
                self.g28 = self.planned;
                self.print("ok");
                true
            }
            Some(('G', 30.1)) => {
                self.g30 = self.planned;
                self.print("ok");
                true
            }
            Some(('G', 92.1)) => {
                self.g92 = [0.0; 3];
                self.print("ok");
                true
            }
            Some(('G', 92.0)) => {
                for (axis, value) in axes {
                    self.g92[axis] = self.planned[axis] - self.config.wco[axis] - value;
                }
                self.print("ok");
                true
            }
            Some(('G', v)) if (54.0..=59.0).contains(&v) && w.len() == 1 => {
                self.systems[self.active] = self.config.wco;
                // invariant: v is 54 to 59.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let index = v as usize - 54;
                self.active = index;
                self.config.wco = self.systems[index];
                self.print("ok");
                true
            }
            _ => false,
        }
    }

    fn gcode(&mut self, line: &str) {
        let mut target = self.planned;
        let mut motion = false;
        let mut spindle = None;
        let mut power = None;
        let mut dwell = false;
        let mut seconds = 0.0;
        for (letter, value) in words(line) {
            match letter {
                'G' if value == 0.0 => self.motion_g1 = false,
                'G' if [1.0, 2.0, 3.0].contains(&value) => {
                    self.motion_g1 = true;
                }
                'G' if value == 4.0 => dwell = true,
                'P' => seconds = value,
                'G' if value == 90.0 => self.relative = false,
                'G' if value == 91.0 => self.relative = true,
                'G' if [0.0, 1.0, 2.0, 3.0].contains(&value) => motion = true,
                'X' | 'Y' | 'Z' => {
                    let axis = usize::from(letter as u8 - b'X');
                    target[axis] = if self.relative {
                        target[axis] + value
                    } else {
                        value
                    };
                    motion = true;
                }
                'M' if value == 3.0 => spindle = Some(Spindle::Cw),
                'M' if value == 4.0 => spindle = Some(Spindle::Ccw),
                'M' if value == 5.0 => spindle = Some(Spindle::Off),
                'M' if value == 7.0 || value == 8.0 => self.push_block(Block::Air(true)),
                'M' if value == 9.0 => self.push_block(Block::Air(false)),
                'M' if value == 6.0 && self.config.tool_state => self.push_block(Block::Tool),
                'S' => power = Some(value),
                _ => {}
            }
        }
        if spindle.is_some() || power.is_some() {
            let s = spindle.unwrap_or(self.parsed_spindle.0);
            let p = power.unwrap_or(self.parsed_spindle.1);
            self.parsed_spindle = (s, p);
            let p = if s == Spindle::Off { 0.0 } else { p };
            self.push_block(Block::Spindle(s, p));
        }
        if motion && target != self.planned {
            let steps = self.config.steps_per_motion;
            self.planned = target;
            self.push_block(Block::Move { target, steps });
        }
        if dwell {
            // `G4 P<seconds>`: GRBL answers when the dwell is over; one step is 10 ms.
            let steps = (seconds / 0.01).ceil().max(1.0);
            // invariant: a positive finite step count far below u32::MAX in these tests.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = steps as u32;
            self.dwell = Some(steps);
            self.dwells.push(seconds);
            return;
        }
        self.print("ok");
    }

    /// Answers received line `n`.
    pub(crate) fn execute(&mut self, n: u32, line: &str) {
        if let Some((_, code)) = self.config.error_on_line.filter(|(at, _)| *at == n) {
            self.print(&format!("error:{code}"));
            return;
        }
        let upper = line.to_ascii_uppercase();
        if let Some(jog) = upper.strip_prefix("$J=") {
            self.jog_line(jog);
        } else if upper.starts_with('$') {
            self.system(&upper);
        } else if self.alarm {
            self.print("error:9");
        } else if !self.offsets_line(&upper) {
            self.gcode(&upper);
        }
    }
}
