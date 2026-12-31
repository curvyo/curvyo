//! `specs/0161-cnc-output` criterion 81 (the guard): the G-code of a job of one tool, the same
//! whatever Group by tool, the Tool order and the profile's change and probe fields say.

#[path = "gcode_read.rs"]
pub mod gcode_read;

use curvyo_cnc_core::{
    CncJob, GcodeHeader, JobOperation, OutputFormat, PlateMm, ProbeFeedMmMin, SpinUpS, ToolChange,
    build_job, build_job_flat, run_order, write_gcode,
};
use curvyo_cnc_core::{Move, WorkPoint};
use curvyo_document_core::Length;

/// The XYZ of `moves`.
pub fn ends(moves: &[Move]) -> Vec<[f64; 3]> {
    moves
        .iter()
        .map(|m| [m.to.x(), m.to.y(), m.to.z()])
        .collect()
}

/// `specs/0161-cnc-output` criterion 88 (`adrs.md` CN34, permanent): every move end of `fitted`
/// lies within 0.01 mm of `flat`'s path and every move end of `flat` within 0.01 mm of the
/// fitted path with its arcs cut into chords.
pub fn assert_fit_keeps_the_path(fitted: &[Move], flat: &[Move], name: &str) {
    let (new, old) = (ends(&chords(fitted)), ends(flat));
    let (d, p) = gcode_read::farthest(&ends(fitted), &old);
    assert!(
        d <= 0.01,
        "{name}: a fitted end {d} mm off the flat path at {p:?}"
    );
    let (d, p) = gcode_read::farthest(&old, &new);
    assert!(
        d <= 0.01,
        "{name}: a flat end {d} mm off the fitted path at {p:?}"
    );
}

/// `moves` with each arc cut into chords within 0.001 mm of it, for the geometric checks of the
/// slices before arcs (criterion 88).
pub fn chords(moves: &[Move]) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in moves {
        if let Some(arc) = m.arc {
            let (cx, cy) = (arc.centre.x(), arc.centre.y());
            let a0 = libm::atan2(from.y() - cy, from.x() - cx);
            let a1 = libm::atan2(m.to.y() - cy, m.to.x() - cx);
            let r = libm::hypot(from.x() - cx, from.y() - cy);
            let tau = std::f64::consts::TAU;
            let sweep = if arc.clockwise {
                -(a0 - a1).rem_euclid(tau)
            } else {
                (a1 - a0).rem_euclid(tau)
            };
            let step = 2.0 * libm::acos((1.0 - 0.001 / r).clamp(-1.0, 1.0));
            let n = (sweep.abs() / step).ceil().max(1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for k in 1..n as usize {
                #[allow(clippy::cast_precision_loss)]
                let t = k as f64 / n;
                let a = a0 + sweep * t;
                out.push(Move {
                    to: WorkPoint::mm(
                        cx + r * libm::cos(a),
                        cy + r * libm::sin(a),
                        from.z() + (m.to.z() - from.z()) * t,
                    ),
                    arc: None,
                    ..*m
                });
            }
        }
        out.push(Move { arc: None, ..*m });
        from = m.to;
    }
    out
}

/// The job of `ops` on a page `height` mm high, its arcs cut into [`chords`], and its G-code
/// (safe height 5 mm), asserted byte-identical with grouping on and off, a stored Tool order and
/// every change field moved.
pub fn one_tool_gcode(page: &str, ops: &[JobOperation], height: f64) -> (CncJob, String) {
    let safe = Length::from_mm(5.0);
    let write = |ops: &[JobOperation], change: &ToolChange| {
        let job = build_job(ops, Length::from_mm(height), safe);
        let tool = &ops[0].tool;
        let header = GcodeHeader {
            page,
            tool,
            safe,
            change,
            program: &curvyo_library_core::ProgramLines::default(),
        };
        let text = write_gcode(&job, &header, OutputFormat::Grbl, tool.rpm);
        (job, text)
    };
    let plain = ToolChange::default_for(safe, Length::from_mm(60.0));
    let (job, text) = write(ops, &plain);
    let moved = ToolChange {
        change_height: Length::from_mm(42.0),
        spin_up: SpinUpS::new(0.0).unwrap(),
        probe: true,
        plate: PlateMm::new(20.0).unwrap(),
        probe_feed: ProbeFeedMmMin::new(100.0).unwrap(),
        probe_distance: Length::from_mm(10.0),
    };
    let ids: Vec<&str> = ops.iter().map(|op| op.tool.id.as_str()).collect();
    let stored = vec!["gone".to_owned(), ids[0].to_owned()];
    for group in [false, true] {
        let order = run_order(&ids, group, &stored);
        let ran: Vec<JobOperation> = order.iter().map(|&i| ops[i].clone()).collect();
        assert!(write(&ran, &moved).1 == text, "{page}: the one-tool guard");
    }
    assert_eq!(job.changes(), 0);
    let unfitted = build_job_flat(ops, Length::from_mm(height), safe);
    assert_fit_keeps_the_path(&job.moves, &unfitted.moves, page);
    let chorded = chords(&job.moves);
    (
        CncJob {
            moves: chorded,
            ..job
        },
        text,
    )
}
