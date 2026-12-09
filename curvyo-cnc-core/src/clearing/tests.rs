#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{Point, Vec2};

use super::*;
use crate::profile_toolpath::ItemLoops;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn plan(clearing: Clearing) -> ClearPlan {
    ClearPlan {
        clearing,
        radius: 3.0,
        step: 2.4,
        offset: 0.0,
        leave: 0.0,
        engagement: 0.15,
        spacing: 5.4,
        pattern: Pattern::Grid,
        finish: true,
        climb: false,
    }
}

fn cleared(loops: ItemLoops) -> Cleared {
    match loops {
        ItemLoops::Cleared(c) => c,
        other => panic!("{other:?}"),
    }
}

#[test]
fn c138_the_grid_spreads_over_the_region_at_most_spacing_apart() {
    let item = [rect(0.0, 0.0, 40.0, 40.0)];
    let grid = cleared(pocket_item(&item, &plan(Clearing::Plunge)));
    // The region is 34 mm wide: 7 steps of 4.857 mm, 8 x 8 holes.
    assert_eq!(grid.holes.len(), 64);
    let mut staggered = plan(Clearing::Plunge);
    staggered.pattern = Pattern::Staggered;
    let s = cleared(pocket_item(&item, &staggered));
    assert_eq!(s.holes.len(), 4 * 8 + 4 * 7);
    let mut leave = plan(Clearing::Plunge);
    leave.leave = 0.3;
    let l = cleared(pocket_item(&item, &leave));
    let inset = 3.0 + 0.3 - 0.01;
    assert!(
        l.holes
            .iter()
            .all(|h| h.x >= inset && h.x <= 40.0 - inset && h.y >= inset && h.y <= 40.0 - inset)
    );
}

#[test]
fn c138_without_finish_only_the_holes_are_made() {
    let mut p = plan(Clearing::Plunge);
    p.finish = false;
    let c = cleared(pocket_item(&[rect(0.0, 0.0, 40.0, 40.0)], &p));
    assert!(c.paths.is_empty() && !c.holes.is_empty());
}

#[test]
fn c147_c148_offset_0_keeps_the_outlines_and_a_vanished_area_is_gone() {
    let item = [rect(0.0, 0.0, 10.0, 10.0)];
    assert_eq!(pocket_area(&item, 0.0), Some(item.to_vec()));
    let mut p = plan(Clearing::Rings);
    p.offset = -6.0;
    assert_eq!(pocket_item(&item, &p), ItemLoops::Gone);
    p.offset = 2.0;
    let ItemLoops::Rings(rings) = pocket_item(&item, &p) else {
        panic!("rings");
    };
    let xs: Vec<f64> = rings.rings[0].points.iter().map(|q| q.x).collect();
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((lo - (-2.0 + 3.0)).abs() < 0.02, "{lo}");
}

#[test]
fn c137_adaptive_enters_by_a_helix_and_ends_on_the_walls_contour() {
    let item = [rect(0.0, 0.0, 30.0, 20.0)];
    let c = cleared(pocket_item(&item, &plan(Clearing::Adaptive)));
    let helix = c.entry.unwrap();
    assert!((helix.radius - 3.0).abs() < 1e-9);
    let last = c.paths.last().unwrap();
    // The contour is the Rings' first ring: 24 x 14 mm, closed on its start.
    let xs = last.points.iter().map(|q| q.x);
    let width = xs.clone().fold(f64::NEG_INFINITY, f64::max) - xs.fold(f64::INFINITY, f64::min);
    assert!((width - 24.0).abs() < 0.01, "{width}");
    assert_eq!(last.points.first(), last.points.last());
}
