//! The GRBL bytes of a frame (`specs/0118` criteria 24, 25; adrs F1): the laser is switched off,
//! then `G1 ... S0` moves trace the outline and return to its first point. Never `G0` (it
//! ignores the feed), never `$H`. At a frame power above 0 (`specs/0140` criterion 2) the
//! approach keeps `S0`, an `M4` follows it, the outline runs at that power and an `M5` ends it
//! before any move back.

use std::fmt::Write as _;

use crate::job_frame::{FrameShape, outline};
use crate::job_input::PointUm;
use crate::job_moves::Job;
use crate::machine_profile::FramePermille;
use machine_formats_core::laser::coordinate;

/// The frame feed in mm/min before the machine's maximum caps it (criterion 25, Proposal).
pub const FRAME_FEED: u32 = 3_000;

/// The frame's `S` at `power`: `floor(permille × S max / 1000)`, 0 at 0 %.
#[must_use]
pub fn frame_s(power: FramePermille, s_max: u16) -> u32 {
    u32::from(power.get()) * u32::from(s_max) / 1_000
}

/// The GRBL G-code of the frame of `job` at the frame power `power`, ASCII with LF line ends; `None` when no move burns.
/// Head position moves relative from the job's home and returns to it.
#[must_use]
pub fn write_frame_grbl_at(job: &Job, shape: FrameShape, power: FramePermille) -> Option<Vec<u8>> {
    let ring = outline(job, shape)?;
    let s = frame_s(power, job.machine.max_power.get());
    let relative = job.start.relative();
    let feed = FRAME_FEED.min(job.machine.max_feed.get());
    let home = job.machine_point(job.home);
    let mut text = String::with_capacity(64 * ring.len() + 256);
    let _ = writeln!(text, "; Curvyo frame: {}", ascii(&job.name));
    let _ = writeln!(text, "; Machine: {}", ascii(&job.machine.name));
    for line in [
        "G21",
        if relative { "G91" } else { "G90" },
        "G17",
        "M5",
        "M9",
    ] {
        text.push_str(line);
        text.push('\n');
    }
    let mut at = home;
    let first = ring[0];
    let path = ring.iter().copied().chain([first]);
    let back = relative.then_some(home);
    // The moves: the approach to the first point, the outline back to it, and in relative the
    // way home; with power, `M4` after the approach and `M5` after the outline.
    let last_lit = ring.len() + 1;
    for (n, to) in path.chain(back).enumerate() {
        let shown = if relative {
            PointUm::new(to.x - at.x, to.y - at.y)
        } else {
            to
        };
        at = to;
        let lit = s > 0 && (1..last_lit).contains(&n);
        if s > 0 && n == 1 {
            text.push_str("M4\n");
        }
        if s > 0 && n == last_lit {
            text.push_str("M5\n");
        }
        let _ = writeln!(
            text,
            "G1 X{} Y{} F{feed} S{}",
            coordinate(shown.x),
            coordinate(shown.y),
            if lit { s } else { 0 }
        );
    }
    if s > 0 && !relative {
        text.push_str("M5\n");
    }
    Some(text.into_bytes())
}

/// `text` as a comment: printable ASCII only, at most 60 characters.
fn ascii(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect()
}
