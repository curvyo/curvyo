//! The state the words of `mill-linuxcnc` leave before a line (`specs/bkdk` S1-C33, ADR 3vpj
//! decision 8): units, distance, plane, work system, tool, spindle, feed, coolant, the length
//! offset, the canned cycle with its `R` or `Q`.

use super::{INCH, Modal, Spindle, Unrebuildable, code, dwell, spelled};
use crate::gcode_words::{number, words};

/// The canned cycle in force between `G81`, `G82` or `G83` and `G80` (millimetres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cycle {
    /// 81, 82 or 83.
    pub(crate) code: u8,
    /// The retract plane `R`, once a line gave it.
    pub(crate) r: Option<f64>,
    /// The peck depth `Q` (`G83`), once a line gave it.
    pub(crate) q: Option<f64>,
    /// The hole's depth `Z`, once a line gave it.
    pub(crate) z: Option<f64>,
    /// The Z before the first hole of the series.
    from_z: Option<f64>,
}

/// What a line's words do to the axis words it carries.
#[derive(Default)]
struct Reach {
    /// The axis words name a machine position: not known afterwards (`G53`).
    unknown: bool,
    /// The line names a cycle (`G81` to `G83`).
    cycle: Option<u8>,
    r: Option<f64>,
    q: Option<f64>,
    /// `G99`: a cycle returns to `R`; `G98` (the default) to the Z before it, or `R` if higher.
    return_r: Option<bool>,
    /// The line says `G64`: the path blending, with the `P` the line carries.
    blend: bool,
    p: Option<f64>,
}

/// Whether the stripped line carries a motion word of its own (`G0` to `G3`, or a cycle).
pub(super) fn names_motion(stripped: &str) -> bool {
    words(stripped).is_some_and(|w| {
        w.iter()
            .any(|(l, v)| *l == 'G' && matches!(code(v), Some(0 | 10 | 20 | 30 | 810 | 820 | 830)))
    })
}

fn g(m: &mut Modal, value: &str, reach: &mut Reach) -> Result<(), ()> {
    match code(value).ok_or(())? {
        530 => reach.unknown = true,
        0 => plain_motion(m, 0),
        10 => plain_motion(m, 1),
        20 => plain_motion(m, 2),
        30 => plain_motion(m, 3),
        800 => {
            m.motion = 80;
            m.cycle = None;
        }
        c @ (810 | 820 | 830) => reach.cycle = u8::try_from(c / 10).ok(),
        170 => m.plane = 17,
        180 => m.plane = 18,
        190 => m.plane = 19,
        900 => m.incremental = false,
        910 => m.incremental = true,
        901 => m.arc_incremental = false,
        911 => m.arc_incremental = true,
        200 => m.inches = true,
        210 => m.inches = false,
        930 => m.inverse_time = true,
        940 => m.inverse_time = false,
        430 => m.length_offset = true,
        490 => m.length_offset = false,
        980 => reach.return_r = Some(false),
        990 => reach.return_r = Some(true),
        c @ (540 | 550 | 560 | 570 | 580 | 590) => {
            let work = u8::try_from(c / 10).map_err(|_| ())?;
            if work != m.work {
                m.rapid_z = None;
            }
            m.work = work;
        }
        640 => reach.blend = true,
        // Dwell (read by `dwell`), cutter compensation off, exact path.
        40 | 400 | 610 => {}
        _ => return Err(()),
    }
    Ok(())
}

fn plain_motion(m: &mut Modal, motion: u8) {
    m.motion = motion;
    m.cycle = None;
}

fn mcode(m: &mut Modal, value: &str) -> Result<(), ()> {
    match code(value).ok_or(())? {
        0 | 10 => {}
        20 | 300 => m.ended = true,
        30 => {
            m.spindle = Spindle::Constant;
            m.started = true;
        }
        40 => {
            m.spindle = Spindle::Dynamic;
            m.started = true;
        }
        50 => m.spindle = Spindle::Off,
        60 => m.tool = m.next_tool.or(m.tool),
        70 => m.mist = true,
        80 => m.flood = true,
        90 => {
            m.mist = false;
            m.flood = false;
        }
        _ => return Err(()),
    }
    Ok(())
}

/// Applies one stripped, non-empty line of a `mill-linuxcnc` text.
pub(super) fn line(m: &mut Modal, line: &str) -> Result<(), Unrebuildable> {
    let refuse = Unrebuildable::Word;
    if m.ended {
        return Ok(());
    }
    let words = words(line).ok_or_else(|| refuse(line.to_owned()))?;
    let follows_start = std::mem::take(&mut m.started);
    if follows_start && let Some(seconds) = dwell(&words) {
        m.spin_up = Some(seconds);
    }
    let mut axes: [Option<f64>; 3] = [None; 3];
    let mut reach = Reach::default();
    let scale = |m: &Modal| if m.inches { INCH } else { 1.0 };
    for (letter, value) in &words {
        let word = || spelled(*letter, value);
        match letter {
            'G' => g(m, value, &mut reach).map_err(|()| refuse(word()))?,
            'M' => mcode(m, value).map_err(|()| refuse(word()))?,
            'N' => {}
            'T' => {
                let n = number(value).ok_or_else(|| refuse(word()))?;
                // invariant: a whole, non-negative number within `u32` before the cast.
                let whole = n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let tool = n as u32;
                m.next_tool = whole.then_some(tool);
            }
            'X' | 'Y' | 'Z' => {
                let at = usize::from(*letter as u8 - b'X');
                axes[at] = Some(number(value).ok_or_else(|| refuse(word()))?);
            }
            'F' => m.feed = Some(number(value).ok_or_else(|| refuse(word()))?),
            'S' => m.power = number(value).ok_or_else(|| refuse(word()))?,
            'R' => reach.r = Some(number(value).ok_or_else(|| refuse(word()))? * scale(m)),
            'Q' => reach.q = Some(number(value).ok_or_else(|| refuse(word()))? * scale(m)),
            'P' => reach.p = Some(number(value).ok_or_else(|| refuse(word()))?),
            'I' | 'J' | 'K' | 'H' => {
                number(value).ok_or_else(|| refuse(word()))?;
            }
            _ => return Err(refuse(word())),
        }
    }
    let scale = scale(m);
    let axes = axes.map(|a| a.map(|v| v * scale));
    if let Some(go) = reach.return_r {
        m.return_to_r = go;
    }
    if reach.blend {
        m.path_tolerance = reach.p;
    }
    if m.cycle.is_some() || reach.cycle.is_some() {
        cycle(m, &reach, axes);
    } else {
        for (slot, axis) in m.position.iter_mut().zip(axes) {
            let Some(value) = axis else { continue };
            *slot = if reach.unknown {
                None
            } else if m.incremental {
                slot.map(|known| known + value)
            } else {
                Some(value)
            };
        }
    }
    if m.motion == 0 && axes[2].is_some() && !reach.unknown && m.cycle.is_none() {
        m.rapid_z = match (m.rapid_z, m.position[2]) {
            (Some(high), Some(z)) => Some(high.max(z)),
            (None, z) => z,
            (high, None) => high,
        };
    }
    Ok(())
}

/// A line while a cycle is in force or starts one: X and Y move, `Z` is the depth, and the head
/// ends at the Z before the series, or at `R` when that is higher (`G98`), or at `R` (`G99`).
fn cycle(m: &mut Modal, reach: &Reach, axes: [Option<f64>; 3]) {
    let from_z = m.cycle.map_or(m.position[2], |c| c.from_z);
    let mut cycle = m.cycle.unwrap_or(Cycle {
        code: reach.cycle.unwrap_or(81),
        r: None,
        q: None,
        z: None,
        from_z,
    });
    if let Some(code) = reach.cycle {
        cycle.code = code;
    }
    cycle.r = reach.r.or(cycle.r);
    cycle.q = reach.q.or(cycle.q);
    cycle.z = axes[2].or(cycle.z);
    m.motion = cycle.code;
    if m.incremental || reach.unknown {
        // Incremental holes: where the head stands is not known any more.
        m.position = [None; 3];
    } else {
        for at in 0..2 {
            if let Some(value) = axes[at] {
                m.position[at] = Some(value);
            }
        }
        m.position[2] = match (m.return_to_r, cycle.r, cycle.from_z) {
            (true, r, _) => r,
            (false, Some(r), Some(old)) => Some(r.max(old)),
            (false, _, _) => None,
        };
    }
    m.cycle = Some(cycle);
}

/// The state `lines - 1` lines of `text` leave, without the checks a restart adds (the position
/// may be unknown, a line inside a hole need not name its motion): the reader's own table.
#[cfg(test)]
pub(crate) fn read(text: &str, line: u32) -> Result<Modal, Unrebuildable> {
    use crate::gcode_words::strip;
    let mut modal = Modal::default();
    let take = usize::try_from(line.saturating_sub(1)).unwrap_or(usize::MAX);
    for raw in text.lines().take(take) {
        let stripped = strip(raw);
        if !stripped.is_empty() {
            self::line(&mut modal, &stripped)?;
        }
    }
    Ok(modal)
}
