//! How the virtual GRBL reads one G-code line (`specs/0161-cnc-output` criteria 16 and 78): the
//! words GRBL 1.1 takes, the modal state they change, and the error number of what it refuses.
//! G and M numbers are read in whole tenths (`G38.2` is 382), so every code compares exactly.

use super::codes;
use super::coords::{Coords, SYSTEMS};
use super::probe::ProbeKind;

/// The spindle as `M3`, `M4` and `M5` leave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spindle {
    /// `M5`.
    #[default]
    Off,
    /// `M3`, clockwise.
    Cw,
    /// `M4`, counter-clockwise.
    Ccw,
}

/// The motion mode (modal group 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motion {
    /// `G0`.
    #[default]
    Rapid,
    /// `G1`.
    Feed,
    /// `G2` (clockwise) or `G3`.
    Arc(bool),
    /// `G38.2` to `G38.5`.
    Probe(ProbeKind),
}

/// The parser's modal state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modal {
    /// The motion mode.
    pub motion: Motion,
    /// `G90` (else `G91`).
    pub absolute: bool,
    /// `G20` (else `G21`).
    pub inches: bool,
    /// The feed rate in mm/min; `None` until an `F` word.
    pub feed: Option<f64>,
    /// The spindle.
    pub spindle: Spindle,
    /// The spindle speed `S`.
    pub rpm: f64,
    /// The coordinate offsets and the active system.
    pub coords: Coords,
}

impl Default for Modal {
    /// GRBL's power-up state: `G0 G54 G90 G21 M5`, no feed, no offsets.
    fn default() -> Self {
        Self {
            motion: Motion::Rapid,
            absolute: true,
            inches: false,
            feed: None,
            spindle: Spindle::Off,
            rpm: 0.0,
            coords: Coords::default(),
        }
    }
}

/// What one line asks the machine to do, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// A move to `target` (machine mm): a rapid, or a feed at `feed_mm_min`.
    Move {
        /// The end point.
        target: [f64; 3],
        /// `G0`.
        rapid: bool,
        /// The feed of a `G1`.
        feed_mm_min: f64,
    },
    /// A probe move toward `target` (machine mm) at `feed_mm_min`.
    Probe {
        /// The programmed end point.
        target: [f64; 3],
        /// The feed.
        feed_mm_min: f64,
        /// Which of `G38.2` to `G38.5`.
        kind: ProbeKind,
    },
    /// An arc to `target` (machine mm) around the centre at `offset` from the start (criterion
    /// 89), cut into chords by [`super::arc_segments`].
    Arc {
        /// The end point.
        target: [f64; 3],
        /// The centre less the start, in X and Y.
        offset: [f64; 2],
        /// The radius.
        radius: f64,
        /// `G2`.
        clockwise: bool,
        /// The feed.
        feed_mm_min: f64,
    },
    /// The spindle set.
    Spindle(Spindle, f64),
    /// `G4 P<seconds>`.
    Dwell(f64),
    /// `M0`: a program pause until cycle start.
    Pause,
    /// grblHAL's `M62` to `M65`, `M67`, `M68`: output `pin` to `value` percent; `now` acts at
    /// parse (`M64`, `M65`, `M68`), else with the next block (`M62`, `M63`, `M67`).
    Output {
        /// The pin or analog channel, 0 to 15.
        pin: u32,
        /// 0 to 100.
        value: u8,
        /// Acts at once, not with the motion.
        now: bool,
    },
}

fn words(line: &str) -> Result<Vec<(char, f64)>, u16> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let letter = chars[i];
        if !letter.is_ascii_uppercase() {
            return Err(codes::EXPECTED_COMMAND_LETTER);
        }
        i += 1;
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | '-' | '+'))
        {
            i += 1;
        }
        let text: String = chars[start..i].iter().collect();
        let value = text.parse::<f64>().map_err(|_| codes::BAD_NUMBER_FORMAT)?;
        out.push((letter, value));
    }
    Ok(out)
}

/// The G codes GRBL 1.1 has, in tenths (no canned cycles, no cutter compensation, no `G43`).
const G_CODES: &[i64] = &[
    0, 10, 20, 30, 40, 100, 170, 180, 190, 200, 210, 280, 281, 300, 301, 382, 383, 384, 385, 400,
    431, 490, 530, 540, 550, 560, 570, 580, 590, 800, 900, 910, 920, 921, 940,
];
/// The M codes GRBL 1.1 has, in tenths (no `M6`).
const M_CODES: &[i64] = &[0, 10, 20, 30, 40, 50, 70, 80, 90, 300];
/// The M codes grblHAL adds that the virtual one has: the output words `M62` to `M65`, `M67`, `M68`.
const M_CODES_HAL: &[i64] = &[
    0, 10, 20, 30, 40, 50, 70, 80, 90, 300, 620, 630, 640, 650, 670, 680,
];
/// The pins and analog channels the virtual grblHAL has.
const OUTPUTS: u32 = 16;

/// A G or M number in whole tenths; `None` for a value that is not.
fn tenths(value: f64) -> Option<i64> {
    let scaled = value * 10.0;
    let rounded = scaled.round();
    // invariant: a parsed number checked to be whole tenths and small before the cast
    #[allow(clippy::cast_possible_truncation)]
    let whole = ((scaled - rounded).abs() < 1e-6 && value.abs() < 1e5).then_some(rounded as i64);
    whole
}

/// `tenths` of a G or M word when GRBL has it: an unknown fraction of a known whole code is
/// error 23 (`G59.1`), every other unknown code error 20.
fn known(value: f64, list: &[i64]) -> Result<i64, u16> {
    let code = tenths(value).ok_or(codes::COMMAND_VALUE_NOT_INTEGER)?;
    if list.contains(&code) {
        return Ok(code);
    }
    let whole = code - code % 10;
    let has_fractions = list.iter().any(|c| c / 10 == whole / 10 && c % 10 != 0);
    if code % 10 != 0 && list.contains(&whole) && !has_fractions {
        Err(codes::COMMAND_VALUE_NOT_INTEGER)
    } else {
        Err(codes::UNSUPPORTED_COMMAND)
    }
}

/// The value words GRBL 1.1 takes.
const VALUE_WORDS: &str = "FIJKLNPRSTXYZ";
/// The value words grblHAL's analog output words add.
const VALUE_WORDS_HAL: &str = "FIJKLNPRSTXYZEQ";

/// A non-modal command of a block (modal group 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NonModal {
    Dwell,
    SetSystem,
    Home(bool),
    SetHome(bool),
    Absolute,
    SetG92,
    ClearG92,
}

impl NonModal {
    fn of(g: i64) -> Option<Self> {
        Some(match g {
            40 => Self::Dwell,
            100 => Self::SetSystem,
            280 | 300 => Self::Home(g == 300),
            281 | 301 => Self::SetHome(g == 301),
            530 => Self::Absolute,
            920 => Self::SetG92,
            921 => Self::ClearG92,
            _ => return None,
        })
    }

    /// Whether its axis words are its own (no motion may use them too).
    fn takes_axes(self) -> bool {
        matches!(self, Self::SetSystem | Self::Home(_) | Self::SetG92)
    }
}

/// What a block says before it acts.
#[derive(Default)]
struct Block {
    motion: Option<Motion>,
    non_modal: Option<NonModal>,
    tool_length: Option<bool>,
    axes: [Option<f64>; 3],
    words: [Option<f64>; 2],
    spindle: Option<Spindle>,
    pause: bool,
    /// `G2` or `G3`.
    arc: bool,
    /// The `I`, `J` and `K` words.
    ijk: [Option<f64>; 3],
    /// The `R` word.
    radius: Option<f64>,
    /// The output word of the block (`M62` to `M65`, `M67`, `M68` as whole tenths), grblHAL only.
    output: Option<i64>,
    /// The `E` and `Q` words of an analog output word.
    eq: [Option<f64>; 2],
}

fn read_block(line: &str, next: &mut Modal, hal: bool) -> Result<Block, u16> {
    let mut b = Block::default();
    let mut seen = String::new();
    for (letter, value) in words(line)? {
        match letter {
            'G' => {
                let g = known(value, G_CODES)?;
                if let Some(nm) = NonModal::of(g) {
                    if b.non_modal.is_some() {
                        return Err(codes::MODAL_GROUP_VIOLATION);
                    }
                    b.non_modal = Some(nm);
                    continue;
                }
                let motion = match g {
                    0 => Some(Motion::Rapid),
                    10 => Some(Motion::Feed),
                    20 | 30 => Some(Motion::Arc(g == 20)),
                    _ => ProbeKind::of(g).map(Motion::Probe),
                };
                if let Some(m) = motion {
                    b.arc = matches!(g, 20 | 30);
                    if b.motion.is_some() {
                        return Err(codes::MODAL_GROUP_VIOLATION);
                    }
                    b.motion = Some(m);
                    continue;
                }
                match g {
                    200 => next.inches = true,
                    210 => next.inches = false,
                    900 => next.absolute = true,
                    910 => next.absolute = false,
                    431 => b.tool_length = Some(true),
                    490 => b.tool_length = Some(false),
                    540..=590 => {
                        // invariant: 540 to 590 in steps of ten give 0 to 5
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let index = ((g - 540) / 10) as usize;
                        next.coords.active = index;
                    }
                    _ => {}
                }
            }
            'M' => {
                let m = known(value, if hal { M_CODES_HAL } else { M_CODES })?;
                match m {
                    620..=680 => b.output = Some(m),
                    0 => b.pause = true,
                    30 => b.spindle = Some(Spindle::Cw),
                    40 => b.spindle = Some(Spindle::Ccw),
                    20 | 50 | 300 => b.spindle = Some(Spindle::Off),
                    _ => {}
                }
            }
            l if (if hal { VALUE_WORDS_HAL } else { VALUE_WORDS }).contains(l) => {
                if seen.contains(l) {
                    return Err(codes::REPEATED_WORD);
                }
                seen.push(l);
                let scale = if next.inches { 25.4 } else { 1.0 };
                match l {
                    'F' => next.feed = Some(value * scale),
                    'S' => next.rpm = value,
                    'P' => b.words[0] = Some(value),
                    'E' => b.eq[0] = Some(value),
                    'Q' => b.eq[1] = Some(value),
                    'L' => b.words[1] = Some(value),
                    'X' => b.axes[0] = Some(value * scale),
                    'Y' => b.axes[1] = Some(value * scale),
                    'Z' => b.axes[2] = Some(value * scale),
                    'I' => b.ijk[0] = Some(value * scale),
                    'J' => b.ijk[1] = Some(value * scale),
                    'K' => b.ijk[2] = Some(value * scale),
                    'R' => b.radius = Some(value * scale),
                    _ => {}
                }
            }
            _ => return Err(codes::UNSUPPORTED_COMMAND),
        }
    }
    Ok(b)
}

/// The machine point the axis words `axes` name from machine point `pos`: work coordinates in
/// the distance mode of `modal`, or machine coordinates under `G53`.
fn target_of(axes: [Option<f64>; 3], modal: &Modal, pos: [f64; 3], machine: bool) -> [f64; 3] {
    let work = modal.coords.to_work(pos);
    let mut t = if machine { pos } else { work };
    for (axis, value) in axes.iter().enumerate() {
        if let Some(v) = value {
            t[axis] = if machine || modal.absolute {
                *v
            } else {
                work[axis] + v
            };
        }
    }
    if machine {
        t
    } else {
        modal.coords.to_machine(t)
    }
}

/// The checks of `b` that do not depend on the position.
fn check(b: &Block, has_axes: bool) -> Result<(), u16> {
    let axis_command = b.non_modal.is_some_and(NonModal::takes_axes) || b.tool_length == Some(true);
    if axis_command && b.motion.is_some() && has_axes {
        return Err(codes::AXIS_COMMAND_CONFLICT);
    }
    match b.non_modal {
        Some(NonModal::SetSystem) => {
            if !has_axes {
                return Err(codes::NO_AXIS_WORDS);
            }
            let (Some(p), Some(l)) = (b.words[0], b.words[1]) else {
                return Err(codes::VALUE_WORD_MISSING);
            };
            if !(0.0..=6.0).contains(&p) || p.fract() != 0.0 {
                return Err(codes::UNSUPPORTED_COORD_SYS);
            }
            if !matches!(tenths(l), Some(20 | 200)) {
                return Err(codes::UNSUPPORTED_COMMAND);
            }
        }
        Some(NonModal::SetG92) if !has_axes => return Err(codes::NO_AXIS_WORDS),
        Some(NonModal::Absolute) if b.arc || matches!(b.motion, Some(Motion::Probe(_))) => {
            return Err(codes::G53_INVALID_MOTION_MODE);
        }
        _ => {}
    }
    if b.tool_length == Some(true) && (b.axes[0].is_some() || b.axes[1].is_some() || !has_axes) {
        return Err(codes::G43_DYNAMIC_AXIS_ERROR);
    }
    Ok(())
}

/// The arc of block `b` from `pos` to `target` (machine mm) in the XY plane, checked as GRBL 1.1's
/// `gcode.c` checks it: the radius form (`R`) or the centre form (`I J`, whose end must lie on
/// the circle within 0.005 mm, or 0.1 % of the radius up to 0.5 mm).
fn arc_action(
    b: &Block,
    pos: [f64; 3],
    target: [f64; 3],
    clockwise: bool,
    feed_mm_min: f64,
) -> Result<Action, u16> {
    if b.axes[0].is_none() && b.axes[1].is_none() {
        return Err(codes::NO_AXIS_WORDS_IN_PLANE);
    }
    let (x, y) = (target[0] - pos[0], target[1] - pos[1]);
    let (offset, radius) = if let Some(r) = b.radius {
        // GRBL compares the two positions exactly; on 3-decimal input that is within 1 nm.
        if (0..3).all(|i| (pos[i] - target[i]).abs() < 1e-6) {
            return Err(codes::INVALID_TARGET);
        }
        let h = 4.0 * r * r - x * x - y * y;
        if h < 0.0 {
            return Err(codes::ARC_RADIUS_ERROR);
        }
        let mut h = -h.sqrt() / libm::hypot(x, y);
        if !clockwise {
            h = -h;
        }
        if r < 0.0 {
            h = -h;
        }
        ([f64::midpoint(x, -y * h), f64::midpoint(y, x * h)], r.abs())
    } else {
        if b.ijk[0].is_none() && b.ijk[1].is_none() {
            return Err(codes::NO_OFFSETS_IN_PLANE);
        }
        let offset = [b.ijk[0].unwrap_or(0.0), b.ijk[1].unwrap_or(0.0)];
        let radius = libm::hypot(offset[0], offset[1]);
        let delta = (libm::hypot(x - offset[0], y - offset[1]) - radius).abs();
        if delta > 0.005 && (delta > 0.5 || delta > 0.001 * radius) {
            return Err(codes::INVALID_TARGET);
        }
        (offset, radius)
    };
    Ok(Action::Arc {
        target,
        offset,
        radius,
        clockwise,
        feed_mm_min,
    })
}

/// The motion of block `b` from `pos` (machine mm) in the modal state `next`.
fn motion_action(b: &Block, next: &Modal, pos: [f64; 3], feed_mm_min: f64) -> Result<Action, u16> {
    let machine = b.non_modal == Some(NonModal::Absolute);
    let target = target_of(b.axes, next, pos, machine);
    Ok(match next.motion {
        Motion::Probe(kind) => {
            let length: f64 = (0..3)
                .map(|i| (target[i] - pos[i]) * (target[i] - pos[i]))
                .sum();
            if length.sqrt() < 1e-6 {
                return Err(codes::INVALID_TARGET);
            }
            Action::Probe {
                target,
                feed_mm_min,
                kind,
            }
        }
        Motion::Arc(clockwise) => arc_action(b, pos, target, clockwise, feed_mm_min)?,
        motion => Action::Move {
            target,
            rapid: motion == Motion::Rapid,
            feed_mm_min,
        },
    })
}

/// The actions of the stripped, upper-case `line` from `pos` (machine mm), the modal state
/// updated.
///
/// # Errors
/// The GRBL 1.1 error number of a line GRBL refuses; the modal state is then unchanged.
pub fn parse_line(line: &str, modal: &mut Modal, pos: [f64; 3]) -> Result<Vec<Action>, u16> {
    parse_line_for(line, modal, pos, false)
}

/// The output word of `b` as an action: the pin and the percent, `now` for the words that act at
/// parse. The error numbers are a guess of grblHAL's (Not verified): 28 for a missing word, 3
/// for a number out of range.
fn output_action(b: &Block, word: i64) -> Result<Action, u16> {
    let whole = |v: f64, limit: u32| -> Result<u32, u16> {
        if v.fract().abs() > 1e-9 || v < 0.0 || v >= f64::from(limit) {
            return Err(codes::INVALID_STATEMENT);
        }
        // invariant: a whole number from 0 to under `limit`
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Ok(v as u32)
    };
    let now = matches!(word, 640 | 650 | 680);
    if matches!(word, 670 | 680) {
        let (Some(e), Some(q)) = (b.eq[0], b.eq[1]) else {
            return Err(codes::VALUE_WORD_MISSING);
        };
        let pin = whole(e, OUTPUTS)?;
        if !(0.0..=100.0).contains(&q) {
            return Err(codes::INVALID_STATEMENT);
        }
        // invariant: 0 to 100 checked, rounded to a whole percent
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = q.round() as u8;
        return Ok(Action::Output { pin, value, now });
    }
    let p = b.words[0].ok_or(codes::VALUE_WORD_MISSING)?;
    let pin = whole(p, OUTPUTS)?;
    let value = if matches!(word, 620 | 640) { 100 } else { 0 };
    Ok(Action::Output { pin, value, now })
}

/// As [`parse_line`], for GRBL 1.1 (`hal` false) or the virtual grblHAL (`hal` true), which adds
/// the output words `M62` to `M65`, `M67` and `M68`.
///
/// # Errors
/// The error number of a line the controller refuses; the modal state is then unchanged.
pub fn parse_line_for(
    line: &str,
    modal: &mut Modal,
    pos: [f64; 3],
    hal: bool,
) -> Result<Vec<Action>, u16> {
    let mut next = *modal;
    let b = read_block(line, &mut next, hal)?;
    let has_axes = b.axes.iter().any(Option::is_some);
    check(&b, has_axes)?;
    if let Some(m) = b.motion {
        next.motion = m;
    }
    let axis_command = b.non_modal.is_some_and(NonModal::takes_axes) || b.tool_length.is_some();
    let moves = has_axes && !axis_command && b.non_modal != Some(NonModal::Dwell);
    let feeds = matches!(
        next.motion,
        Motion::Feed | Motion::Arc(_) | Motion::Probe(_)
    );
    let arc_words = b.ijk.iter().any(Option::is_some) || b.radius.is_some();
    if arc_words && !(moves && matches!(next.motion, Motion::Arc(_))) {
        return Err(codes::UNUSED_WORDS);
    }
    if moves && feeds && next.feed.is_none_or(|f| f <= 0.0) {
        return Err(codes::UNDEFINED_FEED_RATE);
    }
    if matches!(b.motion, Some(Motion::Probe(_))) && !has_axes {
        return Err(codes::NO_AXIS_WORDS);
    }
    let mut actions = Vec::new();
    if let Some(word) = b.output {
        actions.push(output_action(&b, word)?);
    }
    if let Some(s) = b.spindle {
        next.spindle = s;
    }
    if b.spindle.is_some() || (next.rpm - modal.rpm).abs() > 0.0 {
        actions.push(Action::Spindle(next.spindle, next.rpm));
    }
    let feed_mm_min = next.feed.unwrap_or(0.0);
    match b.non_modal {
        Some(NonModal::Dwell) => actions.push(Action::Dwell(b.words[0].unwrap_or(0.0))),
        Some(NonModal::SetSystem) => {
            // invariant: `check` holds P to a whole 0 to 6
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let p = b.words[0].unwrap_or(0.0) as usize;
            let l20 = b.words[1].and_then(tenths) == Some(200);
            next.coords.set_system(p.min(SYSTEMS), b.axes, l20, pos);
        }
        Some(NonModal::SetG92) => next.coords.set_g92(b.axes, pos),
        Some(NonModal::ClearG92) => next.coords.g92 = [0.0; 3],
        Some(NonModal::SetHome(g30)) => {
            if g30 {
                next.coords.g30 = pos;
            } else {
                next.coords.g28 = pos;
            }
        }
        Some(NonModal::Home(g30)) => {
            if has_axes {
                actions.push(Action::Move {
                    target: target_of(b.axes, &next, pos, false),
                    rapid: true,
                    feed_mm_min,
                });
            }
            let stored = if g30 {
                next.coords.g30
            } else {
                next.coords.g28
            };
            actions.push(Action::Move {
                target: stored,
                rapid: true,
                feed_mm_min,
            });
        }
        Some(NonModal::Absolute) | None => {}
    }
    if let Some(on) = b.tool_length {
        next.coords.tool_length = if on { b.axes[2].unwrap_or(0.0) } else { 0.0 };
    }
    if moves {
        actions.push(motion_action(&b, &next, pos, feed_mm_min)?);
    }
    if b.pause {
        actions.push(Action::Pause);
    }
    *modal = next;
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Vec<Action>, u16> {
        parse_line(line, &mut Modal::default(), [0.0; 3])
    }

    #[test]
    fn grbl_1_1_refuses_tool_changes_canned_cycles_and_feedless_moves() {
        assert_eq!(run("M6T1"), Err(20));
        assert_eq!(run("G81X1Y1Z-1R1F100"), Err(20));
        assert_eq!(run("G43H1"), Err(20));
        assert_eq!(run("G1X10"), Err(22));
        assert_eq!(run("G0G1X1"), Err(21));
        assert_eq!(run("G1X1X2F100"), Err(25));
        assert_eq!(run("1X"), Err(1));
        assert_eq!(run("GX"), Err(2));
    }

    #[test]
    fn moves_and_the_spindle_follow_the_modal_state() {
        let mut modal = Modal::default();
        assert_eq!(
            parse_line("M3S12000", &mut modal, [0.0; 3]),
            Ok(vec![Action::Spindle(Spindle::Cw, 12_000.0)])
        );
        let a = parse_line("G1X10Y5F800", &mut modal, [0.0; 3]).unwrap();
        assert_eq!(
            a,
            [Action::Move {
                target: [10.0, 5.0, 0.0],
                rapid: false,
                feed_mm_min: 800.0
            }]
        );
        let a = parse_line("Z-1", &mut modal, [10.0, 5.0, 0.0]).unwrap();
        assert!(matches!(
            a[0],
            Action::Move {
                target: [10.0, 5.0, -1.0],
                rapid: false,
                ..
            }
        ));
    }

    #[test]
    fn codes_are_read_in_whole_tenths() {
        assert_eq!(tenths(38.2), Some(382));
        assert_eq!(tenths(92.1), Some(921));
        assert_eq!(tenths(1.0), Some(10));
        assert_eq!(tenths(1.25), None);
        assert_eq!(known(59.1, G_CODES), Err(23));
        assert_eq!(known(38.1, G_CODES), Err(20));
    }
}
