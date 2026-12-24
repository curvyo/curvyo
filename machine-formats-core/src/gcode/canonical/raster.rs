//! The raster line of E5 (ADR bw87 decision 6): `(curvyo raster N)` followed by exactly N blocks
//! `G1 X Y S`, the first of them alone allowed an `F`. The stretches lie on one straight line,
//! within 1 micrometre, and the distance along it grows at every stretch.

use super::RASTER_MARKER;
use super::block::per_mille;
use super::lex::lex;
use super::parse::State;
use super::program::{Instruction, JobMode, RasterRun, head_after};
use super::refusal::{Reason, Refusal};
use super::units::{Feed, Length, PerMille, spell};

impl State {
    /// The raster line whose marker is on line `number`: the instruction and how many lines after
    /// the marker it used. `following` are the lines after the marker, the first of them is line
    /// `next + 1`.
    #[allow(clippy::many_single_char_names)] // invariant: the words of a raster block
    pub(super) fn raster(
        &mut self,
        number: u32,
        count: usize,
        following: &[&str],
        next: usize,
    ) -> Result<(Instruction, usize), Refusal> {
        let marker = format!("{RASTER_MARKER} {count})");
        let refuse = |word: &str, reason: Reason| Refusal::new(number, word, reason);
        if self.mode != JobMode::Laser {
            return Err(refuse(
                &marker,
                Reason::NotInMode(marker.clone(), JobMode::Spindle),
            ));
        }
        if count == 0 {
            return Err(refuse(&marker, Reason::RasterEmpty));
        }
        let start = self.head;
        let mut at = [start[0], start[1]];
        let mut feed = self.feed;
        let mut runs: Vec<RasterRun> = Vec::new();
        for i in 0..count {
            let own = u32::try_from(next + 1 + i).unwrap_or(u32::MAX);
            let line = match following.get(i) {
                Some(source) if !source.bytes().all(|b| b == b' ') => lex(own, source)?,
                _ => return Err(refuse(&marker, Reason::RasterCount(i, count))),
            };
            // a line without a `G1` is no block of the raster line
            if !line
                .words
                .iter()
                .any(|w| w.letter == 'G' && w.grid == Some(1_000))
            {
                return Err(refuse(&marker, Reason::RasterCount(i, count)));
            }
            if let Some(w) = line.words.iter().find(|w| w.grid.is_none()) {
                let reason = if w.text.is_empty() {
                    Reason::NoNumber(w.letter.to_string())
                } else {
                    Reason::NotANumber(w.text.clone())
                };
                return Err(Refusal::new(own, w.spelled(), reason));
            }
            let (mut x, mut y, mut s, mut f, mut g) = (None, None, None, None, false);
            for w in &line.words {
                let grid = w.grid.unwrap_or(0);
                match (w.letter, i) {
                    ('G', _) if grid == 1_000 && !g => g = true,
                    ('X', _) if x.is_none() => x = Some(grid),
                    ('Y', _) if y.is_none() => y = Some(grid),
                    ('S', _) if s.is_none() => s = Some(grid),
                    ('F', 0) if f.is_none() && grid >= 0 => f = Some(grid),
                    _ => return Err(refuse(&w.spelled(), Reason::RasterWord(w.spelled()))),
                }
            }
            let need = |letter: char| refuse("G1", Reason::NeedsWord("G1".to_owned(), letter));
            let (x, y, s) = (
                x.ok_or_else(|| need('X'))?,
                y.ok_or_else(|| need('Y'))?,
                s.ok_or_else(|| need('S'))?,
            );
            if let Some(f) = f {
                feed = Some(Feed(f));
            }
            if self.relative {
                at = [at[0] + x, at[1] + y];
            } else {
                at = [x, y];
            }
            let power = per_mille(own, s, &format!("S{}", spell(s)))?;
            runs.push(RasterRun {
                to: [Length(at[0]), Length(at[1])],
                power: PerMille(power),
            });
        }
        check_line(&start, &runs).map_err(|reason| refuse(&marker, reason))?;
        self.feed = feed;
        self.power = runs.last().map_or(self.power, |r| r.power);
        self.moved = true;
        self.cycle = None;
        let instruction = Instruction::RasterLine { feed, runs };
        self.head = head_after(self.head, &instruction);
        Ok((instruction, count))
    }
}

/// Whether the stretches lie on one line from `start` to the last end and the distance along it
/// grows at every stretch.
fn check_line(start: &[i64; 3], runs: &[RasterRun]) -> Result<(), Reason> {
    let origin = [i128::from(start[0]), i128::from(start[1])];
    let rel = |r: &RasterRun| {
        [
            i128::from(r.to[0].0) - origin[0],
            i128::from(r.to[1].0) - origin[1],
        ]
    };
    let Some(last) = runs.last().map(rel) else {
        return Ok(());
    };
    let length2 = last[0] * last[0] + last[1] * last[1];
    if length2 == 0 {
        // nothing moves along a line of no length
        return Err(Reason::RasterGoesBack);
    }
    // the distance of an end from the line is |cross| / length: at most 1 µm
    for run in runs {
        let p = rel(run);
        let cross = p[0] * last[1] - p[1] * last[0];
        if cross * cross > length2 {
            return Err(Reason::RasterNotStraight);
        }
    }
    let mut along = 0_i128;
    for run in runs {
        let p = rel(run);
        let t = p[0] * last[0] + p[1] * last[1];
        if t <= along {
            return Err(Reason::RasterGoesBack);
        }
        along = t;
    }
    Ok(())
}

/// Whether `runs`, entered from `start` (X and Y), are the stretches of one raster line (E5): on one
/// straight line within 1 micrometre and growing along it.
#[must_use]
pub fn raster_is_line(start: [i64; 2], runs: &[RasterRun]) -> bool {
    !runs.is_empty() && check_line(&[start[0], start[1], 0], runs).is_ok()
}
