//! `specs/0161-cnc-output` criterion 91 (`adrs.md` CN37): a test-only G-code reader for every
//! dialect's goldens, with no connector dependency. It reads `G0` to `G3`, `G90` and `G91`, `G81`
//! and `G83` with `G98`, `G99`, `R`, `Q` and `G80` expanded as the `LinuxCNC` G-code reference
//! defines them, records `T M6` and `G43`, and cuts arcs into chords within 0.002 mm.
#![allow(dead_code)]

/// One motion read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    /// `G0` (`rapid`) or `G1` to a point.
    Line {
        /// The end.
        to: [f64; 3],
        /// `G0`.
        rapid: bool,
    },
    /// `G2` (`clockwise`) or `G3` to a point around a centre.
    Arc {
        /// The end.
        to: [f64; 3],
        /// The centre in X and Y.
        centre: [f64; 2],
        /// `G2`.
        clockwise: bool,
    },
}

impl Seg {
    /// Where it ends.
    pub fn to(self) -> [f64; 3] {
        match self {
            Self::Line { to, .. } | Self::Arc { to, .. } => to,
        }
    }
}

/// One hole of a canned cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// Its X and Y.
    pub at: [f64; 2],
    /// The bottom of each feed down, in order.
    pub pecks: Vec<f64>,
}

/// What a file holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    /// Every motion with whether a canned cycle made it.
    pub segs: Vec<(Seg, bool)>,
    /// Each `T<n> M6` with the tool length offset that follows it (`G43` or `G43 H<n>`).
    pub changes: Vec<(u32, Option<String>)>,
    /// The canned cycles' holes.
    pub holes: Vec<Hole>,
    /// Every `G4` as written: its `P` or `S` word with the letter (`P3`, `P3000`, `S3`).
    pub dwells: Vec<String>,
    /// Every code word written (`G83`, `M6`, `T`, `Q`, ...): letter and number for G and M, the
    /// letter for the others.
    pub words: Vec<String>,
}

/// The re-entry above the last peck of `G83` in mm (`LinuxCNC`: 0.010 inch).
const REENTRY: f64 = 0.254;

struct Canned {
    peck: Option<f64>,
    z: f64,
    r: f64,
    initial: f64,
}

/// The words of `line` before its comment (`(` or `;`, whichever starts first): each letter
/// with its number as written.
fn words_of(line: &str) -> Vec<(char, String)> {
    let code = line.split(['(', ';']).next().unwrap_or("");
    let mut words = Vec::new();
    let mut chars = code.chars().filter(|c| !c.is_whitespace()).peekable();
    while let Some(letter) = chars.next() {
        let mut num = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() || c == '.' || c == '-' {
                num.push(c);
                chars.next();
            } else {
                break;
            }
        }
        words.push((letter, num));
    }
    words
}

/// The modal state the reader holds between lines.
struct State {
    pos: [f64; 3],
    motion: i32,
    relative: bool,
    g98: bool,
    canned: Option<Canned>,
}

impl State {
    /// Takes the G words of `words` into the modal state; the non-modal code of the line and
    /// whether it starts a canned cycle.
    fn codes(&mut self, words: &[(char, String)]) -> (Option<String>, bool) {
        let (mut non_modal, mut new_cycle) = (None, false);
        for (_, n) in words.iter().filter(|(l, _)| *l == 'G') {
            match n.as_str() {
                "0" => self.motion = 0,
                "1" => self.motion = 1,
                "2" => self.motion = 2,
                "3" => self.motion = 3,
                "38.2" => self.motion = 382,
                "81" | "83" => {
                    self.motion = n.parse().unwrap();
                    new_cycle = true;
                }
                "80" => {
                    self.motion = -1;
                    self.canned = None;
                }
                "90" => self.relative = false,
                "91" => self.relative = true,
                "98" => self.g98 = true,
                "99" => self.g98 = false,
                "4" | "10" | "43" => non_modal = Some(n.clone()),
                _ => {}
            }
        }
        (non_modal, new_cycle)
    }
}

/// `text` read from the start at work zero.
pub fn read(text: &str) -> Read {
    let mut out = Read::default();
    let mut st = State {
        pos: [0.0; 3],
        motion: 0,
        relative: false,
        g98: true,
        canned: None,
    };
    for raw in text.lines() {
        let words = words_of(raw);
        let value = |l: char| {
            words
                .iter()
                .find(|(w, _)| *w == l)
                .map(|(_, n)| n.parse::<f64>().unwrap())
        };
        for (l, n) in &words {
            match l {
                'G' | 'M' => out.words.push(format!("{l}{n}")),
                _ => out.words.push(l.to_string()),
            }
        }
        let (non_modal, new_cycle) = st.codes(&words);
        if words.iter().any(|(l, n)| *l == 'M' && n == "6") {
            let t = value('T').unwrap();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            out.changes.push((t as u32, None));
        }
        match non_modal.as_deref() {
            Some("4") => {
                let p = words.iter().find(|(l, _)| matches!(l, 'P' | 'S')).unwrap();
                out.dwells.push(format!("{}{}", p.0, p.1));
                continue;
            }
            Some("10") => {
                st.pos[2] = value('Z').unwrap();
                continue;
            }
            Some("43") => {
                let offset = value('H').map_or_else(|| "G43".to_owned(), |h| format!("G43 H{h}"));
                out.changes.last_mut().unwrap().1 = Some(offset);
                continue;
            }
            _ => {}
        }
        let axes = [value('X'), value('Y'), value('Z')];
        if axes.iter().all(Option::is_none) {
            continue;
        }
        let pos = st.pos;
        let mut to = pos;
        for (i, v) in axes.iter().enumerate() {
            if let Some(v) = v {
                to[i] = if st.relative { pos[i] + v } else { *v };
            }
        }
        match st.motion {
            0 | 1 | 382 => out.segs.push((
                Seg::Line {
                    to,
                    rapid: st.motion == 0,
                },
                false,
            )),
            2 | 3 => out.segs.push((
                Seg::Arc {
                    to,
                    centre: [
                        pos[0] + value('I').unwrap_or(0.0),
                        pos[1] + value('J').unwrap_or(0.0),
                    ],
                    clockwise: st.motion == 2,
                },
                false,
            )),
            81 | 83 => {
                if new_cycle {
                    st.canned = Some(Canned {
                        peck: (st.motion == 83).then(|| value('Q').unwrap()),
                        z: to[2],
                        r: value('R').unwrap(),
                        initial: pos[2],
                    });
                }
                let c = st.canned.as_ref().unwrap();
                to = cycle(&mut out, pos, [to[0], to[1]], c, st.g98);
            }
            _ => panic!("a move without a motion mode: {raw}"),
        }
        st.pos = to;
    }
    out
}

/// The moves of one hole at `at` from `pos`; where it ends.
fn cycle(out: &mut Read, pos: [f64; 3], at: [f64; 2], c: &Canned, g98: bool) -> [f64; 3] {
    let mut push = |to: [f64; 3], rapid: bool| out.segs.push((Seg::Line { to, rapid }, true));
    push([at[0], at[1], pos[2]], true);
    push([at[0], at[1], c.r], true);
    let mut pecks = Vec::new();
    let mut d = c.r;
    loop {
        d = c.peck.map_or(c.z, |q| (d - q).max(c.z));
        if let Some(&last) = pecks.last() {
            push([at[0], at[1], last + REENTRY], true);
        }
        push([at[0], at[1], d], false);
        pecks.push(d);
        if d <= c.z {
            break;
        }
        push([at[0], at[1], c.r], true);
    }
    let end = [at[0], at[1], if g98 { c.initial.max(c.r) } else { c.r }];
    push(end, true);
    out.holes.push(Hole { at, pecks });
    end
}

/// The points of `segs` from work zero with each arc cut into chords within `tolerance` mm.
pub fn points(segs: &[(Seg, bool)], tolerance: f64) -> Vec<[f64; 3]> {
    let mut out = Vec::with_capacity(segs.len());
    let mut from = [0.0_f64; 3];
    for &(seg, _) in segs {
        if let Seg::Arc {
            to,
            centre,
            clockwise,
        } = seg
        {
            let a0 = libm::atan2(from[1] - centre[1], from[0] - centre[0]);
            let a1 = libm::atan2(to[1] - centre[1], to[0] - centre[0]);
            let r = libm::hypot(from[0] - centre[0], from[1] - centre[1]);
            let tau = std::f64::consts::TAU;
            let sweep = if clockwise {
                -(a0 - a1).rem_euclid(tau)
            } else {
                (a1 - a0).rem_euclid(tau)
            };
            let step = 2.0 * libm::acos((1.0 - tolerance / r).clamp(-1.0, 1.0));
            let n = (sweep.abs() / step).ceil().max(1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for k in 1..n as usize {
                #[allow(clippy::cast_precision_loss)]
                let t = k as f64 / n;
                let a = a0 + sweep * t;
                out.push([
                    centre[0] + r * libm::cos(a),
                    centre[1] + r * libm::sin(a),
                    from[2] + (to[2] - from[2]) * t,
                ]);
            }
        }
        out.push(seg.to());
        from = seg.to();
    }
    out
}

/// The distance from `p` to the polyline `path`.
pub fn distance_to(p: [f64; 3], path: &[[f64; 3]]) -> f64 {
    let seg = |a: [f64; 3], b: [f64; 3]| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2)
                .clamp(0.0, 1.0)
        };
        let q = [a[0] + t * d[0], a[1] + t * d[1], a[2] + t * d[2]];
        ((p[0] - q[0]) * (p[0] - q[0])
            + (p[1] - q[1]) * (p[1] - q[1])
            + (p[2] - q[2]) * (p[2] - q[2]))
            .sqrt()
    };
    if path.len() == 1 {
        return seg(path[0], path[0]);
    }
    path.windows(2)
        .map(|w| seg(w[0], w[1]))
        .fold(f64::INFINITY, f64::min)
}

/// The largest distance of a point of `a` from the path `b`, and that point.
pub fn farthest(a: &[[f64; 3]], b: &[[f64; 3]]) -> (f64, [f64; 3]) {
    a.iter()
        .map(|&p| (distance_to(p, b), p))
        .fold((0.0, [0.0; 3]), |m, x| if x.0 > m.0 { x } else { m })
}
