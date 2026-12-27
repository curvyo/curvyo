//! The machine state a G-code text leaves before one of its lines (`specs/0118` 2e, adrs R5).

use crate::gcode_words::{number, strip, words};

/// GRBL's millimetres per inch.
const INCH: f64 = 25.4;

/// The spindle (laser) word in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spindle {
    /// `M5`.
    Off,
    /// `M3`, constant power.
    Constant,
    /// `M4`, dynamic power.
    Dynamic,
}

/// The modal state and the position before a line, in the job's own words.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // one flag per G-code group, each written on its own
pub(crate) struct Modal {
    /// The motion word: 0 to 3, 80, or (`LinuxCNC` only) the canned cycle's 81 to 83.
    pub(crate) motion: u8,
    /// The plane: 17, 18 or 19.
    pub(crate) plane: u8,
    /// `G91`.
    pub(crate) incremental: bool,
    /// `G91.1`.
    pub(crate) arc_incremental: bool,
    /// `G20`.
    pub(crate) inches: bool,
    /// `G93`.
    pub(crate) inverse_time: bool,
    /// The work system: 54 to 59.
    pub(crate) work: u8,
    /// The last `F`, in the job's units.
    pub(crate) feed: Option<f64>,
    /// The last `S`.
    pub(crate) power: f64,
    /// The spindle word.
    pub(crate) spindle: Spindle,
    /// `M7`.
    pub(crate) mist: bool,
    /// `M8`.
    pub(crate) flood: bool,
    /// X, Y and Z in work millimetres; `None` while the text has not given it.
    pub(crate) position: [Option<f64>; 3],
    /// The highest work Z a `G0` reached so far, in millimetres: the clearance height a retract on a
    /// machine that cannot home goes to (`specs/x0k2-continue-job` adrs X8). Machine-coordinate
    /// moves (`G53`) and probe legs do not count.
    pub(crate) rapid_z: Option<f64>,
    /// The seconds of the last `G4 P` that directly followed a spindle start (`M3`/`M4`): the
    /// spin-up the job's own text waits for.
    pub(crate) spin_up: Option<f64>,
    /// The line just taken started the spindle, so a `G4 P` right after it is the spin-up.
    started: bool,
    /// The tool in the spindle after the last `M6` (`LinuxCNC` reader only).
    pub(crate) tool: Option<u32>,
    /// `G43`: the tool length offset is on (`LinuxCNC` reader only).
    pub(crate) length_offset: bool,
    /// The canned cycle in force, with its `R` and `Q` (`LinuxCNC` reader only).
    pub(crate) cycle: Option<linuxcnc::Cycle>,
    /// `G99`: a cycle returns to `R`; false is `G98` (`LinuxCNC` reader only).
    pub(crate) return_to_r: bool,
    /// `G64 P<tolerance>`: the path blending the job asked for (`LinuxCNC` reader only).
    pub(crate) path_tolerance: Option<f64>,
    /// The last `T` word, which an `M6` makes the tool.
    next_tool: Option<u32>,
    /// A program end (`M2`, `M30`) was taken; nothing after it is read.
    ended: bool,
}

impl Default for Modal {
    /// GRBL's power-up state: `G0 G17 G90 G21 G94 G54 M5 M9`, no `F`, `S0`.
    fn default() -> Self {
        Self {
            motion: 0,
            plane: 17,
            incremental: false,
            arc_incremental: false,
            inches: false,
            inverse_time: false,
            work: 54,
            feed: None,
            power: 0.0,
            spindle: Spindle::Off,
            mist: false,
            flood: false,
            position: [None; 3],
            rapid_z: None,
            spin_up: None,
            started: false,
            tool: None,
            length_offset: false,
            cycle: None,
            return_to_r: false,
            path_tolerance: None,
            next_tool: None,
            ended: false,
        }
    }
}

/// Whose words a rebuild reads: a match on this picks the reader, there is no trait (ADR 3vpj
/// decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Reader {
    /// GRBL's words, today's rebuild.
    #[default]
    Grbl,
    /// The words `mill-linuxcnc` writes, with canned cycles, tools and the length offset.
    LinuxCnc,
    /// GRBL's words plus Smoothieware's own: `G4 S<s>` and `M600`.
    Smoothie,
    /// GRBL's words plus the Duet's own: `M453`, `G4 P<ms>` and `M226`.
    Duet,
}

impl From<crate::canonical::Family> for Reader {
    fn from(family: crate::canonical::Family) -> Self {
        match family {
            crate::canonical::Family::LinuxCnc => Self::LinuxCnc,
            crate::canonical::Family::Smoothie => Self::Smoothie,
            crate::canonical::Family::Duet => Self::Duet,
            crate::canonical::Family::Grbl | crate::canonical::Family::GrblHal => Self::Grbl,
        }
    }
}

/// Why the state before a line cannot be rebuilt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unrebuildable {
    /// A word the rebuild does not know, as the text spells it.
    Word(String),
    /// X or Y before the line is not given by the text (a job run from the head position).
    HeadPosition,
}

impl Unrebuildable {
    /// The cause in words for a restart from `line`.
    pub(crate) fn text(&self, line: u32) -> String {
        match self {
            Self::Word(word) => format!(
                "Cannot rebuild the state before line {}: {word}",
                crate::count::count(line)
            ),
            Self::HeadPosition => "Starts at the head position".to_owned(),
        }
    }
}

/// Which words a rebuild accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The groups the rebuild keeps and nothing else: the restart line of a laser, a foreign
    /// file, a job without a job map.
    Strict,
    /// Also the words of Curvyo's own change and probe lines, `G53`, `G38.2`, `G10 L2`/`L20`,
    /// `G43.1`, `G49`, `M6` and `T<n>` (`specs/x0k2-continue-job` adrs X3): used only to release
    /// a pass start the job map names, which lies after a change or a probe, never inside one.
    PassStart,
}

/// What a line's words do to the axis words it carries.
#[derive(Debug, Default, Clone, Copy)]
struct Reach {
    /// The axis words name a machine position, a probe leg or an offset: the axes they name are
    /// not known afterwards (`G53`, `G38.2`, `G10`).
    unknown: bool,
    /// The work Z moves under the head, so it is not known afterwards (`G49`).
    z_unknown: bool,
    /// The line is a `G10`, which the scoped rebuild takes only with `L2` or `L20`.
    g10: bool,
    /// The `L` word of the line.
    l: Option<f64>,
}

/// A G or M number times ten, when it is one (`G91.1` is 911).
fn code(value: &str) -> Option<u16> {
    let tenths = number(value)? * 10.0;
    let whole = tenths.round();
    let plain = (tenths - whole).abs() < 1e-9 && (0.0..=9_999.0).contains(&whole);
    plain.then(|| format!("{whole:.0}").parse().ok()).flatten()
}

/// The seconds of a line that is only `G4 P<seconds>` (GRBL's dwell).
fn dwell(words: &[(char, &str)]) -> Option<f64> {
    let is_g4 = |(l, v): &(char, &str)| *l == 'G' && code(v) == Some(40);
    let only = words.iter().all(|(l, _)| matches!(l, 'G' | 'P' | 'N'));
    let p = words.iter().find(|(l, _)| *l == 'P')?;
    let seconds = number(p.1)?;
    (only && words.iter().any(is_g4) && seconds.is_finite() && seconds >= 0.0).then_some(seconds)
}

/// The word as the stripped line spells it, for the cause.
fn spelled(letter: char, value: &str) -> String {
    format!("{letter}{value}")
}

impl Modal {
    /// Applies one G word; `Err` for a word outside the groups the rebuild keeps.
    fn g(&mut self, value: &str, scope: Scope, reach: &mut Reach) -> Result<(), ()> {
        let own = scope == Scope::PassStart;
        match code(value).ok_or(())? {
            // `G43.1`'s Z word is a length, not a place: the head's Z is not known afterwards.
            530 | 382 | 431 if own => reach.unknown = true,
            100 if own => {
                reach.unknown = true;
                reach.g10 = true;
            }
            490 if own => reach.z_unknown = true,
            0 => self.motion = 0,
            10 => self.motion = 1,
            20 => self.motion = 2,
            30 => self.motion = 3,
            800 => self.motion = 80,
            170 => self.plane = 17,
            180 => self.plane = 18,
            190 => self.plane = 19,
            900 => self.incremental = false,
            910 => self.incremental = true,
            911 => self.arc_incremental = true,
            200 => self.inches = true,
            210 => self.inches = false,
            930 => self.inverse_time = true,
            940 => self.inverse_time = false,
            c @ (540 | 550 | 560 | 570 | 580 | 590) => {
                let work = u8::try_from(c / 10).map_err(|_| ())?;
                if work != self.work {
                    // A clearance height of another frame says nothing about this one.
                    self.rapid_z = None;
                }
                self.work = work;
            }
            40 | 400 | 610 => {}
            _ => return Err(()),
        }
        Ok(())
    }

    /// Applies one M word.
    fn m(&mut self, value: &str, scope: Scope) -> Result<(), ()> {
        match code(value).ok_or(())? {
            60 if scope == Scope::PassStart => {}
            30 => {
                self.spindle = Spindle::Constant;
                self.started = true;
            }
            40 => {
                self.spindle = Spindle::Dynamic;
                self.started = true;
            }
            50 => self.spindle = Spindle::Off,
            70 => self.mist = true,
            80 => self.flood = true,
            90 => {
                self.mist = false;
                self.flood = false;
            }
            0 | 10 => {}
            _ => return Err(()),
        }
        Ok(())
    }

    /// Applies one stripped, non-empty line.
    fn line(&mut self, line: &str, scope: Scope) -> Result<(), Unrebuildable> {
        let refuse = |word: String| Unrebuildable::Word(word);
        if line.starts_with('$') {
            return if line == "$H" {
                Ok(())
            } else {
                Err(refuse(line.to_owned()))
            };
        }
        let words = words(line).ok_or_else(|| refuse(line.to_owned()))?;
        let follows_start = std::mem::take(&mut self.started);
        if follows_start && let Some(seconds) = dwell(&words) {
            self.spin_up = Some(seconds);
        }
        let mut axes: [Option<f64>; 3] = [None; 3];
        let mut reach = Reach::default();
        for (letter, value) in words {
            let word = || spelled(letter, value);
            match letter {
                'G' => self
                    .g(value, scope, &mut reach)
                    .map_err(|()| refuse(word()))?,
                'M' => self.m(value, scope).map_err(|()| refuse(word()))?,
                'N' => {}
                'T' if scope == Scope::PassStart => {
                    number(value).ok_or_else(|| refuse(word()))?;
                }
                'L' if scope == Scope::PassStart => {
                    reach.l = Some(number(value).ok_or_else(|| refuse(word()))?);
                }
                'X' | 'Y' | 'Z' => {
                    let at = match letter {
                        'X' => 0,
                        'Y' => 1,
                        _ => 2,
                    };
                    axes[at] = Some(number(value).ok_or_else(|| refuse(word()))?);
                }
                'F' => self.feed = Some(number(value).ok_or_else(|| refuse(word()))?),
                'S' => self.power = number(value).ok_or_else(|| refuse(word()))?,
                'I' | 'J' | 'K' | 'R' | 'P' => {
                    number(value).ok_or_else(|| refuse(word()))?;
                }
                _ => return Err(refuse(word())),
            }
        }
        if reach.g10 && !matches!(reach.l, Some(2.0 | 20.0)) {
            return Err(refuse("G10".to_owned()));
        }
        let scale = if self.inches { INCH } else { 1.0 };
        for (slot, axis) in self.position.iter_mut().zip(axes) {
            let Some(value) = axis.map(|v| v * scale) else {
                continue;
            };
            *slot = if reach.unknown {
                None
            } else if self.incremental {
                slot.map(|known| known + value)
            } else {
                Some(value)
            };
        }
        if reach.z_unknown {
            self.position[2] = None;
        }
        if self.motion == 0 && axes[2].is_some() && !reach.unknown && !reach.z_unknown {
            self.rapid_z = match (self.rapid_z, self.position[2]) {
                (Some(high), Some(z)) => Some(high.max(z)),
                (None, z) => z,
                (high, None) => high,
            };
        }
        Ok(())
    }
}

/// The state lines 1 to `line - 1` of `text` leave: comments, blank lines, `N` words and a `$H`
/// line are skipped, the last word of each group wins.
#[cfg(test)]
pub(crate) fn before(text: &str, line: u32) -> Result<Modal, Unrebuildable> {
    before_each(text, &[line], Scope::Strict).remove(0)
}

/// [`before`] for each of `lines` in one pass over the text, in the order given: a refused word
/// refuses every line after it, as it does one by one.
#[cfg(test)]
pub(crate) fn before_each(
    text: &str,
    lines: &[u32],
    scope: Scope,
) -> Vec<Result<Modal, Unrebuildable>> {
    before_each_for(Reader::Grbl, text, lines, scope)
}

/// [`before_each`] with the words of `reader`.
pub(crate) fn before_each_for(
    reader: Reader,
    text: &str,
    lines: &[u32],
    scope: Scope,
) -> Vec<Result<Modal, Unrebuildable>> {
    let all: Vec<&str> = text.lines().collect();
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&i| lines[i]);
    let mut out: Vec<Option<Result<Modal, Unrebuildable>>> = vec![None; lines.len()];
    let mut modal = Modal::default();
    let mut refused: Option<Unrebuildable> = None;
    let mut taken = 0;
    for i in order {
        let take = usize::try_from(lines[i].saturating_sub(1)).unwrap_or(usize::MAX);
        let upto = take.min(all.len());
        while taken < upto && refused.is_none() {
            let stripped = strip(all[taken]);
            let step = match reader {
                _ if stripped.is_empty() => Ok(()),
                Reader::Grbl => modal.line(&stripped, scope),
                Reader::LinuxCnc => linuxcnc::line(&mut modal, &stripped),
                Reader::Smoothie => plain::read(Reader::Smoothie, &mut modal, &stripped, scope),
                Reader::Duet => plain::read(Reader::Duet, &mut modal, &stripped, scope),
            };
            if let Err(cause) = step {
                refused = Some(cause);
            }
            taken += 1;
        }
        taken = taken.max(upto);
        out[i] = Some(match &refused {
            Some(cause) => Err(cause.clone()),
            None => finish(reader, &modal, &all, take),
        });
    }
    out.into_iter()
        .map(|r| r.unwrap_or(Err(Unrebuildable::HeadPosition)))
        .collect()
}

/// The checks of the state after the first `take` lines.
fn finish(
    reader: Reader,
    modal: &Modal,
    all: &[&str],
    take: usize,
) -> Result<Modal, Unrebuildable> {
    if modal.position[0].is_none() || modal.position[1].is_none() {
        return Err(Unrebuildable::HeadPosition);
    }
    if matches!(modal.motion, 2 | 3) {
        // GRBL refuses `G2`/`G3` without axis words, so the arc mode cannot be set on its own:
        // line n has to name its motion (Proposal).
        let at = all.get(take).map(|l| strip(l)).unwrap_or_default();
        let named = words(&at).is_some_and(|w| {
            w.iter()
                .any(|(l, v)| *l == 'G' && matches!(code(v), Some(0 | 10 | 20 | 30)))
        });
        if !named {
            return Err(Unrebuildable::Word(format!("G{}", modal.motion)));
        }
    }
    if reader == Reader::LinuxCnc
        && let Some(cycle) = &modal.cycle
    {
        // A cycle's `Z`, `R` and `Q` stand in the state, but an entry cannot write a cycle without
        // making the hole: line n has to name its own motion, as an arc does (Proposal).
        let at = all.get(take).map(|l| strip(l)).unwrap_or_default();
        if !linuxcnc::names_motion(&at) {
            return Err(Unrebuildable::Word(format!("G{}", cycle.code)));
        }
    }
    Ok(modal.clone())
}

/// The distance mode `line` leaves GRBL's parser in once taken: `Some(true)` when its last
/// `G90` or `G91` word is `G91`, `Some(false)` for `G90`, `None` when it has neither (a `$` line
/// such as `$J=G91 ...` is not a G-code block, `G91.1` is the arc mode).
#[must_use]
pub fn distance_word(line: &str) -> Option<bool> {
    let stripped = strip(line);
    if stripped.starts_with('$') {
        return None;
    }
    words(&stripped)?
        .iter()
        .rev()
        .filter(|(letter, _)| *letter == 'G')
        .find_map(|(_, value)| match code(value) {
            Some(900) => Some(false),
            Some(910) => Some(true),
            _ => None,
        })
}

/// The work X and Y where the first burning move of a laser text begins, or where it ends when
/// the text gives no start: the first line with an X or Y word that moves with the laser on and
/// `S` above 0 (`specs/x0k2-continue-job` adrs X11). `None` when no line burns, a word cannot be
/// read, or the text does not give the position.
pub(crate) fn first_burn(text: &str) -> Option<[f64; 2]> {
    let mut modal = Modal::default();
    for raw in text.lines() {
        let line = strip(raw);
        if line.is_empty() || line == "$H" {
            continue;
        }
        let before = modal.position;
        modal.line(&line, Scope::Strict).ok()?;
        let axis = words(&line)?
            .iter()
            .any(|(letter, _)| matches!(letter, 'X' | 'Y'));
        let fires =
            matches!(modal.motion, 1..=3) && modal.spindle != Spindle::Off && modal.power > 0.0;
        if axis && fires {
            // Nothing was known before the move (the job burns from its first line): the move's
            // own end is a mark the job burned (adrs X11, 2026-12-23).
            let at = match (before[0], before[1]) {
                (Some(x), Some(y)) => [x, y],
                _ => [modal.position[0]?, modal.position[1]?],
            };
            return Some(at);
        }
    }
    None
}

pub(crate) mod linuxcnc;
#[cfg(test)]
mod linuxcnc_tests;
mod plain;
#[cfg(test)]
mod plain_tests;
#[cfg(test)]
mod tests;
