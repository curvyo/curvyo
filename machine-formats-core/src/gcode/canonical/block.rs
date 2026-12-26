//! One block of the canonical text as an instruction (ADR bw87 decision 4): the closed table of
//! words, the once-per-program words, the words read then dropped, the words refused by name.

use super::lex::{Line, Word};
use super::marker_word;
use super::parse::{State, Warning};
use super::program::{Axes, Coolant, DrillHole, Instruction, JobMode, OutputWord, head_after};
use super::refusal::{Reason, Refusal};
use super::units::{Dwell, Feed, Length, Level, PerMille, Speed, ToolNo, spell, whole_of};

/// The name of a `G` or `M` word as the refusals write it: `G91.1`, `M6`.
fn name(letter: char, grid: i64) -> String {
    format!("{letter}{}", spell(grid))
}

/// The words of a line, taken one by one; what is left over is refused.
struct Words<'a> {
    words: &'a mut Vec<Word>,
    line: u32,
}

impl Words<'_> {
    /// The first unused word of `letter`, marked used.
    fn take(&mut self, letter: char) -> Option<&Word> {
        let w = self
            .words
            .iter_mut()
            .find(|w| !w.used && w.letter == letter)?;
        w.used = true;
        Some(&*w)
    }

    fn grid(&mut self, letter: char) -> Option<i64> {
        self.take(letter).and_then(|w| w.grid)
    }

    fn has(&self, letter: char) -> bool {
        self.words.iter().any(|w| !w.used && w.letter == letter)
    }

    fn need(&mut self, code: &str, letter: char) -> Result<i64, Refusal> {
        self.grid(letter).ok_or_else(|| {
            Refusal::new(self.line, code, Reason::NeedsWord(code.to_owned(), letter))
        })
    }

    /// The first word nothing took.
    fn left_over(&self) -> Option<&Word> {
        self.words.iter().find(|w| !w.used)
    }
}

/// The whole per mille of a laser `S`; refused outside 0 to 1000.
pub(super) fn per_mille(line: u32, grid: i64, spelled: &str) -> Result<u16, Refusal> {
    u16::try_from(whole_of(grid))
        .ok()
        .filter(|&v| v <= 1000)
        .ok_or_else(|| {
            let range = Reason::OutOfRange(spelled.to_owned(), "0 to 1000".to_owned());
            Refusal::new(line, spelled, range)
        })
}

/// What a block is, by the words that decide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Motion(i64),
    Dwell,
    Cycle(i64),
    M(i64),
}

impl State {
    fn at(&self, line: u32, word: &str, reason: Reason) -> Refusal {
        let _ = self;
        Refusal::new(line, word, reason)
    }

    fn not_taken(&self, line: u32, word: &str) -> Refusal {
        self.at(line, word, Reason::NotTaken(word.to_owned()))
    }

    /// A once-per-program word of `group` (0 units, 1 distance, 2 plane, 3 feed mode, 4 arc
    /// distance, 5 offset).
    fn once(&mut self, line: u32, group: usize, word: &str) -> Result<(), Refusal> {
        if self.moved {
            return Err(self.at(line, word, Reason::AfterFirstMove(word.to_owned())));
        }
        if self.given[group] {
            return Err(self.at(line, word, Reason::GivenTwice(word.to_owned())));
        }
        self.given[group] = true;
        Ok(())
    }

    /// The instruction a line of words makes, `None` for a line that only sets the preamble.
    pub(super) fn block(&mut self, mut line: Line) -> Result<Option<Instruction>, Refusal> {
        let n = line.number;
        // the words in order: a malformed number or an O-word is the first refusal by position
        for w in &line.words {
            if w.letter == 'O' {
                return Err(self.not_taken(n, &w.spelled()));
            }
            if w.grid.is_none() {
                let reason = if w.text.is_empty() {
                    Reason::NoNumber(w.letter.to_string())
                } else {
                    Reason::NotANumber(w.text.clone())
                };
                return Err(self.at(n, &w.spelled(), reason));
            }
        }
        if let Some(c) = line.comments.iter().find(|c| {
            let t = c.trim();
            t == marker_word() || t.starts_with(&format!("{} ", marker_word()))
        }) {
            let t = c.trim().to_owned();
            return Err(self.at(n, &format!("({t})"), Reason::UnknownExtension(t)));
        }
        if self.ended {
            let first = line.words.first().map(Word::spelled).unwrap_or_default();
            return Err(self.at(n, &first, Reason::AfterEnd(first.clone())));
        }
        let mut words = Words {
            words: &mut line.words,
            line: n,
        };
        let mut class: Option<Class> = None;
        let mut retract = false;
        let mut m_seen = false;
        // the words in order: the first refusal by position wins
        for k in 0..words.words.len() {
            let (letter, grid) = {
                let w = &words.words[k];
                (w.letter, w.grid.unwrap_or(0))
            };
            match letter {
                'G' => {
                    words.words[k].used = true;
                    self.g_word(&mut words, grid, &mut class, &mut retract)?;
                }
                'M' => {
                    words.words[k].used = true;
                    let code = name('M', grid);
                    if m_seen {
                        return Err(self.at(n, &code, Reason::OneMWord));
                    }
                    if class.is_some() {
                        return Err(self.not_taken(n, &code));
                    }
                    m_seen = true;
                    self.m_check(n, grid, &code)?;
                    class = Some(Class::M(grid));
                }
                _ => {}
            }
        }
        if retract && !matches!(class, Some(Class::Cycle(_))) {
            let needs = Reason::Needs("G98".to_owned(), "G81 or G83 on the same line".to_owned());
            return Err(self.at(n, "G98", needs));
        }
        let instruction = self.instruction(&mut words, class)?;
        if let Some(w) = words.left_over() {
            return Err(self.left_over(n, w.letter, &w.spelled(), class));
        }
        if let Some(instruction) = &instruction {
            self.head = head_after(self.head, instruction);
        }
        Ok(instruction)
    }

    /// The refusal of a word nothing took: the word the line lacks, when it is one.
    fn left_over(&self, n: u32, letter: char, spelled: &str, class: Option<Class>) -> Refusal {
        let needs = |what: &str| Reason::Needs(spelled.to_owned(), what.to_owned());
        let reason = match (letter, class) {
            ('X' | 'Y' | 'Z', _) => needs("G0, G1, G2 or G3 on the same line"),
            ('S', Some(Class::Motion(1_000))) if self.mode == JobMode::Spindle => {
                needs("M3 or M4 on the same line")
            }
            _ => Reason::NotTaken(spelled.to_owned()),
        };
        self.at(n, spelled, reason)
    }

    fn g_word(
        &mut self,
        words: &mut Words<'_>,
        grid: i64,
        class: &mut Option<Class>,
        retract: &mut bool,
    ) -> Result<(), Refusal> {
        let n = words.line;
        let code = name('G', grid);
        let mut set = |c: Class, this: &Self| {
            if class.is_some() {
                return Err(this.at(n, &code, Reason::SecondMotion(code.clone())));
            }
            *class = Some(c);
            Ok(())
        };
        match grid {
            0 | 1_000 | 2_000 | 3_000 => set(Class::Motion(grid), self)?,
            4_000 => set(Class::Dwell, self)?,
            81_000 | 83_000 => set(Class::Cycle(grid), self)?,
            98_000 => *retract = true,
            80_000 => {
                self.cycle = None;
                self.warn(n, &code);
            }
            40_000 | 49_000 => self.warn(n, &code),
            43_000 => {
                words.take('H');
                self.warn(n, &code);
            }
            64_000 => {
                words.take('P');
                self.warn(n, &code);
            }
            21_000 => self.once(n, 0, &code)?,
            90_000 => self.once(n, 1, &code)?,
            91_000 => {
                self.once(n, 1, &code)?;
                self.relative = true;
            }
            17_000 => self.once(n, 2, &code)?,
            94_000 => self.once(n, 3, &code)?,
            91_100 => self.once(n, 4, &code)?,
            54_000 => {
                self.once(n, 5, &code)?;
                self.work_offset = true;
            }
            10_000 => {
                let l20 = words
                    .words
                    .iter()
                    .any(|w| w.letter == 'L' && w.grid == Some(20_000));
                return Err(self.not_taken(n, if l20 { "G10 L20" } else { "G10" }));
            }
            _ => return Err(self.not_taken(n, &code)),
        }
        Ok(())
    }

    fn warn(&mut self, line: u32, word: &str) {
        self.warnings.push(Warning {
            line,
            word: word.to_owned(),
        });
    }

    /// The refusals of an `M` word that do not depend on the rest of the line.
    fn m_check(&self, n: u32, grid: i64, code: &str) -> Result<(), Refusal> {
        let ok = grid % 1000 == 0
            && matches!(
                grid / 1000,
                0 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 30 | 62..=65 | 67 | 68
            );
        if !ok {
            return Err(self.not_taken(n, code));
        }
        if grid == 7_000 && self.mode == JobMode::Laser {
            return Err(self.at(n, code, Reason::NotInMode(code.to_owned(), JobMode::Laser)));
        }
        Ok(())
    }

    fn instruction(
        &mut self,
        words: &mut Words<'_>,
        class: Option<Class>,
    ) -> Result<Option<Instruction>, Refusal> {
        let n = words.line;
        let tool = words
            .words
            .iter()
            .find(|w| w.letter == 'T')
            .map(Word::spelled);
        if let Some(tool) = &tool
            && !matches!(class, Some(Class::M(6_000)))
        {
            return Err(self.at(n, tool, Reason::NeedsM6(tool.clone())));
        }
        match class {
            Some(Class::Motion(code)) => self.motion(words, code).map(Some),
            Some(Class::Dwell) => {
                let p = words.need("G4", 'P')?;
                if p < 0 {
                    return Err(self.not_taken(n, &format!("P{}", spell(p))));
                }
                Ok(Some(Instruction::Dwell(Dwell(p))))
            }
            Some(Class::Cycle(code)) => self.cycle_block(words, code).map(Some),
            Some(Class::M(code)) => self.m_block(words, code).map(Some),
            None => Ok(self.bare_hole(words)),
        }
    }

    /// The target of a move: the axes named, absolute (a `G91` value is added to the head).
    fn target(&self, words: &mut Words<'_>) -> Axes {
        let mut values = [None; 3];
        for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if let Some(v) = words.grid(letter) {
                values[k] = Some(Length(if self.relative { self.head[k] + v } else { v }));
            }
        }
        Axes::from_array(values)
    }

    fn feed_word(&mut self, words: &mut Words<'_>) -> Result<Option<Feed>, Refusal> {
        if let Some(w) = words.words.iter().find(|w| !w.used && w.letter == 'F') {
            let (grid, spelled) = (w.grid.unwrap_or(0), w.spelled());
            if grid < 0 {
                return Err(self.not_taken(words.line, &spelled));
            }
            words.take('F');
            self.feed = Some(Feed(grid));
        }
        Ok(self.feed)
    }

    fn motion(&mut self, words: &mut Words<'_>, code: i64) -> Result<Instruction, Refusal> {
        let to = self.target(words);
        let instruction = match code {
            0 => Instruction::Traverse(to),
            1_000 => {
                let feed = self.feed_word(words)?;
                let power = if self.mode == JobMode::Laser {
                    if let Some(s) = Self::power_word(words)? {
                        self.power = s;
                    }
                    Some(self.power)
                } else {
                    None
                };
                Instruction::Feed { to, feed, power }
            }
            _ => {
                let n = words.line;
                let (Some(i), Some(j)) = (words.grid('I'), words.grid('J')) else {
                    return Err(self.at(n, &name('G', code), Reason::NeedsIJ(name('G', code))));
                };
                let feed = self.feed_word(words)?;
                let centre = [Length(self.head[0] + i), Length(self.head[1] + j)];
                Instruction::Arc {
                    to,
                    centre,
                    clockwise: code == 2_000,
                    feed,
                }
            }
        };
        self.moved = true;
        self.cycle = None;
        Ok(instruction)
    }

    /// The `S` of a laser block in whole per mille.
    fn power_word(words: &mut Words<'_>) -> Result<Option<PerMille>, Refusal> {
        let Some(w) = words.words.iter().find(|w| !w.used && w.letter == 'S') else {
            return Ok(None);
        };
        let (grid, spelled) = (w.grid.unwrap_or(0), w.spelled());
        let value = per_mille(words.line, grid, &spelled)?;
        words.take('S');
        Ok(Some(PerMille(value)))
    }

    #[allow(clippy::many_single_char_names)] // invariant: the cycle's words are X, Y, Z, R, Q, F
    fn cycle_block(&mut self, words: &mut Words<'_>, code: i64) -> Result<Instruction, Refusal> {
        let n = words.line;
        let code_name = name('G', code);
        if self.mode == JobMode::Laser {
            return Err(self.at(
                n,
                &code_name,
                Reason::NotInMode(code_name.clone(), JobMode::Laser),
            ));
        }
        if self.relative {
            return Err(self.not_taken(n, &format!("{code_name} under G91")));
        }
        let x = words.need(&code_name, 'X')?;
        let y = words.need(&code_name, 'Y')?;
        let z = words.need(&code_name, 'Z')?;
        let r = words.need(&code_name, 'R')?;
        let peck = if code == 83_000 {
            Some(Length(words.need(&code_name, 'Q')?))
        } else {
            None
        };
        if r <= z {
            let what = "R above Z".to_owned();
            return Err(self.at(n, &code_name, Reason::Needs(code_name.clone(), what)));
        }
        let feed = self.feed_word(words)?;
        let hole = DrillHole {
            at: [Length(x), Length(y)],
            bottom: Length(z),
            retract: Length(r),
            peck,
            feed,
        };
        self.cycle = Some(hole);
        self.moved = true;
        Ok(Instruction::Drill(hole))
    }

    /// A block of `X` and `Y` only while a cycle is active: the next hole.
    fn bare_hole(&mut self, words: &mut Words<'_>) -> Option<Instruction> {
        let cycle = self.cycle?;
        if !(words.has('X') || words.has('Y')) {
            return None;
        }
        let x = words.grid('X').unwrap_or(cycle.at[0].0);
        let y = words.grid('Y').unwrap_or(cycle.at[1].0);
        let hole = DrillHole {
            at: [Length(x), Length(y)],
            ..cycle
        };
        self.cycle = Some(hole);
        Some(Instruction::Drill(hole))
    }

    fn m_block(&mut self, words: &mut Words<'_>, code: i64) -> Result<Instruction, Refusal> {
        let n = words.line;
        let code_name = name('M', code);
        self.cycle = None;
        let laser = self.mode == JobMode::Laser;
        Ok(match code / 1_000 {
            0 => Instruction::Pause,
            2 | 30 => {
                self.ended = true;
                Instruction::End
            }
            3 | 4 => {
                let reverse = code == 4_000;
                if laser {
                    if let Some(s) = words.grid('S')
                        && whole_of(s) != 0
                    {
                        return Err(self.not_taken(n, &format!("{code_name} S{}", spell(s))));
                    }
                    self.power = PerMille(0);
                    Instruction::LaserArm { dynamic: reverse }
                } else {
                    if let Some(s) = words.grid('S') {
                        let rpm = u32::try_from(whole_of(s))
                            .map_err(|_| self.not_taken(n, &format!("S{}", spell(s))))?;
                        self.speed = Some(Speed(rpm));
                    }
                    let speed = self.speed.ok_or_else(|| {
                        self.at(n, &code_name, Reason::NeedsWord(code_name.clone(), 'S'))
                    })?;
                    Instruction::SpindleOn { reverse, speed }
                }
            }
            5 => Instruction::SpindleOff,
            6 => {
                let t = words
                    .need("M6", 'T')
                    .map_err(|_| self.at(n, "M6", Reason::NeedsWord("M6".to_owned(), 'T')))?;
                let number = (t % 1000 == 0)
                    .then(|| u16::try_from(t / 1000).ok())
                    .flatten()
                    .filter(|t| (1..=9999).contains(t))
                    .ok_or_else(|| {
                        let word = format!("T{}", spell(t));
                        let range = Reason::OutOfRange(word.clone(), "1 to 9999".to_owned());
                        self.at(n, &word, range)
                    })?;
                if laser {
                    return Err(self.at(
                        n,
                        &format!("T{number}"),
                        Reason::NotInMode(format!("T{number}"), JobMode::Laser),
                    ));
                }
                Instruction::ToolChange {
                    tool: ToolNo(number),
                    safe_z: None,
                }
            }
            7 => Instruction::Coolant(Coolant::Mist),
            8 => Instruction::Coolant(Coolant::Flood),
            9 => Instruction::Coolant(Coolant::Off),
            _ => {
                // invariant: `m_check` let only 62 to 65, 67 and 68 through
                let word = OutputWord::of_code(u8::try_from(code / 1_000).unwrap_or(0))
                    .ok_or_else(|| self.not_taken(n, &code_name))?;
                let letter = if word.analog() { 'E' } else { 'P' };
                let index = words.need(&code_name, letter)?;
                let index = (index % 1000 == 0)
                    .then(|| u16::try_from(index / 1000).ok())
                    .flatten()
                    .ok_or_else(|| self.not_taken(n, &format!("{letter}{}", spell(index))))?;
                let level = if word.analog() {
                    Some(Level(words.need(&code_name, 'Q')?))
                } else {
                    None
                };
                Instruction::Output { word, index, level }
            }
        })
    }
}
