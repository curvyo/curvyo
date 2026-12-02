//! The Satin column through the plan (`specs/0160-embroidery` criteria 56 to 61, 66): rails
//! from subpaths, one path with a width profile or a stroke, the no-rails count and the
//! settings, in the DST frame after rounding.

#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemOutline, Mm, OpKind, PlanItem, PlanOperation,
    StitchKind, StitchPlan, ThreadColour, build_plan, edit_setting,
};
use curvyo_geometry_core::WidthPoint;

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

fn line(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: false,
    }
}

fn item(outlines: Vec<ItemOutline>, stroke: f64, width_points: Vec<WidthPoint>) -> PlanItem {
    PlanItem {
        outlines,
        stroke_width: Mm::new(stroke).unwrap(),
        width_points,
        stacking: 0,
        guide: None,
        centre: None,
        sewing: curvyo_embroidery_core::ItemSewing::default(),
        lettering: None,
    }
}

fn column(items: Vec<PlanItem>, edits: &[(&str, &str)]) -> PlanOperation {
    let mut settings = EmbroiderySettings::default();
    for (key, text) in edits {
        settings = edit_setting(OpKind::SatinColumn, settings, key, text).unwrap();
    }
    PlanOperation {
        kind: OpKind::SatinColumn,
        settings,
        thread: ThreadColour::parse("#1F4E9C").unwrap(),
        items,
        sewing: curvyo_embroidery_core::SewingOrder::default(),
        pattern: curvyo_embroidery_core::PatternInput::default(),
    }
}

fn plan(ops: &[PlanOperation]) -> StitchPlan {
    build_plan(
        ops,
        CENTRE,
        DST_MAX_STITCH,
        curvyo_embroidery_core::TRIM_ABOVE,
    )
}

/// Block `b`'s needle points in page mm, the tie-in's four and the tie-off's four left out.
fn run(plan: &StitchPlan, b: usize) -> Vec<(f64, f64)> {
    let points: Vec<(f64, f64)> = plan.stitches[plan.blocks[b].stitches.clone()]
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| {
            (
                CENTRE.x + f64::from(s.at.x.get()) / 10.0,
                CENTRE.y - f64::from(s.at.y.get()) / 10.0,
            )
        })
        .collect();
    points[4..points.len() - 4].to_vec()
}

/// Criterion 58 (a): a Combine of two straight 40 mm lines 3 mm apart.
fn rails() -> Vec<ItemOutline> {
    vec![
        line(&[(75.0, 143.5), (115.0, 143.5)]),
        line(&[(75.0, 146.5), (115.0, 146.5)]),
    ]
}

#[test]
fn c56_c58_a_two_rails_sew_202_needle_points_alternating_between_them() {
    let p = plan(&[column(vec![item(rails(), 0.3, Vec::new())], &[])]);
    let points = run(&p, 0);
    assert_eq!(points.len(), 202);
    for (i, &(_, y)) in points.iter().enumerate() {
        let rail = if i % 2 == 0 { 143.5 } else { 146.5 };
        assert!((y - rail).abs() < 0.1, "{i}: {y}");
    }
    for pair in points.iter().step_by(2).collect::<Vec<_>>().windows(2) {
        assert!((pair[1].0 - pair[0].0 - 0.4).abs() < 0.05, "{pair:?}");
    }
    assert_eq!(p.no_rails, [Vec::<usize>::new()]);
}

#[test]
fn c56_three_rungs_across_two_rails_still_sew_one_column() {
    let mut outlines = rails();
    for x in [85.0, 95.0, 105.0] {
        outlines.push(line(&[(x, 142.5), (x, 147.5)]));
    }
    let p = plan(&[column(vec![item(outlines, 0.3, Vec::new())], &[])]);
    assert_eq!(p.blocks.len(), 1);
    assert!(
        run(&p, 0)
            .iter()
            .all(|&(_, y)| (y - 143.5).abs() < 0.1 || (y - 146.5).abs() < 0.1)
    );
}

#[test]
fn c56_three_subpaths_without_rungs_sew_nothing_and_are_counted() {
    let mut outlines = rails();
    outlines.push(line(&[(75.0, 150.0), (115.0, 150.0)]));
    let p = plan(&[column(vec![item(outlines, 0.3, Vec::new())], &[])]);
    assert_eq!(p.blocks, []);
    assert_eq!(p.no_rails, [vec![0]]);
}

#[test]
fn c56_d_a_plain_line_is_a_column_as_wide_as_its_stroke() {
    let l = line(&[(75.0, 145.0), (115.0, 145.0)]);
    let p = plan(&[column(vec![item(vec![l], 3.0, Vec::new())], &[])]);
    let points = run(&p, 0);
    assert_eq!(points.len(), 202);
    assert!(
        points
            .iter()
            .all(|&(_, y)| ((y - 145.0).abs() - 1.5).abs() < 0.1)
    );
}

#[test]
fn c58_b_a_width_profile_sets_the_half_width_along_the_path() {
    // 1 mm at its start to 5 mm at its end: a 5 mm stroke, multipliers 0.2 to 1.
    let points = vec![
        WidthPoint::new(1, 0.0, 0.2, false).unwrap(),
        WidthPoint::new(2, 1.0, 1.0, false).unwrap(),
    ];
    let profile = curvyo_geometry_core::WidthProfile::new(points.clone(), false).unwrap();
    let l = line(&[(75.0, 145.0), (115.0, 145.0)]);
    let p = plan(&[column(vec![item(vec![l], 5.0, points)], &[])]);
    for (x, y) in run(&p, 0) {
        let half = 2.5 * profile.sample(((x - 75.0) / 40.0).clamp(0.0, 1.0)).unwrap();
        assert!(((y - 145.0).abs() - half).abs() < 0.1, "{x} {y} {half}");
    }
}

#[test]
fn c61_the_underlays_sew_before_the_top_in_one_block() {
    let all = [
        ("centre_walk", "true"),
        ("contour", "true"),
        ("zigzag_underlay", "true"),
    ];
    let p = plan(&[column(vec![item(rails(), 0.3, Vec::new())], &all)]);
    assert_eq!(p.blocks.len(), 1, "no jump or trim inside the block");
    let points = run(&p, 0);
    assert!(points.len() > 202 + 40);
    let walk: Vec<_> = points.iter().take(10).collect();
    assert!(
        walk.iter().all(|&&(_, y)| (y - 145.0).abs() < 0.1),
        "{walk:?}"
    );
}

#[test]
fn c67_the_settings_store_their_keys_and_damage_reads_as_the_default() {
    let s = EmbroiderySettings::default();
    let map = s.write(OpKind::SatinColumn, ThreadColour::default());
    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "centre_walk",
            "centre_walk_repeats",
            "centre_walk_stitch_mm",
            "contour",
            "contour_inset_mm",
            "contour_stitch_mm",
            "max_width_mm",
            "pull_comp_mm",
            "short_distance_mm",
            "short_inset_pct",
            "thread_colour",
            "zigzag_spacing_mm",
            "zigzag_underlay",
            "zigzag_underlay_spacing_mm",
        ],
        "the zigzag underlay inset is not stored until typed"
    );
    assert!((s.zigzag_underlay_inset().get() - 0.2).abs() < 1e-12);
    let s = edit_setting(OpKind::SatinColumn, s, "contour_inset_mm", "1").unwrap();
    assert!(
        (s.zigzag_underlay_inset().get() - 0.5).abs() < 1e-12,
        "half the contour's"
    );
    let s = edit_setting(OpKind::SatinColumn, s, "zigzag_underlay_inset_mm", "-0.3").unwrap();
    assert!((s.zigzag_underlay_inset().get() + 0.3).abs() < 1e-12);
    assert_eq!(
        s.write(OpKind::SatinColumn, ThreadColour::default())["zigzag_underlay_inset_mm"],
        -0.3
    );
    let mut damaged = map.clone();
    damaged.insert("zigzag_spacing_mm".into(), 0.into());
    damaged.insert("centre_walk_repeats".into(), 0.into());
    damaged.insert("short_inset_pct".into(), 80.into());
    let (read, _, count) = EmbroiderySettings::read(OpKind::SatinColumn, &damaged);
    assert_eq!(count, 3);
    assert_eq!(read, EmbroiderySettings::default());
    for (key, text, message) in [
        (
            "pull_comp_mm",
            "2.5",
            "Pull compensation is -0.50 to 2.00 mm.",
        ),
        ("short_inset_pct", "51", "Inset is 0 to 50 %."),
        ("short_distance_mm", "-1", "Distance is 0 to 2.00 mm."),
        ("centre_walk_repeats", "10", "Repeats is 1 to 9."),
        ("contour_inset_mm", "5.5", "Inset is -1.00 to 5.00 mm."),
        (
            "zigzag_underlay_spacing_mm",
            "0.4",
            "Spacing is 0.50 to 10.00 mm.",
        ),
        (
            "contour_stitch_mm",
            "0.5",
            "Stitch length is 1.0 to 10.0 mm.",
        ),
    ] {
        assert_eq!(
            edit_setting(
                OpKind::SatinColumn,
                EmbroiderySettings::default(),
                key,
                text
            ),
            Err(message.to_owned()),
            "{key}"
        );
    }
}
