//! Reads the XY moves of a GRBL G-code text into straight segments, for diagnosis only
//! (`specs/0174` J1); it never feeds the preview or a job.

// µm and mm values here stay far below 2^52; report numbers are never fed back into a job.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::collections::BTreeMap;

use curvyo_laser_core::FeedRate;
use curvyo_laser_core::analysis::{NotRead, Segment};
use curvyo_laser_core::job::{PointUm, um_of_mm};

/// What a G-code text gave.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GcodeRead {
    /// The XY moves in file order.
    pub segments: Vec<Segment>,
    /// `G1 Z` moves, which are stops and no segments.
    pub z_moves: usize,
    /// Lines the reader named and did not take (inches, relative moves, arcs).
    pub not_read: Vec<NotRead>,
}

struct State {
    at: PointUm,
    feed: f64,
    s: f64,
    motion: Option<u8>,
    /// `Some(true)` after M4 (dynamic power), `Some(false)` after M3, `None` after M5.
    spindle: Option<bool>,
    absolute: bool,
    inches: bool,
    stop: bool,
}

/// The words of one line, comments removed: a letter and its number.
fn words(line: &str) -> Vec<(char, f64, &str)> {
    let code = line.split(';').next().unwrap_or("");
    let mut out = Vec::new();
    let mut depth = 0_u32;
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            c if c.is_ascii_alphabetic() => {
                let mut j = i + 1;
                while j < bytes.len() && matches!(bytes[j], b'0'..=b'9' | b'.' | b'-' | b'+') {
                    j += 1;
                }
                if let Ok(n) = code[i + 1..j].parse::<f64>() {
                    out.push((c.to_ascii_uppercase(), n, &code[i..j]));
                }
                i = j;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

fn clamp_feed(feed: f64) -> FeedRate {
    let n = feed
        .round()
        .clamp(f64::from(FeedRate::MIN), f64::from(FeedRate::MAX));
    // invariant: clamped into the range, so `new` takes it
    FeedRate::new(n as u64).unwrap_or(FeedRate::DEFAULT)
}

fn name(prefix: char, n: f64) -> String {
    format!("{prefix}{}", n.round())
}

/// The coordinates a line names and the arc word that made it unreadable.
struct Fields {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    lost: Option<String>,
}

/// Applies the words of one line to the modal state.
fn apply(st: &mut State, ws: &[(char, f64, &str)]) -> Fields {
    let mut f = Fields {
        x: None,
        y: None,
        z: None,
        lost: None,
    };
    for &(letter, n, _) in ws {
        match letter {
            'G' => match n.round() as i64 {
                0 => st.motion = Some(0),
                1 => st.motion = Some(1),
                2 | 3 => {
                    st.motion = None;
                    f.lost = Some(name('G', n));
                }
                20 => st.inches = true,
                21 => st.inches = false,
                90 => st.absolute = true,
                91 => st.absolute = false,
                _ => {}
            },
            'M' => match n.round() as i64 {
                code @ (3 | 4) => {
                    let dynamic = code == 4;
                    st.stop |= st.spindle != Some(dynamic);
                    st.spindle = Some(dynamic);
                }
                5 => {
                    st.stop |= st.spindle.is_some();
                    st.spindle = None;
                }
                _ => {}
            },
            'X' => f.x = Some(n),
            'Y' => f.y = Some(n),
            'Z' => f.z = Some(n),
            'F' => st.feed = n,
            'S' => {
                st.stop |= st.spindle == Some(false) && (st.s - n).abs() > f64::EPSILON;
                st.s = n;
            }
            _ => {}
        }
    }
    f
}

/// Reads `text` into segments.
#[must_use]
pub fn read_gcode(text: &str) -> GcodeRead {
    let mut st = State {
        at: PointUm::new(0, 0),
        feed: 0.0,
        s: 0.0,
        motion: None,
        spindle: None,
        absolute: true,
        inches: false,
        stop: false,
    };
    let mut read = GcodeRead::default();
    let mut unread: BTreeMap<String, NotRead> = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with('$') {
            continue;
        }
        let ws = words(line);
        let mut note = |word: String| {
            unread
                .entry(word.clone())
                .and_modify(|n| n.lines += 1)
                .or_insert(NotRead {
                    word,
                    lines: 1,
                    first_line: index + 1,
                });
        };
        let Fields { x, y, z, lost } = apply(&mut st, &ws);
        if let Some(word) = lost {
            note(word);
            continue;
        }
        if (x.is_some() || y.is_some()) && (!st.absolute || st.inches) {
            note(if st.inches { "G20" } else { "G91" }.to_owned());
            continue;
        }
        let Some(motion) = st.motion else { continue };
        if x.is_none() && y.is_none() {
            if z.is_some() {
                read.z_moves += 1;
                st.stop = true;
            }
            continue;
        }
        let to = PointUm::new(x.map_or(st.at.x, um_of_mm), y.map_or(st.at.y, um_of_mm));
        read.segments.push(Segment {
            from: st.at,
            to,
            burning: motion == 1 && st.spindle.is_some() && st.s > 0.0,
            rapid: motion == 0,
            feed: clamp_feed(st.feed),
            stop: std::mem::take(&mut st.stop),
        });
        st.at = to;
    }
    read.not_read = unread.into_values().collect();
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_moves_feeds_and_burning() {
        let r = read_gcode(
            "; head\nG21\nG90\nM4 S0\nG0 X1 Y2\nG1 X3 F1000 S500\nY4\nG1 X5 S0\nM5\nG0 X0 Y0\n",
        );
        let s = &r.segments;
        assert_eq!(s.len(), 5);
        assert!(s[0].rapid && !s[0].burning);
        assert_eq!(s[1].to, PointUm::new(3_000, 2_000));
        assert!(s[1].burning && !s[1].rapid);
        assert_eq!(s[1].feed.get(), 1_000);
        assert_eq!(s[2].to, PointUm::new(3_000, 4_000), "modal G1, X kept");
        assert!(!s[3].burning, "S0 is a lead");
        assert!(!s[4].burning);
    }

    #[test]
    fn unread_lines_are_named() {
        let r = read_gcode("G20\nG1 X1 Y1\nG21\nG91\nG1 X1\nG2 X1 Y1 I1\n(G1 X9)\n");
        let words: Vec<_> = r
            .not_read
            .iter()
            .map(|n| (n.word.as_str(), n.lines))
            .collect();
        assert_eq!(words, [("G2", 1), ("G20", 1), ("G91", 1)]);
        assert_eq!(r.segments.len(), 0);
    }

    #[test]
    fn z_moves_are_stops() {
        let r = read_gcode("M4 S0\nG1 X1 Y0 F100 S10\nG1 Z-1\nG1 X2 Y0\n");
        assert_eq!(r.z_moves, 1);
        assert!(r.segments[1].stop);
    }
}
