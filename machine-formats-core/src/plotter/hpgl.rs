//! The HPGL writer (`specs/0159-cutting-plotter` criteria 13 to 16, 41, `adrs.md` PL7, PL15): speed
//! and force per operation, pen-up and pen-down runs in plotter units of 0.025 mm with the
//! profile's origin, one run per dash, repeats after rounding dropped.

use std::fmt::Write as _;

use crate::units::micrometres;

use super::job::{Origin, PlotterJob, PlotterMachine, PointUm, Speed};

/// Plotter units per mm (0.025 mm each).
pub const UNITS_PER_MM: i64 = 40;

/// A coordinate in whole plotter units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlotterUnit(pub i64);

/// A point in plotter units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PlotterPoint {
    x: PlotterUnit,
    y: PlotterUnit,
}

/// `um` micrometres in HPGL plotter units, rounded half away from zero (25 µm each).
#[must_use]
pub(crate) fn plotter_units(um: i64) -> PlotterUnit {
    units_of(um, 1_000 / UNITS_PER_MM)
}

/// `um` micrometres in whole steps of `step_um`, rounded half away from zero (`adrs.md` PL26: HPGL
/// at 25 µm, GPGL at its machine's step).
#[must_use]
pub(crate) fn units_of(um: i64, step_um: i64) -> PlotterUnit {
    let step = step_um.max(1);
    let half = step / 2;
    let rounded = if um >= 0 {
        (um + half) / step
    } else {
        -((-um + half) / step)
    };
    PlotterUnit(rounded)
}

/// The HPGL of `job` on its page, with the machine's origin.
#[must_use]
pub fn write_hpgl(job: &PlotterJob, machine: &PlotterMachine) -> String {
    let height_um = micrometres(job.size.height.0);
    let to_plotter = |p: PointUm| PlotterPoint {
        x: plotter_units(p.x),
        y: match machine.origin {
            Origin::TopLeft => plotter_units(p.y),
            Origin::BottomLeft => plotter_units(height_um - p.y),
        },
    };
    let mut out = String::from("IN;\n");
    for run in &job.operations {
        if run.paths.is_empty() {
            continue;
        }
        let _ = writeln!(out, "VS{};", cm_per_s(run.speed));
        let _ = writeln!(out, "FS{};", run.force.0);
        for piece in run.runs().flat_map(|path| &path.pieces) {
            let mut points: Vec<PlotterPoint> = Vec::new();
            for p in piece.iter().copied().map(to_plotter) {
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
            let _ = writeln!(out, "PU{},{};", first.x.0, first.y.0);
            let coords: Vec<String> = rest
                .iter()
                .map(|p| format!("{},{}", p.x.0, p.y.0))
                .collect();
            let _ = writeln!(out, "PD{};", coords.join(","));
        }
    }
    out.push_str("PU;\nSP0;\n");
    out
}

/// `speed` in cm/s as HPGL `VS` takes it: whole, or with one decimal (Proposal).
fn cm_per_s(speed: Speed) -> String {
    let mm = speed.0;
    if mm.is_multiple_of(10) {
        (mm / 10).to_string()
    } else {
        format!("{}.{}", mm / 10, mm % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn micrometres_round_half_away_from_zero_to_plotter_units() {
        assert_eq!(plotter_units(0), PlotterUnit(0));
        assert_eq!(plotter_units(12), PlotterUnit(0));
        assert_eq!(plotter_units(13), PlotterUnit(1));
        assert_eq!(plotter_units(50_000), PlotterUnit(2_000));
        assert_eq!(plotter_units(-13), PlotterUnit(-1));
        assert_eq!(plotter_units(-12), PlotterUnit(0));
    }

    #[test]
    fn the_speed_is_written_in_cm_per_second() {
        assert_eq!(cm_per_s(Speed(200)), "20");
        assert_eq!(cm_per_s(Speed(25)), "2.5");
    }
}
