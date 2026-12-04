//! The `CutcutGo` writer (`specs/0159-cutting-plotter` criteria 85, 86, `adrs.md` PL28): G-code for
//! an original Cricut Maker running the `CutcutGo` GRBL port. The job's moves with the Left margin
//! added to X and Y negative below the work area's top edge, the tool lowered and raised by Z,
//! `T0` for clamp A and `T1` for clamp B, flattened with no arcs; Cut through 0.5 mm deeper.

use curvyo_geometry_core::PointUm;

use crate::clamps::Clamp;
use crate::gcode_text::{comment, number};
use crate::job::CutterJob;
use crate::profile::CutterValues;

/// The file's point of the job point `p` in µm: X plus the Left margin, Y negative downwards from
/// the work area's top-left corner (GRBL counts Y up; Proposal, `plan.md` P8 sources).
#[must_use]
pub fn cutcutgo_point(p: PointUm, values: &CutterValues) -> (i64, i64) {
    (p.x + values.cutcutgo.left_margin_um(), -p.y)
}

/// The `CutcutGo` G-code of `job` for the machine `values` describes, named `name` in its header.
#[must_use]
pub fn write_cutcutgo(job: &CutterJob, name: &str, values: &CutterValues) -> String {
    let z = values.cutcutgo;
    let z_feed = z.z_feed();
    let up = format!("G1 Z{} F{z_feed}", number(z.tool_up_um()));
    // Criterion 108 (Proposal): Cut through lowers Tool down Z by 0.5 mm, `CutcutGo`'s depth.
    let down = |through: bool| {
        let z_um = z.tool_down_um() - if through { crate::THROUGH_Z_UM } else { 0 };
        format!("G1 Z{} F{z_feed}", number(z_um))
    };
    let xy = |p: PointUm| {
        let (x, y) = cutcutgo_point(p, values);
        format!("X{} Y{}", number(x), number(y))
    };
    let mut lines = vec![
        comment(&format!("Curvyo CutcutGo job: {name}")),
        comment(&values.name),
        "G21 G90".to_owned(),
        up.clone(),
    ];
    for run in &job.operations {
        if run.paths.is_empty() {
            continue;
        }
        lines.push(comment(&run.name));
        lines.push(match Clamp::cutcutgo(run.kind) {
            Clamp::A => "T0".to_owned(),
            _ => "T1".to_owned(),
        });
        let feed = u32::from(run.settings.speed.get()) * 60;
        let down = down(run.cuts_through());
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
