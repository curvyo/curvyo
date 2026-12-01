//! The budget of `specs/0160-embroidery` criteria 127 and 133 (`adrs.md` EM38): a design of 20,000
//! stitches in eight colours is written as DST, JEF, EXP and PES (its PEC thumbnails included)
//! within 50 ms each, in thread CPU time, median of the runs. Asserted in release builds
//! (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_embroidery_core::{
    Block, OutputFormat, Stitch, StitchKind, StitchPlan, StitchPoint, ThreadColour, write_job,
};

const TIMED: bool = !cfg!(debug_assertions);
const BUDGET: Duration = Duration::from_millis(50);

/// Eight blocks of 2,500 needle points each, a zigzag over 100 x 100 mm, a colour change and a
/// trim with a jump between them.
fn plan() -> StitchPlan {
    let mut stitches = Vec::new();
    let mut blocks = Vec::new();
    for colour in 0..8_i32 {
        if colour > 0 {
            let at = stitches
                .last()
                .map_or(StitchPoint::ORIGIN, |s: &Stitch| s.at);
            stitches.push(Stitch {
                at,
                kind: StitchKind::ColourChange,
            });
        }
        let first = stitches.len();
        for k in 0..2_500_i32 {
            let x = -500 + (k % 50) * 20;
            let y = -500 + (k / 50) * 20 + (k % 2) * 8 + colour;
            stitches.push(Stitch {
                at: StitchPoint::new(x, y),
                kind: StitchKind::Normal,
            });
        }
        let channel = (colour * 30) as u8;
        blocks.push(Block {
            operation: colour as usize,
            item: 0,
            thread: ThreadColour::rgb(channel, 255 - channel, 128),
            stitches: first..stitches.len(),
        });
    }
    let at = stitches.last().unwrap().at;
    stitches.push(Stitch {
        at,
        kind: StitchKind::End,
    });
    StitchPlan {
        stitches,
        blocks,
        ..StitchPlan::default()
    }
}

#[test]
fn e127_twenty_thousand_stitches_in_eight_colours_are_written_in_each_format() {
    let plan = plan();
    for format in OutputFormat::ALL {
        let mut times = Vec::new();
        for _ in 0..9 {
            let (bytes, took) = cpu_time::cpu_time_of(|| write_job(format, "Budget", &plan, &[]));
            assert!(bytes.unwrap().len() > 512);
            times.push(took);
        }
        times.sort();
        let took = times[times.len() / 2];
        eprintln!(
            "{}: {took:?} (thread CPU, median, budget {BUDGET:?})",
            format.label()
        );
        if TIMED {
            assert!(took <= BUDGET, "{}: {took:?} > {BUDGET:?}", format.label());
        }
    }
}
