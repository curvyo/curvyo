//! The length a plotter job cuts or draws with the blade or pen down, read from the commands the
//! connector streams, per dialect (`specs/zxzg-machine-maintenance` MM14).

use std::f64::consts::TAU;

use crate::gcode_words::{number, strip, words};
use crate::message::Dialect;

/// The HPGL plotter unit in µm when the job names none: 0.025 mm, the HPGL standard.
pub const HPGL_STEP_UM: u32 = 25;

/// Micrometres in a millimetre.
const UM_PER_MM: f64 = 1_000.0;
/// Micrometres in an inch.
const UM_PER_INCH: f64 = 25_400.0;
/// How far below the first Z the tool must be to count as down, in mm.
const Z_TOLERANCE_MM: f64 = 0.001;

/// HPGL's pen and its coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hpgl {
    step_um: f64,
    at: [f64; 2],
    down: bool,
    relative: bool,
}

/// GP-GL's position in steps.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gpgl {
    step_um: f64,
    at: [f64; 2],
}

/// The axis, arc-centre and radius words of one G-code line, in the job's units.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    axes: [Option<f64>; 3],
    offset: [Option<f64>; 2],
    radius: bool,
}

/// The G-code state the length needs: motion word, distance modes, units and the tool height.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // one flag per G-code group
struct Gcode {
    motion: u8,
    incremental: bool,
    arc_absolute: bool,
    inches: bool,
    /// X, Y and Z in µm, 0 until given.
    at: [f64; 3],
    /// The Z of the job's first Z move: the tool-up height, in µm.
    up: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reader {
    Hpgl(Hpgl),
    Gpgl(Gpgl),
    Gcode(Gcode),
}

/// Sums the length of the cutting moves of one job.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutMeter {
    reader: Reader,
    /// The length so far, in µm.
    um: f64,
    /// The whole millimetres handed out so far.
    handed_mm: u64,
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    libm::hypot(b[0] - a[0], b[1] - a[1])
}

/// The numbers after an HPGL or GP-GL mnemonic, separated by commas or spaces.
fn numbers(text: &str) -> Vec<f64> {
    text.split([',', ' '])
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim().parse().ok())
        .collect()
}

impl CutMeter {
    /// The meter for a job of `dialect` whose plotter step is `step_um` (`SubmitJob.step_um`);
    /// `None` when the job cannot be measured: GP-GL without a step, G-code without a Z move.
    #[must_use]
    pub fn for_job(dialect: Dialect, step_um: Option<u32>, text: &str) -> Option<Self> {
        let reader = match dialect {
            Dialect::Hpgl => Reader::Hpgl(Hpgl {
                step_um: f64::from(step_um.unwrap_or(HPGL_STEP_UM)),
                at: [0.0; 2],
                down: false,
                relative: false,
            }),
            Dialect::Gpgl => Reader::Gpgl(Gpgl {
                step_um: f64::from(step_um?),
                at: [0.0; 2],
            }),
            Dialect::Gcode | Dialect::Rs274ngc => {
                if !text.lines().any(has_z) {
                    return None;
                }
                Reader::Gcode(Gcode {
                    motion: 0,
                    incremental: false,
                    arc_absolute: false,
                    inches: false,
                    at: [0.0; 3],
                    up: None,
                })
            }
        };
        Some(Self {
            reader,
            um: 0.0,
            handed_mm: 0,
        })
    }

    /// One command the device took: its cutting moves count.
    pub fn command(&mut self, text: &str) {
        let length = match &mut self.reader {
            Reader::Hpgl(hpgl) => text.split(';').map(|c| hpgl.read(c)).sum(),
            Reader::Gpgl(gpgl) => gpgl.read(text),
            Reader::Gcode(gcode) => gcode.read(text),
        };
        self.um += length;
    }

    /// One command before a restart's line: its state is kept, its moves do not count.
    pub fn skip(&mut self, text: &str) {
        let um = self.um;
        self.command(text);
        self.um = um;
    }

    /// The whole millimetres cut since the last call; the rest stays for the next.
    pub fn take(&mut self) -> u64 {
        // invariant: `um` is a sum of non-negative lengths, far below 2^53.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let total = (self.um / UM_PER_MM).floor() as u64;
        let mm = total.saturating_sub(self.handed_mm);
        self.handed_mm = total;
        mm
    }
}

impl Hpgl {
    /// One HPGL command: `PU`, `PD`, `PA`, `PR` move through their points, `IN` resets.
    fn read(&mut self, command: &str) -> f64 {
        let command = command.trim();
        let Some(mnemonic) = command.get(..2) else {
            return 0.0;
        };
        let rest = &command[2..];
        match mnemonic.to_ascii_uppercase().as_str() {
            "IN" => {
                *self = Self {
                    step_um: self.step_um,
                    at: [0.0; 2],
                    down: false,
                    relative: false,
                };
                0.0
            }
            "PU" => {
                self.down = false;
                self.through(rest)
            }
            "PD" => {
                self.down = true;
                self.through(rest)
            }
            "PA" => {
                self.relative = false;
                self.through(rest)
            }
            "PR" => {
                self.relative = true;
                self.through(rest)
            }
            _ => 0.0,
        }
    }

    fn through(&mut self, params: &str) -> f64 {
        let values = numbers(params);
        let mut length = 0.0;
        for pair in values.as_chunks::<2>().0 {
            let to = if self.relative {
                [self.at[0] + pair[0], self.at[1] + pair[1]]
            } else {
                [pair[0], pair[1]]
            };
            if self.down {
                length += distance(self.at, to) * self.step_um;
            }
            self.at = to;
        }
        length
    }
}

impl Gpgl {
    /// One GP-GL command: `M`/`O` move and `D`/`E` draw, absolute and relative, in steps.
    fn read(&mut self, command: &str) -> f64 {
        let command = command.trim();
        let mut chars = command.chars();
        let Some(letter) = chars.next() else {
            return 0.0;
        };
        let rest = chars.as_str();
        if !rest.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == ' ') {
            return 0.0;
        }
        let (draw, relative) = match letter {
            'M' => (false, false),
            'D' => (true, false),
            'O' => (false, true),
            'E' => (true, true),
            _ => return 0.0,
        };
        let mut length = 0.0;
        for pair in numbers(rest).as_chunks::<2>().0 {
            let to = if relative {
                [self.at[0] + pair[0], self.at[1] + pair[1]]
            } else {
                [pair[0], pair[1]]
            };
            if draw {
                length += distance(self.at, to) * self.step_um;
            }
            self.at = to;
        }
        length
    }
}

/// Whether a G-code line names Z.
fn has_z(line: &str) -> bool {
    words(&strip(line)).is_some_and(|w| w.iter().any(|(letter, _)| *letter == 'Z'))
}

/// The arc from `from` to `to` around `centre`, clockwise or not, in the plane's units.
fn arc_length(from: [f64; 2], to: [f64; 2], centre: [f64; 2], clockwise: bool) -> f64 {
    let radius = distance(centre, from);
    let start = libm::atan2(from[1] - centre[1], from[0] - centre[0]);
    let end = libm::atan2(to[1] - centre[1], to[0] - centre[0]);
    let mut sweep = if clockwise { start - end } else { end - start };
    sweep = sweep.rem_euclid(TAU);
    if sweep <= f64::EPSILON {
        // The same point: a full circle.
        sweep = TAU;
    }
    radius * sweep
}

impl Gcode {
    fn scale(&self) -> f64 {
        if self.inches { UM_PER_INCH } else { UM_PER_MM }
    }

    /// One G-code line: the XY length of a cutting move, in µm.
    fn read(&mut self, line: &str) -> f64 {
        let Some(words) = self.words(line) else {
            return 0.0;
        };
        let scale = self.scale();
        let from = self.at;
        let mut to = from;
        for (axis, value) in words.axes.iter().enumerate() {
            if let Some(n) = value {
                to[axis] = if self.incremental {
                    from[axis] + n * scale
                } else {
                    n * scale
                };
            }
        }
        self.at = to;
        if words.axes[2].is_some() && self.up.is_none() {
            self.up = Some(to[2]);
        }
        let down = self
            .up
            .is_some_and(|up| to[2] < up - Z_TOLERANCE_MM * UM_PER_MM);
        let (start, end) = ([from[0], from[1]], [to[0], to[1]]);
        match self.motion {
            1 if down => distance(start, end),
            // The R form: the chord (MM14).
            2 | 3 if down && words.radius && words.offset == [None; 2] => distance(start, end),
            2 | 3 if down => {
                let offset = words.offset.map(|n| n.unwrap_or(0.0) * scale);
                let centre = if self.arc_absolute {
                    offset
                } else {
                    [start[0] + offset[0], start[1] + offset[1]]
                };
                arc_length(start, end, centre, self.motion == 2)
            }
            _ => 0.0,
        }
    }

    /// The motion words of a line (its G words applied); `None` for a line without an axis.
    fn words(&mut self, line: &str) -> Option<Motion> {
        let stripped = strip(line);
        let mut motion = Motion {
            axes: [None; 3],
            offset: [None; 2],
            radius: false,
        };
        for (letter, value) in words(&stripped)? {
            if letter == 'G' {
                self.g(value);
                continue;
            }
            let Some(n) = number(value) else { continue };
            match letter {
                'X' => motion.axes[0] = Some(n),
                'Y' => motion.axes[1] = Some(n),
                'Z' => motion.axes[2] = Some(n),
                'I' => motion.offset[0] = Some(n),
                'J' => motion.offset[1] = Some(n),
                'R' => motion.radius = true,
                _ => {}
            }
        }
        motion.axes.iter().any(Option::is_some).then_some(motion)
    }

    /// One G word: motion, distance mode, arc distance mode, units.
    fn g(&mut self, value: &str) {
        match value {
            "0" | "00" => self.motion = 0,
            "1" | "01" => self.motion = 1,
            "2" | "02" => self.motion = 2,
            "3" | "03" => self.motion = 3,
            "20" => self.inches = true,
            "21" => self.inches = false,
            "90" => self.incremental = false,
            "91" => self.incremental = true,
            "90.1" => self.arc_absolute = true,
            "91.1" => self.arc_absolute = false,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(dialect: Dialect, step: Option<u32>, commands: &[&str]) -> u64 {
        let text = commands.join("\n");
        let mut meter = CutMeter::for_job(dialect, step, &text).unwrap();
        for command in commands {
            meter.command(command);
        }
        meter.take()
    }

    #[test]
    fn ac33_hpgl_counts_pen_down_runs_absolute_and_relative() {
        // 4000 units of 25 µm are 100 mm.
        let mm = measured(
            Dialect::Hpgl,
            None,
            &[
                "IN;",
                "PU0,0;",
                "PD4000,0,4000,4000;",
                "PU;",
                "PR0,-4000;PD-4000,0;",
            ],
        );
        assert_eq!(mm, 300);
        assert_eq!(measured(Dialect::Hpgl, Some(10), &["PD1000,0;"]), 10);
    }

    #[test]
    fn ac33_gpgl_counts_draws_in_the_jobs_step_and_needs_it() {
        let etx = ["M0,0", "D0,2000,2000,2000", "FX10,1", "M0,0", "E0,-1000"];
        assert_eq!(measured(Dialect::Gpgl, Some(50), &etx), 250);
        assert_eq!(CutMeter::for_job(Dialect::Gpgl, None, "D0,1"), None);
    }

    #[test]
    fn ac33_gcode_counts_moves_below_the_first_z_and_arcs_by_their_length() {
        let lines = [
            "G21 G90",
            "G1 Z0 F300",
            "G0 X10 Y10",
            "G1 Z-1",
            "G1 X110 Y10 F600",
            "G2 X110 Y-10 I0 J-10",
            "G1 Z0",
            "G1 X0 Y0",
        ];
        // 100 mm and half a circle of 10 mm radius (31.4 mm); the move at Z0 is travel.
        assert_eq!(measured(Dialect::Gcode, None, &lines), 131);
        assert_eq!(CutMeter::for_job(Dialect::Gcode, None, "G1 X10\n"), None);
    }

    #[test]
    fn a_skipped_command_keeps_its_position_but_not_its_length() {
        let text = "PU0,0;\nPD4000,0;\nPD4000,4000;\n";
        let mut meter = CutMeter::for_job(Dialect::Hpgl, None, text).unwrap();
        meter.skip("PU0,0;");
        meter.skip("PD4000,0;");
        meter.command("PD4000,4000;");
        assert_eq!(meter.take(), 100);
        assert_eq!(meter.take(), 0);
    }
}
