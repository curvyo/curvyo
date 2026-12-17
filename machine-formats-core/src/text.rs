//! The canonical program's text: an RS274/NGC subset in the LinuxCNC spelling with the declared
//! Curvyo extensions (spec bkdk E1 to E4, and E5 the raster line), written and parsed.

use std::fmt::Write as _;

use crate::program::{
    Axes, DrillHole, Instruction, JobMode, LogicalOutput, Mm, MmMin, PerMille, Positioning,
    Program, RasterRun,
};

/// The version of the canonical form (E1).
pub const VERSION: u32 = 1;

/// Why a program has no text or a text no program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextError {
    /// The 1-based line (0: the program, not a line).
    pub line: usize,
    /// The word or thing refused.
    pub what: String,
}

impl TextError {
    fn at(line: usize, what: impl Into<String>) -> Self {
        Self {
            line,
            what: what.into(),
        }
    }
}

/// A number with the shortest spelling that reads back to the same `f64`.
fn num(v: f64) -> String {
    let text = format!("{v}");
    if text == "-0" { "0".to_owned() } else { text }
}

/// Micrometres as mm with at most three decimals (the relative spelling's grid).
fn um_text(um: i64) -> String {
    let sign = if um < 0 { "-" } else { "" };
    let a = um.unsigned_abs();
    let (whole, frac) = (a / 1000, a % 1000);
    if frac == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{frac:03}")
            .trim_end_matches('0')
            .to_owned()
    }
}

fn um(v: f64) -> i64 {
    // invariant: coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let n = (v * 1000.0).round() as i64;
    n
}

/// Where the text's head is, for the incremental words (`I J`, and everything under `G91`).
#[derive(Default)]
struct Head {
    at: [f64; 3],
    /// Under `G91`, in µm.
    um: [i64; 3],
}

/// The text of `program`.
///
/// # Errors
/// [`TextError`] for something the subset cannot spell: a comment holding `(` or `)`, a burn at
/// power 0, an arc under `G91`.
pub fn write(program: &Program) -> Result<String, TextError> {
    let relative = program.positioning == Positioning::Relative;
    let mode = match program.mode {
        JobMode::Laser => "laser",
        JobMode::Spindle => "spindle",
    };
    let mut out = format!("(curvyo canonical {VERSION} {mode})\n");
    for line in &program.header {
        out.push_str(&comment(line, 0)?);
        out.push('\n');
    }
    out.push_str(if relative {
        "G21 G91 G17 G94\n"
    } else {
        "G21 G90 G17 G94\n"
    });
    let mut head = Head::default();
    let laser = program.mode == JobMode::Laser;
    for (index, i) in program.body.iter().enumerate() {
        block(&mut out, i, laser, relative, &mut head)
            .map_err(|what| TextError::at(index, what))?;
        out.push('\n');
    }
    Ok(out)
}

fn comment(text: &str, _line: usize) -> Result<String, TextError> {
    Ok(format!("({})", comment_text(text)))
}

/// A comment as the text spells it: `(` and `)` become `_`, as every dialect writes them.
#[must_use]
pub fn comment_text(text: &str) -> String {
    text.replace(['(', ')'], "_")
}

/// The axis words of a target: absolute, or the µm deltas under `G91`.
fn axis_words(out: &mut String, to: &Axes, relative: bool, head: &mut Head) {
    for (k, (letter, v)) in [('X', to.x), ('Y', to.y), ('Z', to.z)]
        .into_iter()
        .enumerate()
    {
        let Some(v) = v else { continue };
        if relative {
            let target = um(v.0);
            let _ = write!(out, " {letter}{}", um_text(target - head.um[k]));
            head.um[k] = target;
        } else {
            let _ = write!(out, " {letter}{}", num(v.0));
        }
        head.at[k] = v.0;
    }
}

fn block(
    out: &mut String,
    i: &Instruction,
    laser: bool,
    relative: bool,
    head: &mut Head,
) -> Result<(), String> {
    match i {
        Instruction::Comment(text) => {
            out.push_str(&comment(text, 0).map_err(|e| e.what)?);
        }
        Instruction::Traverse(to) => {
            out.push_str("G0");
            axis_words(out, to, relative, head);
        }
        Instruction::Feed { to, feed, power } => {
            out.push_str("G1");
            axis_words(out, to, relative, head);
            if let Some(f) = feed {
                let _ = write!(out, " F{}", num(f.0));
            }
            if laser {
                match power {
                    None => out.push_str(" S0"),
                    Some(PerMille(0)) => return Err("a burn at power 0".to_owned()),
                    Some(p) => {
                        let _ = write!(out, " S{}", p.0);
                    }
                }
            } else if power.is_some() {
                return Err("a laser power in a spindle program".to_owned());
            }
        }
        Instruction::Arc {
            to,
            cx,
            cy,
            clockwise,
            feed,
        } => {
            if relative {
                return Err("an arc under G91".to_owned());
            }
            let (i, j) = (cx.0 - head.at[0], cy.0 - head.at[1]);
            out.push_str(if *clockwise { "G2" } else { "G3" });
            axis_words(out, to, false, head);
            let _ = write!(out, " I{} J{}", num(i), num(j));
            if let Some(f) = feed {
                let _ = write!(out, " F{}", num(f.0));
            }
        }
        Instruction::RasterLine { feed, runs } => {
            // E5: the marker names how many stretch blocks follow.
            let _ = write!(out, "(curvyo raster {})", runs.len());
            for (k, run) in runs.iter().enumerate() {
                out.push_str("\nG1");
                axis_words(out, &Axes::xy(run.x.0, run.y.0), relative, head);
                if k == 0 {
                    let _ = write!(out, " F{}", num(feed.0));
                }
                let _ = write!(out, " S{}", run.power.0);
            }
        }
        Instruction::Dwell(s) => {
            let _ = write!(out, "G4 P{}", num(*s));
        }
        Instruction::Drill(h) => {
            let code = if h.peck.is_some() { "G83" } else { "G81" };
            let _ = write!(
                out,
                "G98 {code} X{} Y{} Z{} R{}",
                num(h.x.0),
                num(h.y.0),
                num(h.bottom.0),
                num(h.retract.0)
            );
            if let Some(q) = h.peck {
                let _ = write!(out, " Q{}", num(q.0));
            }
            if let Some(f) = h.feed {
                let _ = write!(out, " F{}", num(f.0));
            }
            head.at[0] = h.x.0;
            head.at[1] = h.y.0;
        }
        Instruction::ToolChange { tool } => {
            let _ = write!(out, "T{tool} M6");
        }
        Instruction::SpindleOn(rpm) => {
            let _ = write!(out, "M3 S{rpm}");
        }
        Instruction::SpindleOff => out.push_str("M5"),
        Instruction::LaserArm { dynamic } => {
            out.push_str(if *dynamic { "M4 S0" } else { "M3 S0" });
        }
        Instruction::AirAssist(on) => out.push_str(if *on { "M8" } else { "M9" }),
        Instruction::Output {
            output: LogicalOutput::AirPump,
            percent,
        } => {
            let _ = write!(out, "M67 E0 Q{percent}");
        }
        Instruction::Pause(text) => {
            out.push_str("M0 ");
            out.push_str(&comment(text, 0).map_err(|e| e.what)?);
        }
        Instruction::End => out.push_str("M2"),
    }
    Ok(())
}

/// One block's words: letter and number text, and its comment.
struct Words<'a> {
    words: Vec<(char, &'a str)>,
    comment: Option<&'a str>,
}

impl Words<'_> {
    fn get(&self, letter: char) -> Option<&str> {
        self.words
            .iter()
            .find(|(l, _)| *l == letter)
            .map(|(_, v)| *v)
    }

    fn codes(&self, letter: char) -> Vec<&str> {
        self.words
            .iter()
            .filter(|(l, _)| *l == letter)
            .map(|(_, v)| *v)
            .collect()
    }
}

/// The words of `line`; `Err` names what the subset refuses (O-words, parameters, expressions).
fn words(line: &str) -> Result<Words<'_>, String> {
    let (code, comment) = match line.find('(') {
        Some(at) => {
            let end = line[at..]
                .find(')')
                .ok_or_else(|| "an unclosed comment".to_owned())?;
            if !line[at + end + 1..].trim().is_empty() {
                return Err("words after a comment".to_owned());
            }
            (&line[..at], Some(&line[at + 1..at + end]))
        }
        None => (line, None),
    };
    if code.contains(';') {
        return Err("a semicolon comment".to_owned());
    }
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let mut k = 0;
    while k < bytes.len() {
        let c = bytes[k] as char;
        if c.is_ascii_whitespace() {
            k += 1;
            continue;
        }
        if c == '#' || c == '[' || c == 'O' || c == 'o' {
            return Err(format!(
                "{c}: parameters, expressions and O-words are refused"
            ));
        }
        if !c.is_ascii_alphabetic() {
            return Err(format!("{c}"));
        }
        let start = k + 1;
        let mut end = start;
        while end < bytes.len() && matches!(bytes[end] as char, '0'..='9' | '.' | '-' | '+') {
            end += 1;
        }
        if end == start {
            return Err(format!("{c} without a number"));
        }
        out.push((c.to_ascii_uppercase(), &code[start..end]));
        k = end;
    }
    Ok(Words {
        words: out,
        comment,
    })
}

fn number(v: &str) -> Result<f64, String> {
    v.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("number {v}"))
}

/// The parser's modal state.
struct Parse {
    mode: JobMode,
    relative: Option<bool>,
    /// The last motion word (0 to 3) or a canned cycle (81, 83).
    motion: Option<u16>,
    feed: Option<f64>,
    head: Head,
    /// The last drill block, for the modal holes after it.
    drill: Option<DrillHole>,
    /// Words read and dropped (the spec's warnings).
    dropped: Vec<String>,
}

/// A parsed text: the program and the words read and dropped with a warning (`G64`, `G43`,
/// `G40`, `G49`, `G80`, `G54`).
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    /// The program.
    pub program: Program,
    /// The dropped words, with their lines.
    pub dropped: Vec<String>,
}

/// The program of `text`.
///
/// # Errors
/// [`TextError`] with the line of the first thing the subset refuses, or a text without its E1
/// header line.
pub fn parse(text: &str) -> Result<Parsed, TextError> {
    let mut lines = text.lines().enumerate().map(|(k, l)| (k + 1, l.trim()));
    let mode = match lines.next() {
        Some((_, first)) => match first {
            "(curvyo canonical 1 laser)" => JobMode::Laser,
            "(curvyo canonical 1 spindle)" => JobMode::Spindle,
            _ => {
                return Err(TextError::at(
                    1,
                    "no (curvyo canonical 1 laser|spindle) line",
                ));
            }
        },
        None => return Err(TextError::at(0, "an empty text")),
    };
    let mut p = Parse {
        mode,
        relative: None,
        motion: None,
        feed: None,
        head: Head::default(),
        drill: None,
        dropped: Vec::new(),
    };
    let mut header = Vec::new();
    let mut body = Vec::new();
    let mut in_header = true;
    let lines: Vec<(usize, &str)> = lines.filter(|(_, l)| !l.is_empty()).collect();
    let mut k = 0;
    while k < lines.len() {
        let (n, line) = lines[k];
        k += 1;
        let w = words(line).map_err(|what| TextError::at(n, what))?;
        if w.words.is_empty() {
            let text = w.comment.unwrap_or_default();
            if in_header {
                header.push(text.to_owned());
            } else if let Some(count) = text.strip_prefix("curvyo raster ") {
                let count: usize = count
                    .parse()
                    .map_err(|_| TextError::at(n, "raster count"))?;
                let runs = &lines[k..(k + count).min(lines.len())];
                k += count;
                body.push(p.raster(runs).map_err(|(l, what)| TextError::at(l, what))?);
            } else if text.starts_with("curvyo") {
                return Err(TextError::at(n, format!("unknown extension ({text})")));
            } else {
                body.push(Instruction::Comment(text.to_owned()));
            }
            continue;
        }
        in_header = false;
        p.line(&w, n, &mut body)
            .map_err(|what| TextError::at(n, what))?;
    }
    Ok(Parsed {
        program: Program {
            mode,
            positioning: if p.relative == Some(true) {
                Positioning::Relative
            } else {
                Positioning::Absolute
            },
            header,
            body,
        },
        dropped: p.dropped,
    })
}

impl Parse {
    fn target(&mut self, w: &Words<'_>) -> Result<Option<Axes>, String> {
        let mut axes = Axes {
            x: None,
            y: None,
            z: None,
        };
        let mut any = false;
        for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let Some(v) = w.get(letter) else { continue };
            any = true;
            let v = number(v)?;
            let value = if self.relative == Some(true) {
                self.head.um[k] += um(v);
                #[allow(clippy::cast_precision_loss)] // exact: µm far below 2^53
                let mm = self.head.um[k] as f64 / 1000.0;
                mm
            } else {
                v
            };
            self.head.at[k] = value;
            match k {
                0 => axes.x = Some(Mm(value)),
                1 => axes.y = Some(Mm(value)),
                _ => axes.z = Some(Mm(value)),
            }
        }
        Ok(any.then_some(axes))
    }

    fn raster(&mut self, runs: &[(usize, &str)]) -> Result<Instruction, (usize, String)> {
        let mut out = Vec::new();
        for &(n, line) in runs {
            let w = words(line).map_err(|e| (n, e))?;
            if let Some(f) = w.get('F') {
                self.feed = Some(number(f).map_err(|e| (n, e))?);
            }
            let to = self
                .target(&w)
                .map_err(|e| (n, e))?
                .ok_or((n, "a raster stretch without X and Y".to_owned()))?;
            let s = w
                .get('S')
                .ok_or((n, "a raster stretch without S".to_owned()))?;
            let power = s.parse::<u16>().map_err(|_| (n, format!("S{s}")))?;
            let (Some(x), Some(y)) = (to.x, to.y) else {
                return Err((n, "a raster stretch without X and Y".to_owned()));
            };
            out.push(RasterRun {
                x,
                y,
                power: PerMille(power),
            });
        }
        Ok(Instruction::RasterLine {
            feed: MmMin(self.feed.unwrap_or(0.0)),
            runs: out,
        })
    }

    #[allow(clippy::too_many_lines)] // one arm per word of the subset
    fn line(&mut self, w: &Words<'_>, n: usize, body: &mut Vec<Instruction>) -> Result<(), String> {
        let laser = self.mode == JobMode::Laser;
        let mut motion = None;
        let mut retract98 = false;
        for g in w.codes('G') {
            match g {
                "0" | "00" => motion = Some(0),
                "1" | "01" => motion = Some(1),
                "2" | "02" => motion = Some(2),
                "3" | "03" => motion = Some(3),
                "81" => motion = Some(81),
                "83" => motion = Some(83),
                "98" => retract98 = true,
                "4" | "04" => {
                    let s = number(w.get('P').ok_or("G4 without P")?)?;
                    body.push(Instruction::Dwell(s));
                    return Ok(());
                }
                "21" | "17" | "94" | "91.1" => {}
                "90" | "91" => {
                    let rel = g == "91";
                    if self.relative.is_some_and(|r| r != rel) {
                        return Err(format!("G{g}: one distance mode per program"));
                    }
                    self.relative = Some(rel);
                }
                "54" | "40" | "49" | "43" | "80" | "64" => {
                    self.dropped.push(format!("line {n}: G{g}"));
                    if g == "80" {
                        self.motion = None;
                    }
                }
                "38.2" => {
                    return Err("G38.2: a probe has no instruction (the strategy's)".to_owned());
                }
                "10" => return Err("G10 L20: a work-zero set has no instruction".to_owned()),
                other => return Err(format!("G{other}")),
            }
        }
        if let Some(f) = w.get('F') {
            self.feed = Some(number(f)?);
        }
        let mut handled_s = false;
        for m in w.codes('M') {
            let code: u16 = m.parse().map_err(|_| format!("M{m}"))?;
            match code {
                0 => body.push(Instruction::Pause(w.comment.unwrap_or_default().to_owned())),
                2 | 30 => body.push(Instruction::End),
                3 | 4 => {
                    handled_s = true;
                    let s = number(w.get('S').ok_or(format!("M{code} without S"))?)?;
                    if laser {
                        if s != 0.0 {
                            return Err(format!("M{code} S{s}: arm the laser at S0"));
                        }
                        body.push(Instruction::LaserArm { dynamic: code == 4 });
                    } else if code == 4 {
                        return Err("M4: no counter-clockwise spindle instruction".to_owned());
                    } else {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        body.push(Instruction::SpindleOn(s.round() as u32));
                    }
                }
                5 => body.push(Instruction::SpindleOff),
                6 => {
                    let t = w.get('T').ok_or("M6 without T")?;
                    let tool = t.parse().map_err(|_| format!("T{t}"))?;
                    body.push(Instruction::ToolChange { tool });
                }
                8 | 9 if laser => body.push(Instruction::AirAssist(code == 8)),
                7..=9 => return Err(format!("M{code}: coolant has no spindle instruction")),
                67 => {
                    let e = w.get('E').ok_or("M67 without E")?;
                    if e != "0" {
                        return Err(format!("E{e}: no logical output {e}"));
                    }
                    let q = w.get('Q').ok_or("M67 without Q")?;
                    let percent = q.parse().map_err(|_| format!("Q{q}"))?;
                    body.push(Instruction::Output {
                        output: LogicalOutput::AirPump,
                        percent,
                    });
                }
                100..=199 => return Err(format!("M{code}: user M-codes are refused")),
                _ => return Err(format!("M{code}")),
            }
        }
        if w.get('T').is_some() && w.codes('M').is_empty() {
            return Err("T without M6".to_owned());
        }
        if let Some(m) = motion {
            self.motion = Some(m);
        }
        if !w.codes('M').is_empty() && motion.is_none() {
            return Ok(());
        }
        let Some(m) = self.motion else {
            if w.get('X').or(w.get('Y')).or(w.get('Z')).is_some() {
                return Err("axis words without a motion".to_owned());
            }
            return Ok(());
        };
        match m {
            81 | 83 => self.drill(w, m, retract98, motion.is_some(), body),
            _ => {
                let Some(to) = self.target_or_arc_start(w, m, body)? else {
                    return Ok(());
                };
                self.motion_block(w, m, to, handled_s, body)
            }
        }
    }

    /// The arc's start before the target moves the head.
    fn target_or_arc_start(
        &mut self,
        w: &Words<'_>,
        m: u16,
        _body: &mut [Instruction],
    ) -> Result<Option<(Axes, [f64; 3])>, String> {
        let start = self.head.at;
        let _ = m;
        Ok(self.target(w)?.map(|to| (to, start)))
    }

    fn motion_block(
        &mut self,
        w: &Words<'_>,
        m: u16,
        (to, start): (Axes, [f64; 3]),
        handled_s: bool,
        body: &mut Vec<Instruction>,
    ) -> Result<(), String> {
        let laser = self.mode == JobMode::Laser;
        let feed = self.feed.map(MmMin);
        match m {
            0 => body.push(Instruction::Traverse(to)),
            1 => {
                let power = if laser && !handled_s {
                    let s = w.get('S').ok_or("G1 without S in a laser program")?;
                    let s: u16 = s.parse().map_err(|_| format!("S{s}"))?;
                    (s > 0).then_some(PerMille(s))
                } else if w.get('S').is_some() {
                    return Err("S on a spindle feed move".to_owned());
                } else {
                    None
                };
                body.push(Instruction::Feed { to, feed, power });
            }
            _ => {
                if self.relative == Some(true) {
                    return Err("an arc under G91".to_owned());
                }
                let i = number(w.get('I').ok_or("an arc without I")?)?;
                let j = number(w.get('J').ok_or("an arc without J")?)?;
                body.push(Instruction::Arc {
                    to,
                    cx: Mm(start[0] + i),
                    cy: Mm(start[1] + j),
                    clockwise: m == 2,
                    feed,
                });
            }
        }
        Ok(())
    }

    fn drill(
        &mut self,
        w: &Words<'_>,
        m: u16,
        retract98: bool,
        named: bool,
        body: &mut Vec<Instruction>,
    ) -> Result<(), String> {
        let x = w.get('X').map(number).transpose()?;
        let y = w.get('Y').map(number).transpose()?;
        let hole = if named {
            if !retract98 {
                return Err("a drill cycle without G98".to_owned());
            }
            DrillHole {
                x: Mm(x.ok_or("a drill without X")?),
                y: Mm(y.ok_or("a drill without Y")?),
                bottom: Mm(number(w.get('Z').ok_or("a drill without Z")?)?),
                peck: if m == 83 {
                    Some(Mm(number(w.get('Q').ok_or("G83 without Q")?)?))
                } else {
                    None
                },
                retract: Mm(number(w.get('R').ok_or("a drill without R")?)?),
                feed: w.get('F').map(number).transpose()?.map(MmMin),
            }
        } else {
            // A further hole of the cycle: only X and Y change.
            let last = self.drill.ok_or("a hole without a cycle")?;
            DrillHole {
                x: x.map_or(last.x, Mm),
                y: y.map_or(last.y, Mm),
                ..last
            }
        };
        self.head.at[0] = hole.x.0;
        self.head.at[1] = hole.y.0;
        self.drill = Some(hole);
        body.push(Instruction::Drill(hole));
        Ok(())
    }
}

/// Whether two programs say the same: equal, arc centres within 1e-9 mm (`I J` are written
/// incremental, so the centre reads back up to the last bit). `Err` names the first difference.
///
/// # Errors
/// The first instruction that differs.
pub fn same(a: &Program, b: &Program) -> Result<(), String> {
    let header = |p: &Program| p.header.iter().map(|h| comment_text(h)).collect::<Vec<_>>();
    if a.mode != b.mode || a.positioning != b.positioning || header(a) != header(b) {
        return Err("mode, positioning or header".to_owned());
    }
    if a.body.len() != b.body.len() {
        return Err(format!(
            "{} instructions against {}",
            a.body.len(),
            b.body.len()
        ));
    }
    for (k, (x, y)) in a.body.iter().zip(&b.body).enumerate() {
        let near = |p: Mm, q: Mm| (p.0 - q.0).abs() <= 1e-9;
        let equal = match (x, y) {
            (
                Instruction::Arc {
                    to,
                    cx,
                    cy,
                    clockwise,
                    feed,
                },
                Instruction::Arc {
                    to: t2,
                    cx: x2,
                    cy: y2,
                    clockwise: c2,
                    feed: f2,
                },
            ) => to == t2 && near(*cx, *x2) && near(*cy, *y2) && clockwise == c2 && feed == f2,
            (Instruction::Comment(c), Instruction::Comment(d))
            | (Instruction::Pause(c), Instruction::Pause(d)) => comment_text(c) == comment_text(d),
            _ => x == y,
        };
        if !equal {
            return Err(format!("instruction {k}: {x:?} against {y:?}"));
        }
    }
    Ok(())
}
