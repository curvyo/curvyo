//! How far in X and Y the lines of a written job from an entry on reach, in the controller's work
//! frame (`specs/x0k2-continue-job` adrs X12: a turned job must stay inside the travel).

use super::line::Start;
use super::{INCH, code};
use crate::gcode_words::{number, strip, words};

/// The smallest and largest work X and Y the lines reach, in millimetres; `None` before any point is known.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Reach {
    /// The smallest X and Y.
    pub(crate) min: [f64; 2],
    /// The largest X and Y.
    pub(crate) max: [f64; 2],
    seen: bool,
}

impl Reach {
    fn add(&mut self, p: [f64; 2]) {
        if !p[0].is_finite() || !p[1].is_finite() {
            return;
        }
        if self.seen {
            for i in 0..2 {
                self.min[i] = self.min[i].min(p[i]);
                self.max[i] = self.max[i].max(p[i]);
            }
        } else {
            (self.min, self.max, self.seen) = (p, p, true);
        }
    }

    /// Whether any point was met.
    pub(crate) fn any(&self) -> bool {
        self.seen
    }
}

/// The word `letter` of a line as a number, in the line's units.
fn word(parsed: &[(char, &str)], letter: char) -> Option<f64> {
    parsed
        .iter()
        .find(|(l, _)| *l == letter)
        .and_then(|(_, v)| number(v))
}

/// The extremes of the arc from `from` to `to` about `centre`, counter-clockwise when `ccw`: the
/// points at 0, 90, 180 and 270 degrees that the sweep passes.
fn arc_extremes(reach: &mut Reach, from: [f64; 2], to: [f64; 2], centre: [f64; 2], ccw: bool) {
    let radius = libm::hypot(from[0] - centre[0], from[1] - centre[1]);
    let angle = |p: [f64; 2]| libm::atan2(p[1] - centre[1], p[0] - centre[0]);
    let (a0, a1) = (angle(from), angle(to));
    let tau = std::f64::consts::TAU;
    // The sweep from a0 to a1 in the direction of travel, a full circle when they coincide.
    let mut sweep = if ccw { a1 - a0 } else { a0 - a1 };
    sweep = sweep.rem_euclid(tau);
    if sweep < 1e-9 {
        sweep = tau;
    }
    for k in 0..4 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_2;
        let along = if ccw { a - a0 } else { a0 - a }.rem_euclid(tau);
        if along <= sweep {
            reach.add([
                centre[0] + radius * libm::cos(a),
                centre[1] + radius * libm::sin(a),
            ]);
        }
    }
}

/// The reach of `text` from `from_line` on, starting at `start`: absolute and incremental moves,
/// arcs with `I` and `J` through their extremes (an arc with `R` through its end points). `G53`
/// lines are machine coordinates and do not count.
pub(crate) fn reach(text: &str, from_line: u32, start: Start) -> Reach {
    let skip = usize::try_from(from_line.saturating_sub(1)).unwrap_or(usize::MAX);
    let mut walk = start;
    let mut out = Reach::default();
    if let [Some(x), Some(y)] = walk.position {
        out.add([x, y]);
    }
    for line in text.lines().skip(skip) {
        let stripped = strip(line);
        let Some(parsed) = words(&stripped) else {
            continue;
        };
        let codes: Vec<u16> = parsed
            .iter()
            .filter(|(l, _)| *l == 'G')
            .filter_map(|(_, v)| code(v))
            .collect();
        walk.apply(&codes);
        let scale = if walk.inches { INCH } else { 1.0 };
        let (x, y) = (word(&parsed, 'X'), word(&parsed, 'Y'));
        if walk.forget_machine_move(&codes, [x.is_some(), y.is_some()]) {
            continue;
        }
        if x.is_none() && y.is_none() {
            continue;
        }
        let from = walk.position;
        for (k, v) in [x, y].into_iter().enumerate() {
            walk.position[k] = match (v, walk.position[k]) {
                (Some(v), Some(p)) if walk.incremental => Some(p + v * scale),
                (Some(_), None) if walk.incremental => None,
                (Some(v), _) => Some(v * scale),
                (None, p) => p,
            };
        }
        // After a probe the axes stand where the probe touched, which the text does not say.
        let reached = walk.position;
        walk.forget_probed(&codes, [x.is_some(), y.is_some()]);
        let [Some(px), Some(py)] = reached else {
            continue;
        };
        out.add([px, py]);
        let (i, j) = (word(&parsed, 'I'), word(&parsed, 'J'));
        if matches!(walk.motion, 2 | 3)
            && walk.plane == 17
            && (i.is_some() || j.is_some())
            && let [Some(fx), Some(fy)] = from
        {
            let centre = [fx + i.unwrap_or(0.0) * scale, fy + j.unwrap_or(0.0) * scale];
            arc_extremes(&mut out, [fx, fy], [px, py], centre, walk.motion == 3);
        }
    }
    out
}
