//! The GPGL writer (`specs/0159-cutting-plotter` criteria 69, 70, `adrs.md` PL26): Curvyo's own
//! GP-GL job text from Graphtec's GP-GL reference and the Silhouette protocol notes (sources in
//! `plan.md` P6). Per operation the tool select, speed level and force with the tool number, the
//! machine's knife compensation off (Curvyo writes the holder path), then the moves in whole
//! plotter steps, the coordinate along the feed first.

use std::fmt::Write as _;

use curvyo_document_core::DocumentSize;
use curvyo_geometry_core::{PointUm, um_of_mm};

use crate::job::CutterJob;
use crate::picks::Carriage;
use crate::profile::{CutterValues, OriginCorner};
use crate::write_hpgl::units_of;

/// GP-GL's command terminator, ETX (Ctrl-C).
pub const ETX: char = '\u{3}';

/// The GPGL of `job` on a page of `page` size for the machine `values` describes: its origin,
/// force range, top speed, carriages and GP-GL step and speed levels.
#[must_use]
pub fn write_gpgl(job: &CutterJob, page: DocumentSize, values: &CutterValues) -> String {
    let step = i64::from(values.gpgl.step_um());
    let height_um = um_of_mm(page.height.as_mm());
    let width_um = um_of_mm(page.width.as_mm());
    // GP-GL counts the feed (page Y) first and the carriage (page X) second.
    let to_steps = |p: PointUm| {
        let feed = match values.origin {
            OriginCorner::TopLeft => p.y,
            OriginCorner::BottomLeft => height_um - p.y,
        };
        (units_of(feed, step).0, units_of(p.x, step).0)
    };
    let mut out = String::new();
    let mut command = |text: &str| {
        out.push_str(text);
        out.push(ETX);
    };
    // Portrait (the feed first), the lower left and upper right of the work area.
    command("FN0");
    command("\\0,0");
    command(&format!(
        "Z{},{}",
        units_of(height_um, step).0,
        units_of(width_um, step).0
    ));
    for run in &job.operations {
        if run.paths.is_empty() {
            continue;
        }
        let tool = if values.two_carriages() {
            run.options.carriage_of(run.kind, values.cut_carriage)
        } else {
            Carriage::Tool1
        }
        .number();
        command(&format!("J{tool}"));
        let level = values
            .gpgl
            .speed_level(run.settings.speed, values.max_speed);
        command(&format!("!{level},{tool}"));
        let force = values.force.force_of(run.settings.pressure);
        command(&format!("FX{force},{tool}"));
        // The holder path is Curvyo's (criterion 34, `adrs.md` PL26): the machine's own offset is
        // off on every operation, so a setting left by an earlier one never applies.
        command(&format!("FC0,1,{tool}"));
        for piece in run.runs().flat_map(|path| &path.pieces) {
            let mut points: Vec<(i64, i64)> = Vec::new();
            for p in piece.iter().copied().map(to_steps) {
                if points.last() != Some(&p) {
                    points.push(p);
                }
            }
            let Some((first, rest)) = points.split_first() else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            command(&format!("M{},{}", first.0, first.1));
            let mut draw = String::from("D");
            for (n, p) in rest.iter().enumerate() {
                if n > 0 {
                    draw.push(',');
                }
                let _ = write!(draw, "{},{}", p.0, p.1);
            }
            command(&draw);
        }
    }
    command("M0,0");
    out
}
