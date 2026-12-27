//! The `CutcutGo` writer (`specs/0159-cutting-plotter` criteria 85, 86, `adrs.md` PL28): G-code for
//! an original Cricut Maker running the `CutcutGo` GRBL port. The job's moves with the Left margin
//! added to X and Y negative below the work area's top edge, the tool lowered and raised by Z,
//! `T0` for clamp A and `T1` for clamp B, flattened with no arcs; Cut through goes deeper.

use super::{Clamp, PlotterJob, PlotterMachine, PointUm};
use crate::gcode::CommentStyle;
use crate::gcode::text::{comment, push_micrometres};

/// The file's point of the job point `p` in µm: X plus the Left margin, Y negative downwards from
/// the work area's top-left corner (GRBL counts Y up; Proposal, `plan.md` P8 sources).
#[must_use]
pub const fn cutcutgo_point(p: PointUm, machine: &PlotterMachine) -> (i64, i64) {
    (p.x + machine.cutcutgo.left_margin_um.0, -p.y)
}

fn number(um: i64) -> String {
    let mut out = String::new();
    push_micrometres(&mut out, um);
    out
}

/// The `CutcutGo` G-code of `job` for `machine`, titled `job.title` in its header.
#[must_use]
pub fn write_cutcutgo(job: &PlotterJob, machine: &PlotterMachine) -> String {
    let z = machine.cutcutgo;
    let up = format!("G1 Z{} F{}", number(z.tool_up_um.0), z.z_feed.0);
    let down = |through: bool| {
        let z_um = z.tool_down_um.0 - if through { z.through_um.0 } else { 0 };
        format!("G1 Z{} F{}", number(z_um), z.z_feed.0)
    };
    let xy = |p: PointUm| {
        let (x, y) = cutcutgo_point(p, machine);
        format!("X{} Y{}", number(x), number(y))
    };
    let note = |text: &str| comment(CommentStyle::Parens, text);
    let mut lines = vec![
        note(&job.title),
        note(&machine.name),
        "G21 G90".to_owned(),
        up.clone(),
    ];
    for run in &job.operations {
        if run.paths.is_empty() {
            continue;
        }
        lines.push(note(&run.name));
        lines.push(match run.clamp {
            Clamp::A => "T0".to_owned(),
            Clamp::B => "T1".to_owned(),
        });
        let feed = u32::from(run.speed.0) * 60;
        let down = down(run.cut_through);
        for piece in run.runs().flat_map(|path| &path.pieces) {
            let Some((first, rest)) = piece.split_first() else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            lines.push(format!("G0 {}", xy(*first)));
            lines.push(down.clone());
            for (n, p) in rest.iter().enumerate() {
                if n == 0 {
                    lines.push(format!("G1 {} F{feed}", xy(*p)));
                } else {
                    lines.push(format!("G1 {}", xy(*p)));
                }
            }
            lines.push(up.clone());
        }
    }
    lines.push("G0 X0 Y0".to_owned());
    lines.push("M30".to_owned());
    let mut out = lines.join("\n");
    out.push('\n');
    out
}
