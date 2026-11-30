//! The part badges and the glue hatch of the hinge box (spec `0167` criteria 49 and 50).

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::{
    Degrees, GenerateRequest, Generated, Mark, ParamValue, Seed, StoredParams,
};

use super::generate;
use super::marks::{bounds, flat, in_material};

fn run(hinge: &str, side: &str, seat: bool, catch: bool) -> Generated {
    let entries = [
        ("hinge", ParamValue::Choice(hinge.to_owned())),
        ("hinge_side", ParamValue::Choice(side.to_owned())),
        ("lid_seat", ParamValue::Switch(seat)),
        ("catch", ParamValue::Switch(catch)),
        ("angle", ParamValue::Angle(Degrees(120.0))),
        ("thickness", ParamValue::Length(Length::from_mm(3.0))),
    ];
    let params: StoredParams = entries
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.to_stored()))
        .collect();
    generate(&GenerateRequest {
        kind: "curvyo.generators/hinge-box",
        params: &params,
        seed: Seed(1),
        edit: None,
        glyphs: None,
    })
}

fn rings(g: &Generated, key: &str) -> Vec<Vec<Point>> {
    g.parts
        .iter()
        .find(|p| p.key == key)
        .unwrap()
        .paths
        .iter()
        .map(flat)
        .collect()
}

fn pieces(g: &Generated) -> Vec<(u32, Point, f64)> {
    g.marks
        .on_parts
        .iter()
        .filter_map(|m| match m {
            Mark::Piece {
                number, at, length, ..
            } => Some((*number, *at, length.as_mm())),
            _ => None,
        })
        .collect()
}

fn glue(g: &Generated) -> Vec<&Vec<Point>> {
    g.marks
        .on_parts
        .iter()
        .filter_map(|m| match m {
            Mark::Glue { outline } => Some(outline),
            _ => None,
        })
        .collect()
}

fn centroid(points: &[Point]) -> Point {
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f64;
    Point::new(
        points.iter().map(|p| p.x).sum::<f64>() / n,
        points.iter().map(|p| p.y).sum::<f64>() / n,
    )
}

#[test]
fn the_numbers_follow_the_generated_parts_for_every_hinge_side_and_frame() {
    for (hinge, with_frame) in [("pin", 11), ("band", 7), ("wall", 9)] {
        for side in ["back", "left", "right", "front"] {
            for seat in [true, false] {
                let g = run(hinge, side, seat, hinge == "wall");
                let count = with_frame - usize::from(!seat);
                assert_eq!(g.parts.len(), count, "{hinge} {side} {seat}");
                let pieces = pieces(&g);
                assert_eq!(pieces.len(), count);
                for (index, (number, at, _)) in pieces.iter().enumerate() {
                    assert_eq!(*number as usize, index + 1);
                    let paths: Vec<Vec<Point>> = g.parts[index].paths.iter().map(flat).collect();
                    assert!(
                        in_material(&paths, *at),
                        "{hinge} {side} {seat}: badge {number} ({}) lies on its part",
                        g.parts[index].key
                    );
                }
            }
        }
    }
}

#[test]
fn the_order_is_lid_plates_frame_then_bearings_and_discs() {
    let keys = |g: &Generated| {
        g.parts
            .iter()
            .map(|p| p.key.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys(&run("pin", "back", true, false)),
        [
            "lid",
            "bottom",
            "front",
            "back",
            "left",
            "right",
            "ring",
            "bearing-left",
            "bearing-right",
            "disc-left",
            "disc-right"
        ]
    );
    assert_eq!(
        keys(&run("wall", "back", false, false)),
        [
            "lid",
            "bottom",
            "front",
            "back",
            "left",
            "right",
            "disc-left",
            "disc-right"
        ]
    );
}

#[test]
fn the_band_lid_badge_stands_on_the_free_leaf() {
    let g = run("band", "back", true, true);
    let lid = rings(&g, "lid");
    let (x0, _, _, _) = bounds(&lid[0]);
    let free = super::band::leaves(
        &super::sizes_for_tests(&stored_band()),
        super::sizes_for_tests(&stored_band()).radius.unwrap(),
        super::sizes_for_tests(&stored_band()).outer_depth(),
    )
    .free;
    let (_, at, _) = pieces(&g)[0];
    assert!(
        at.x - x0 < free && at.x - x0 > 0.0,
        "{} of {free}",
        at.x - x0
    );
    assert!(in_material(&lid, at));
}

fn stored_band() -> StoredParams {
    [
        ("hinge", ParamValue::Choice("band".to_owned())),
        ("catch", ParamValue::Switch(true)),
        ("angle", ParamValue::Angle(Degrees(120.0))),
        ("thickness", ParamValue::Length(Length::from_mm(3.0))),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), v.to_stored()))
    .collect()
}

#[test]
fn the_length_of_a_badge_is_the_parts_shorter_side_so_small_parts_drop_first() {
    let g = run("pin", "back", true, false);
    let lengths: Vec<f64> = pieces(&g).iter().map(|p| p.2).collect();
    let bottom = lengths[1];
    let disc = lengths[9];
    assert!(bottom > 60.0, "the bottom {bottom}");
    assert!(disc < 12.0 && disc > 5.0, "the disc {disc}");
}

#[test]
fn glue_marks_per_hinge_pin_four_in_wall_two_band_none() {
    assert_eq!(glue(&run("pin", "back", true, false)).len(), 4);
    assert_eq!(glue(&run("wall", "back", true, false)).len(), 2);
    assert!(glue(&run("band", "back", true, true)).is_empty());
}

#[test]
fn every_glue_area_lies_on_the_part_it_marks() {
    for hinge in ["pin", "wall"] {
        let g = run(hinge, "back", true, false);
        let marks = glue(&g);
        let lid = rings(&g, "lid");
        let (lx0, ly0, lx1, ly1) = bounds(&lid[0]);
        // The first two sit on the lid, a pin each side, inside its bounding box.
        for outline in &marks[..2] {
            for p in outline.iter() {
                assert!(p.x >= lx0 - 1e-6 && p.x <= lx1 + 1e-6, "{hinge} x {}", p.x);
                assert!(p.y >= ly0 - 1e-6 && p.y <= ly1 + 1e-6, "{hinge} y {}", p.y);
            }
            assert!(in_material(&lid, centroid(outline)), "{hinge}: on the pin");
        }
        assert!(centroid(marks[0]).y < centroid(marks[1]).y);
        assert!(marks.iter().all(|m| m.len() >= 4), "a real area");
        if hinge == "pin" {
            // The bearing's lobe on the left wall, then the right wall (layout order).
            for (outline, key) in marks[2..].iter().zip(["left", "right"]) {
                let wall = rings(&g, key);
                for p in outline.iter() {
                    let (x0, y0, x1, y1) = bounds(&wall[0]);
                    assert!(p.x >= x0 - 1e-6 && p.x <= x1 + 1e-6);
                    assert!(p.y >= y0 - 1e-6 && p.y <= y1 + 1e-6);
                }
                assert!(in_material(&wall, centroid(outline)), "{key}: on the wall");
            }
        }
    }
}

#[test]
fn the_glue_of_the_two_walls_is_mirrored_about_the_back_wall() {
    let g = run("pin", "back", true, false);
    let marks = glue(&g);
    let (left, right) = (centroid(marks[2]), centroid(marks[3]));
    let (lw, rw) = (rings(&g, "left"), rings(&g, "right"));
    let (lx0, _, lx1, _) = bounds(&lw[0]);
    let (rx0, _, rx1, _) = bounds(&rw[0]);
    // Back at the right on the left wall and at the left on the right wall.
    assert!((lx1 - left.x - (right.x - rx0)).abs() < 0.2, "{lx0} {rx1}");
}

#[test]
fn marks_change_no_part() {
    for hinge in ["pin", "band", "wall"] {
        let g = run(hinge, "left", true, false);
        assert!(g.marks.on_footprint.is_empty());
        assert!(
            g.marks
                .on_parts
                .iter()
                .all(|m| matches!(m, Mark::Piece { .. } | Mark::Glue { .. }))
        );
        for part in &g.parts {
            assert!(!part.paths.is_empty());
        }
    }
}
