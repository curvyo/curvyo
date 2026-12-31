//! Independent acceptance test of `specs/0174-laser-job-quality` criterion 31: the stroke hatch
//! of one object and the fill hatch of another, in one Engrave operation with the same settings,
//! join one sweep with Optimise ON (a sweep is a row-by-row pass; a backward jump of more than
//! 0.5 mm in Y starts a new one). Also the `Both` variant on one object, and Optimise OFF.
//! Black box: the public job builder, the burn targets of the job and the slice-1 analysis.
//! Written from the specification before the implementation was read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::missing_panics_doc,
    missing_docs
)]

mod job_fixtures;

use std::sync::Arc;

use curvyo_document_core::{NodeId, Point};
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::analysis::{Analysis, Limits, analyse, segments_of_job};
use curvyo_laser_core::job::{
    Job, LeafGeometry, LeafStroke, MoveKind, PlanCache, PointUm, build_job,
};
use curvyo_laser_core::operations::OperationKind::Engrave;
use curvyo_laser_core::settings::{Burn, OperationOptions, SettingsRead};
use job_fixtures::{Page, leaf, line, options, rect, settings};
use serde_json::json;

/// Which second object shares the operation with the fill rectangle at (0, 0) to (20, 10).
#[derive(Clone, Copy)]
enum Second {
    /// A line at Y 5 whose stroke area (30 to 50, Y 4.5 to 5.5) burns (`Burn::Stroke`).
    StrokeLine,
    /// The same two objects as plain fills: the stroke area as a rectangle, no override.
    BothAsFills,
    /// A rectangle (30 to 50, Y 0 to 10) whose path and stroke both burn (`Burn::Both`); its
    /// stroke is a thin strip below the rectangle (Y -1.2 to -0.8), on rows of its own, so it does
    /// not duplicate the fill rows.
    BothOnOne,
    /// The same rectangle whose stroke is a solid area over its own fill rows (Y -0.5 to 10.5), so
    /// the two hatches of the object lie on the same scan rows.
    BothOverlapping,
}

fn engrave() -> SettingsRead {
    settings(
        Engrave,
        json!({"main": {"power_pct": 80.0, "speed_mm_min": 20000, "passes": 1, "interval_mm": 0.1}}),
    )
}

fn options_for(optimise: bool) -> OperationOptions {
    let mut o = options(true, 0.0, false, 2, 0.0);
    o.optimise = optimise;
    o
}

fn new_page() -> Page {
    let mut page = Page::new();
    page.values().max_feed = FeedRate::new(22000).unwrap();
    page
}

fn scene(optimise: bool, second: Second) -> Job {
    let mut page = new_page();
    let fill = leaf(vec![rect(0.0, 0.0, 20.0, 10.0)]);
    let other: LeafGeometry = match second {
        Second::StrokeLine => leaf(vec![line(Point::new(30.0, 5.0), Point::new(50.0, 5.0))]),
        Second::BothAsFills => leaf(vec![rect(30.0, 4.5, 20.0, 1.0)]),
        Second::BothOnOne | Second::BothOverlapping => leaf(vec![rect(30.0, 0.0, 20.0, 10.0)]),
    };
    page.operation(
        Engrave,
        "Engrave 1",
        engrave(),
        options_for(optimise),
        vec![fill, other],
    );
    let block = page.input.blocks.last_mut().unwrap();
    let override_burn = match second {
        Second::StrokeLine => Some((Burn::Stroke, rect(30.0, 4.5, 20.0, 1.0))),
        Second::BothOnOne => Some((Burn::Both, rect(30.0, -1.2, 20.0, 0.4))),
        Second::BothOverlapping => Some((Burn::Both, rect(29.5, -0.5, 21.0, 11.0))),
        Second::BothAsFills => None,
    };
    if let Some((burn, outline)) = override_burn {
        block.leaves[1].stroke = LeafStroke {
            burn,
            outlines: Some(Arc::from(vec![outline])),
            damaged: false,
        };
    }
    build_job(&page.input, &[], &mut PlanCache::default()).job
}

fn measure(job: &Job) -> Analysis {
    analyse(
        &segments_of_job(job),
        0,
        Vec::new(),
        Limits::of_profile(&job.machine),
    )
}

fn dist_mm(a: PointUm, b: PointUm) -> f64 {
    libm::hypot((a.x - b.x) as f64, (a.y - b.y) as f64) / 1000.0
}

fn burn_points(job: &Job) -> Vec<(NodeId, PointUm)> {
    job.moves
        .iter()
        .filter_map(|m| match m.kind {
            MoveKind::Burn { node, .. } => Some((node, m.to)),
            _ => None,
        })
        .collect()
}

/// Burn length in mm per node, along the head's path through the job.
fn burn_mm_by_node(job: &Job) -> Vec<(NodeId, f64)> {
    let mut out: Vec<(NodeId, f64)> = Vec::new();
    let mut prev = job.home;
    for m in &job.moves {
        if let MoveKind::Burn { node, .. } = m.kind {
            let mm = dist_mm(prev, m.to);
            match out.iter_mut().find(|(n, _)| *n == node) {
                Some(entry) => entry.1 += mm,
                None => out.push((node, mm)),
            }
        }
        prev = m.to;
    }
    out
}

/// Sweeps: one plus the number of reversals of the scan direction in Y along the burn targets (a
/// scan of rows runs one way; a new pass starts with a step the other way or a jump back). Steps
/// inside one row (equal Y) are not counted.
fn sweeps(job: &Job) -> usize {
    let ys: Vec<i64> = burn_points(job).iter().map(|(_, p)| p.y).collect();
    let mut signs: Vec<i64> = Vec::new();
    for w in ys.windows(2) {
        let d = w[1] - w[0];
        if d.abs() > 1 {
            signs.push(d.signum());
        }
    }
    1 + signs.windows(2).filter(|s| s[0] != s[1]).count()
}

fn travel_mm(job: &Job) -> f64 {
    let a = measure(job);
    a.all.mm - a.burning.mm
}

fn total_burn(job: &Job) -> f64 {
    burn_mm_by_node(job).iter().map(|(_, mm)| mm).sum()
}

/// Criterion 31, Burns Stroke: the stroke hatch and the fill hatch are one sweep with Optimise ON,
/// every hatch point is burnt once (the burn length agrees with OFF), and the travel is no more
/// than the same two objects both as fills.
#[test]
fn ac31_stroke_hatch_joins_the_fill_sweep_with_optimise_on() {
    let on = scene(true, Second::StrokeLine);
    let off = scene(false, Second::StrokeLine);
    let fills = scene(true, Second::BothAsFills);
    eprintln!(
        "c31 stroke: sweeps ON {} OFF {}; travel ON {:.2} mm, fills {:.2} mm; burn ON {:.3} OFF {:.3} mm",
        sweeps(&on),
        sweeps(&off),
        travel_mm(&on),
        travel_mm(&fills),
        total_burn(&on),
        total_burn(&off)
    );
    assert_eq!(sweeps(&on), 1, "one sweep with Optimise ON");
    assert!(sweeps(&off) >= 2, "Optimise OFF keeps object by object");
    let lines = 110.0;
    assert!(
        (total_burn(&on) - total_burn(&off)).abs() <= 0.01 * lines,
        "burn ON {} OFF {}",
        total_burn(&on),
        total_burn(&off)
    );
    assert!(
        travel_mm(&on) <= travel_mm(&fills) + 1e-6,
        "travel ON {} vs both fills {}",
        travel_mm(&on),
        travel_mm(&fills)
    );
    assert_eq!(burn_mm_by_node(&on).len(), 2, "two objects burn");
}

/// Criterion 31, Burns Both on one object: its two hatches stay two sets but join one sweep with the
/// fill of the other object. The stroke here lies on rows of its own, so the cost pick (criterion
/// 12) takes the one sweep: one sweep with Optimise ON, Optimise OFF object by object, and the burnt
/// length per object identical ON and OFF (no span dropped).
#[test]
fn ac31_both_on_one_object_joins_one_sweep_with_optimise_on() {
    let on = scene(true, Second::BothOnOne);
    let off = scene(false, Second::BothOnOne);
    eprintln!("c31 both: sweeps ON {} OFF {}", sweeps(&on), sweeps(&off));
    assert_eq!(sweeps(&on), 1, "one sweep with Optimise ON");
    assert!(sweeps(&off) >= 2, "Optimise OFF keeps object by object");
    assert_eq!(
        burn_mm_by_node(&on).len(),
        2,
        "both objects burn, each with its own span"
    );
    let (on_nodes, off_nodes) = (burn_mm_by_node(&on), burn_mm_by_node(&off));
    assert_eq!(on_nodes.len(), off_nodes.len());
    for (n_on, mm_on) in &on_nodes {
        let (_, mm_off) = off_nodes
            .iter()
            .find(|(n, _)| n == n_on)
            .expect("the same objects burn with Optimise OFF");
        assert!(
            (mm_on - mm_off).abs() <= 0.01 * 110.0,
            "burnt length of one object: ON {mm_on} OFF {mm_off}"
        );
    }
    assert!(
        (total_burn(&on) - total_burn(&off)).abs() <= 0.01 * 110.0,
        "burn ON {} OFF {}",
        total_burn(&on),
        total_burn(&off)
    );
}

/// Criterion 31 with the overlapping solid stroke of `Burn::Both`: the two hatches share the rows
/// of the object's own fill, so the cost pick keeps object by object; with Optimise ON the travel is
/// never more than with Optimise OFF, and the burnt length is the same.
#[test]
fn ac31_both_with_overlapping_solid_outline_is_never_costlier_with_optimise_on() {
    let on = scene(true, Second::BothOverlapping);
    let off = scene(false, Second::BothOverlapping);
    eprintln!(
        "c31 both overlapping: sweeps ON {} OFF {}; travel ON {:.2} OFF {:.2} mm",
        sweeps(&on),
        sweeps(&off),
        travel_mm(&on),
        travel_mm(&off)
    );
    assert!(
        travel_mm(&on) <= travel_mm(&off) + 1e-6,
        "travel ON {} OFF {}",
        travel_mm(&on),
        travel_mm(&off)
    );
    assert!(
        (total_burn(&on) - total_burn(&off)).abs() <= 0.01 * 110.0,
        "burn ON {} OFF {}",
        total_burn(&on),
        total_burn(&off)
    );
}
