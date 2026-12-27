//! The GPGL writer (`specs/0159-cutting-plotter` criteria 69, 70, `adrs.md` PL26): Curvyo's own
//! GP-GL job text from Graphtec's GP-GL reference and the Silhouette protocol notes (sources in
//! `plan.md` P6). Per operation the tool select, speed level and force with the tool number, the
//! machine's knife compensation off (Curvyo writes the holder path), then the moves in whole
//! plotter steps, the coordinate along the feed first.

use std::fmt::Write as _;

use crate::units::micrometres;

use super::hpgl::units_of;
use super::job::{Origin, PlotterJob, PlotterMachine, PlotterOperation, PointUm};

/// GP-GL's command terminator, ETX (Ctrl-C).
pub const ETX: char = '\u{3}';

/// The GPGL of `job` on its page for `machine`: its origin and GP-GL step; the tool, speed level
/// and force of each operation are already resolved in the job.
#[must_use]
pub fn write_gpgl(job: &PlotterJob, machine: &PlotterMachine) -> String {
    let step = machine.gpgl_step_um.0;
    let height_um = micrometres(job.size.height.0);
    let width_um = micrometres(job.size.width.0);
    // GP-GL counts the feed (page Y) first and the carriage (page X) second.
    let to_steps = |p: PointUm| {
        let feed = match machine.origin {
            Origin::TopLeft => p.y,
            Origin::BottomLeft => height_um - p.y,
        };
        (units_of(feed, step).0, units_of(p.x, step).0)
    };
    let mut out = String::new();
    page_setup(&mut out, height_um, width_um, step);
    for run in &job.operations {
        if !run.paths.is_empty() {
            operation(&mut out, run, to_steps);
        }
    }
    command(&mut out, "M0,0");
    out
}

/// One command and its terminator.
fn command(out: &mut String, text: &str) {
    out.push_str(text);
    out.push(ETX);
}

/// Portrait (the feed first), the lower left and upper right of the work area.
fn page_setup(out: &mut String, height_um: i64, width_um: i64, step: i64) {
    command(out, "FN0");
    command(out, "\\0,0");
    command(
        out,
        &format!(
            "Z{},{}",
            units_of(height_um, step).0,
            units_of(width_um, step).0
        ),
    );
}

/// The tool commands of one operation, then the moves of each of its pieces.
fn operation(out: &mut String, run: &PlotterOperation, to_steps: impl Fn(PointUm) -> (i64, i64)) {
    let tool = run.carriage.number();
    command(out, &format!("J{tool}"));
    command(out, &format!("!{},{tool}", run.level.0));
    command(out, &format!("FX{},{tool}", run.force.0));
    // The holder path is Curvyo's (criterion 34, `adrs.md` PL26): the machine's own offset is
    // off on every operation, so a setting left by an earlier one never applies.
    command(out, &format!("FC0,1,{tool}"));
    for piece in run.runs().flat_map(|path| &path.pieces) {
        piece_moves(out, piece, &to_steps);
    }
}

/// One piece as a move to its first step and one draw of the rest; a piece of a single step
/// (after repeated steps are dropped) writes nothing.
fn piece_moves(out: &mut String, piece: &[PointUm], to_steps: &impl Fn(PointUm) -> (i64, i64)) {
    let mut points: Vec<(i64, i64)> = Vec::new();
    for p in piece.iter().copied().map(to_steps) {
        if points.last() != Some(&p) {
            points.push(p);
        }
    }
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    if rest.is_empty() {
        return;
    }
    command(out, &format!("M{},{}", first.0, first.1));
    let mut draw = String::from("D");
    for (n, p) in rest.iter().enumerate() {
        if n > 0 {
            draw.push(',');
        }
        let _ = write!(draw, "{},{}", p.0, p.1);
    }
    command(out, &draw);
}
