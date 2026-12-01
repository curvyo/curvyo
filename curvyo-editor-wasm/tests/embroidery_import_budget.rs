//! The budgets of `specs/0160-embroidery` criterion 145 (`adrs.md` EM47): a DST of 50,000 stitches
//! in eight colours imports onto an embroidery page (parse, paths, operations) within 200 ms; the
//! page's first frame after it within 100 ms and a frame without an edit within 16 ms, in thread
//! CPU time, median of the runs. Asserted in release builds (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_editor_wasm::Session;
use curvyo_embroidery_core::{Stitch, StitchKind, StitchPoint, write_dst};

const TIMED: bool = !cfg!(debug_assertions);

/// The median of `times` against `budget`, printed; the over-budget line, if any.
fn check(name: &str, mut times: Vec<Duration>, budget: Duration) -> Option<String> {
    times.sort();
    let took = times[times.len() / 2];
    eprintln!("{name}: {took:?} (thread CPU, median, budget {budget:?})");
    (took > budget).then(|| format!("{name}: {took:?} > {budget:?}"))
}

/// Eight colour blocks of 6,250 needle points, a zigzag over 100 x 100 mm, each row of 50 its own
/// run after a jump back to its start: 1,000 runs.
fn dst() -> Vec<u8> {
    let mut stitches = Vec::new();
    let push = |stitches: &mut Vec<Stitch>, x: i32, y: i32, kind| {
        stitches.push(Stitch {
            at: StitchPoint::new(x, y),
            kind,
        });
    };
    for colour in 0..8_i32 {
        if colour > 0 {
            let at = stitches
                .last()
                .map_or(StitchPoint::ORIGIN, |s: &Stitch| s.at);
            push(
                &mut stitches,
                at.x.get(),
                at.y.get(),
                StitchKind::ColourChange,
            );
        }
        for k in 0..6_250_i32 {
            let x = -490 + (k % 50) * 20;
            let y = -500 + (k / 50) * 8 + (k % 2) * 4 + colour;
            if k % 50 == 0 {
                // Back to the row's start: jumps no longer than the DST limit.
                let at = stitches
                    .last()
                    .map_or(StitchPoint::ORIGIN, |s: &Stitch| s.at);
                let steps = (at.x.get() - x)
                    .unsigned_abs()
                    .div_ceil(120)
                    .max(1)
                    .cast_signed();
                for s in 1..=steps {
                    let t = |a: i32, b: i32| a + (b - a) * s / steps;
                    push(
                        &mut stitches,
                        t(at.x.get(), x),
                        t(at.y.get(), y),
                        StitchKind::Jump,
                    );
                }
            }
            push(&mut stitches, x, y, StitchKind::Normal);
        }
    }
    let at = stitches.last().unwrap().at;
    push(&mut stitches, at.x.get(), at.y.get(), StitchKind::End);
    write_dst("Budget", &stitches).unwrap()
}

#[test]
fn e145_a_dst_of_50000_stitches_imports_and_draws_within_budget() {
    let bytes = dst();
    let (mut import, mut first, mut still) = (Vec::new(), Vec::new(), Vec::new());
    for seed in 0..5 {
        let mut s = Session::new(145 + seed);
        s.resize_viewport(1600.0, 1000.0);
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        let _ = s.frame_draw_list();
        let (outcome, took) = cpu_time::cpu_time_of(|| s.import_embroidery(&bytes, "budget.dst"));
        assert!(format!("{:?}", outcome.unwrap()).contains("paths: 1000"));
        import.push(took);
        first.push(cpu_time::cpu_time_of(|| s.frame_draw_list()).1);
        still.push(cpu_time::cpu_time_of(|| s.frame_draw_list()).1);
    }
    let over: Vec<String> = [
        check(
            "E145 import of 50,000 stitches",
            import,
            Duration::from_millis(200),
        ),
        check(
            "E145 first frame after it",
            first,
            Duration::from_millis(100),
        ),
        check(
            "E145 frame without an edit",
            still,
            Duration::from_millis(16),
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    if TIMED {
        assert!(over.is_empty(), "{over:?}");
    }
}
