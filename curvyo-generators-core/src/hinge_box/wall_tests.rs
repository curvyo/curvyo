//! Unit tests of the In wall hinge (spec `0167` criteria 36 to 39, ADR 0106 Amendment 3): the
//! hinge corners, the ear, the lid's cut-outs, the opening sweep and the frame.

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::{Degrees, ParamValue, StoredParams};

use super::ear::{self, cut_out_length};
use super::pivot::{Pivot, RUNNING_GAP};
use super::walls::{plates, ring_tab_centres};
use super::{Sizes, sizes_for_tests};
use crate::contour::{Contour, Seg};
use crate::outline::polar;
use crate::simple_check::assert_simple;

const Q: f64 = RUNNING_GAP;

fn sizes(entries: &[(&str, f64)], angle: f64) -> Sizes {
    let mut params: StoredParams = entries
        .iter()
        .map(|(key, value)| {
            (
                (*key).to_owned(),
                ParamValue::Length(Length::from_mm(*value)).to_stored(),
            )
        })
        .collect();
    params.insert(
        "hinge".to_owned(),
        ParamValue::Choice("wall".to_owned()).to_stored(),
    );
    params.insert(
        "hinge_angle".to_owned(),
        ParamValue::Angle(Degrees(angle)).to_stored(),
    );
    sizes_for_tests(&params)
}

fn pivot(s: &Sizes) -> Pivot {
    Pivot::new(s.thickness, s.angle)
}

fn assert_on_one_line(a: &[f64], b: &[f64], tolerance: f64, what: &str) {
    assert_eq!(
        a.len(),
        b.len(),
        "{what}: the mated edges have the same pieces"
    );
    assert_ne!(a.len(), 0, "{what}");
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() <= tolerance + 1e-9, "{what}: {x} against {y}");
    }
}

/// Whether the contour has a vertex at `(x, y)`.
fn has_vertex(contour: &Contour, (x, y): (f64, f64)) -> bool {
    contour
        .segs
        .iter()
        .any(|seg| libm::hypot(seg.start().x - x, seg.start().y - y) < 1e-9)
}

#[test]
fn the_hinge_wall_is_cut_out_where_the_cheek_walls_own_the_corner_and_both_runs_mate() {
    for t in [1.5, 2.0, 3.0, 4.5, 6.0] {
        for clearance in [0.0, 0.2] {
            let s = sizes(&[("thickness", t), ("clearance", clearance)], 120.0);
            let radius = pivot(&s).outer;
            let p = plates(&s);
            let (bottom, front, back, left, right) = (&p[0], &p[1], &p[2], &p[3], &p[4]);
            let what = format!("{t} mm, clearance {clearance}");
            let tol = clearance / 2.0;
            // The hinge wall's top corners: t wide, the ear's radius deep.
            let contour = back.contour();
            let w = s.outer_width();
            for corner in [(t, radius), (t, 0.0), (w - t, 0.0), (w - t, radius)] {
                assert!(has_vertex(&contour, corner), "{what}: {corner:?}");
            }
            // The cheek walls are solid there: their hinge-side edge is plain down to R_o.
            // `left` has the hinge wall at its right (edge 1), `right` at its left (edge 3).
            for (cheek, hinge_edge, catch_edge) in [(left, 1, 3), (right, 3, 1)] {
                let steps = cheek.steps(hinge_edge);
                assert!((steps[0] - radius).abs() < 1e-9, "{what}: {steps:?}");
                assert_on_one_line(&steps[1..], &back.steps(1), tol, &what);
                assert_on_one_line(&steps[1..], &back.steps(3), tol, &what);
                // The catch side keeps the full run of the Pin.
                assert_on_one_line(&cheek.steps(catch_edge), &front.steps(1), tol, &what);
                assert_on_one_line(&cheek.steps(catch_edge), &front.steps(3), tol, &what);
            }
            assert_on_one_line(&front.steps(2), &bottom.steps(0), tol, &what);
            assert_on_one_line(&back.steps(2), &bottom.steps(2), tol, &what);
            assert_on_one_line(&left.steps(2), &bottom.steps(3), tol, &what);
            assert_on_one_line(&right.steps(2), &bottom.steps(1), tol, &what);
        }
    }
}

/// The least distance from `point` to `seg`.
fn distance(seg: &Seg, point: Point) -> f64 {
    match *seg {
        Seg::Line { from, to } => {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let along = ((point.x - from.x) * dx + (point.y - from.y) * dy) / (dx * dx + dy * dy);
            let along = along.clamp(0.0, 1.0);
            libm::hypot(from.x + along * dx - point.x, from.y + along * dy - point.y)
        }
        Seg::Arc {
            centre,
            radius,
            from,
            sweep,
        } => {
            let tau = std::f64::consts::TAU;
            let angle = libm::atan2(point.y - centre.y, point.x - centre.x);
            let turned = if sweep >= 0.0 {
                (angle - from).rem_euclid(tau)
            } else {
                (from - angle).rem_euclid(tau)
            };
            if turned <= sweep.abs() {
                (libm::hypot(point.x - centre.x, point.y - centre.y) - radius).abs()
            } else {
                let to_start = libm::hypot(seg.start().x - point.x, seg.start().y - point.y);
                let to_end = libm::hypot(seg.end().x - point.x, seg.end().y - point.y);
                to_start.min(to_end)
            }
        }
    }
}

#[test]
fn the_ear_stands_ten_mm_above_the_top_and_13_2_mm_behind_the_hinge_wall_at_the_defaults() {
    for (angle, behind) in [(120.0, 13.2), (150.0, 16.7)] {
        let s = sizes(&[], angle);
        let p = plates(&s);
        let pivot = pivot(&s);
        let d = s.outer_depth();
        let right = ear::cheek(&p[4], &pivot, false);
        let b = right[0].bounds();
        assert!((-b.1 - 10.0).abs() < 1e-9, "{angle}: above {}", -b.1);
        assert!((-b.0 - behind).abs() < 0.05, "{angle}: behind {}", -b.0);
        let left = ear::cheek(&p[3], &pivot, true);
        let b = left[0].bounds();
        assert!(
            (b.2 - d - behind).abs() < 0.05,
            "{angle}: left behind {}",
            b.2 - d
        );
        for cheek in [&right, &left] {
            let hole = cheek[1].bounds();
            assert!((hole.2 - hole.0 - 9.4).abs() < 1e-9, "hole diameter");
            assert!((hole.3 - hole.1 - 9.4).abs() < 1e-9, "hole diameter");
        }
    }
}

#[test]
fn no_contour_of_the_cheek_wall_comes_nearer_the_hole_than_the_ear_ring() {
    for t in [1.5, 3.0, 6.0] {
        for angle in [110.0, 120.0, 135.0, 150.0] {
            let s = sizes(&[("thickness", t)], angle);
            let p = plates(&s);
            let pivot = pivot(&s);
            for (plate, back_at_right) in [(&p[3], true), (&p[4], false)] {
                let cheek = ear::cheek(plate, &pivot, back_at_right);
                let hole = &cheek[1];
                let Seg::Arc { centre, radius, .. } = hole.segs[0] else {
                    panic!("the hole is a circle");
                };
                assert!((radius - pivot.hole).abs() < 1e-12);
                let nearest = cheek[0]
                    .segs
                    .iter()
                    .map(|seg| distance(seg, centre))
                    .fold(f64::MAX, f64::min);
                assert!(
                    nearest >= pivot.outer - 1e-9,
                    "{t} {angle}: the outline {nearest} from the axis"
                );
                let ring = nearest - pivot.hole;
                assert!(ring >= 4.0 * t / 3.0 - Q - 1e-9, "{t} {angle}: ring {ring}");
            }
        }
    }
    let ring = Pivot::new(3.0, 120.0_f64.to_radians());
    assert!((ring.outer - ring.hole - 3.8).abs() < 1e-9);
}

#[test]
fn the_lid_is_cut_out_a_thickness_deep_to_8_7_mm_in_front_of_the_hinge_wall() {
    let s = sizes(&[], 120.0);
    let pivot = pivot(&s);
    assert!((cut_out_length(&pivot) - 20.2).abs() < 0.05);
    let (width, depth, t) = (s.outer_width(), s.outer_depth(), s.thickness);
    let plate = ear::lid_plate(&pivot, width, depth);
    let lid = ear::lid(&plate, &pivot, depth);
    let length = depth + pivot.behind + pivot.tail;
    let height = width - 2.0 * Q;
    let cut = depth - pivot.outer - Q;
    assert!((cut - (depth - 8.7)).abs() < 1e-9);
    let axis = depth + pivot.behind;
    let (near, far) = (axis - pivot.pin / 2.0, axis + pivot.pin / 2.0);
    for corner in [
        (0.0, 0.0),
        (cut, 0.0),
        (cut, t),
        (near, t),
        (near, -Q),
        (far, -Q),
        (far, t),
        (length, t),
        (length, height - t),
        (far, height - t),
        (far, height + Q),
        (near, height + Q),
        (near, height - t),
        (cut, height - t),
        (cut, height),
        (0.0, height),
    ] {
        assert!(has_vertex(&lid, corner), "{corner:?}");
    }
    assert_eq!(lid.segs.len(), 16, "the lid is these sixteen corners");
    // The lid's back part between the ears: a running gap from each ear's inner face.
    let between = height - 2.0 * t;
    assert!((between - (width - 2.0 * t - 2.0 * Q)).abs() < 1e-9);
}

/// Whether `(y, z)` lies inside the hinge wall (outer face y = 0, top z = 0).
fn in_hinge_wall((y, z): (f64, f64), t: f64) -> bool {
    y > 1e-6 && y < t - 1e-6 && z < -1e-6
}

#[test]
fn opening_the_lid_keeps_a_running_gap_from_the_ears_and_stops_on_the_hinge_wall() {
    for t in [1.5, 3.0, 6.0] {
        for angle in [110.0, 120.0, 135.0, 150.0] {
            let s = sizes(&[("thickness", t)], angle);
            let p = plates(&s);
            let pivot = pivot(&s);
            let what = format!("{t} mm, {angle} degrees");
            // The ear in the section plane (y = the plate's x, z = minus its y): the pieces of
            // the right cheek's outline above the top or behind the hinge wall.
            let cheek = ear::cheek(&p[4], &pivot, false);
            let ear: Vec<Seg> = cheek[0]
                .segs
                .iter()
                .copied()
                .filter(|seg| {
                    let middle = match *seg {
                        Seg::Line { from, to } => {
                            Point::new(f64::midpoint(from.x, to.x), f64::midpoint(from.y, to.y))
                        }
                        Seg::Arc {
                            centre,
                            radius,
                            from,
                            sweep,
                        } => polar(centre, radius, from + sweep / 2.0),
                    };
                    middle.y < -1e-9 || middle.x < -1e-9
                })
                .collect();
            assert!(ear.len() >= 3, "{what}: the ear's tangents and arc");
            // The lid over the cheek wall: its cut-out's end face and the faces in front.
            let end = pivot.outer + Q;
            let mut over = Vec::new();
            for k in 0..=40 {
                let z = t * f64::from(k) / 40.0;
                over.push((end, z));
                let y = end + 4.0 * t * f64::from(k) / 40.0;
                over.push((y, 0.0));
                over.push((y, t));
            }
            // The lid's section between the ears, for the hinge wall: tail to ahead of the axis.
            let back = -(pivot.behind + pivot.tail);
            let mut between = Vec::new();
            for k in 0..=200 {
                let y = back + (t - back) * f64::from(k) / 200.0;
                between.push((y, 0.0));
                between.push((y, t));
            }
            for k in 0..=20 {
                between.push((back, t * f64::from(k) / 20.0));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = (angle * 2.0) as u32;
            for step in 0..steps {
                let turn = (f64::from(step) * 0.5).to_radians();
                for point in &over {
                    let (y, z) = pivot.turned(*point, turn);
                    assert!(z > -1e-6, "{what}: into the cheek's top at step {step}");
                    let screen = Point::new(y, -z);
                    let gap = ear
                        .iter()
                        .map(|seg| distance(seg, screen))
                        .fold(f64::MAX, f64::min);
                    assert!(gap >= Q - 1e-6, "{what}: {gap} from the ear at step {step}");
                }
                for point in &between {
                    let at = pivot.turned(*point, turn);
                    assert!(
                        !in_hinge_wall(at, t),
                        "{what}: into the hinge wall at {step}"
                    );
                }
            }
            let corner = pivot.turned((back, 0.0), angle.to_radians());
            assert!(
                corner.0.abs() < 0.1,
                "{what}: first contact at y {}",
                corner.0
            );
            assert!(-corner.1 >= t / 2.0 - 1e-6, "{what}: depth {}", -corner.1);
        }
    }
}

#[test]
fn the_frame_tabs_start_two_thicknesses_in_front_of_the_ear() {
    for t in [1.5, 3.0, 6.0] {
        let s = sizes(&[("thickness", t)], 120.0);
        let ring = s.ring.unwrap();
        let centres = ring_tab_centres(&s, ring);
        assert!(!centres.is_empty(), "{t}");
        assert!(centres[0] - ring >= pivot(&s).outer + 2.0 * t - 1e-9, "{t}");
    }
}

#[test]
fn the_cheek_walls_and_the_lid_are_simple_at_kerf_zero_and_two_tenths() {
    for t in [1.5, 3.0, 6.0] {
        for kerf in [0.0, 0.2] {
            let s = sizes(&[("thickness", t), ("kerf", kerf)], 120.0);
            let p = plates(&s);
            let pivot = pivot(&s);
            let what = format!("{t} mm kerf {kerf}");
            for (plate, back_at_right) in [(&p[3], true), (&p[4], false)] {
                for contour in ear::cheek(plate, &pivot, back_at_right) {
                    assert_simple(&contour.offset(kerf / 2.0).to_path(), &what);
                }
            }
            let plate = ear::lid_plate(&pivot, s.outer_width(), s.outer_depth());
            let lid = ear::lid(&plate, &pivot, s.outer_depth());
            assert_simple(&lid.offset(kerf / 2.0).to_path(), &what);
        }
    }
}

#[test]
fn the_advanced_joint_layout_fits_the_shortened_hinge_run_and_both_runs_still_mate() {
    for (pattern, count, joint, height) in [
        ("centred", None, 10.0, 16.0),
        ("centred", Some(3), 6.0, 40.0),
        ("even", Some(5), 6.0, 50.0),
    ] {
        let mut params: StoredParams = [
            ("hinge", ParamValue::Choice("wall".to_owned())),
            ("joint_pattern", ParamValue::Choice(pattern.to_owned())),
            ("finger_width", ParamValue::Length(Length::from_mm(joint))),
            ("inner_height", ParamValue::Length(Length::from_mm(height))),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_stored()))
        .collect();
        if let Some(n) = count {
            params.insert("joint_count".to_owned(), ParamValue::Count(n).to_stored());
        }
        let s = sizes_for_tests(&params);
        let what = format!("{pattern} {count:?} {joint} mm at {height} mm");
        assert!(s.hinge_run.is_some(), "{what}");
        let p = plates(&s);
        let (front, back, left, right) = (&p[1], &p[2], &p[3], &p[4]);
        if height >= 40.0 {
            assert!(back.steps(1).len() >= 2, "{what}: fingers below the ear");
        }
        for (cheek, hinge_edge, catch_edge) in [(left, 1, 3), (right, 3, 1)] {
            // A run shorter than one finger is a single piece of the hinge wall: no step.
            let steps = cheek.steps(hinge_edge);
            assert_eq!(steps[1..], back.steps(1), "{what}");
            assert_eq!(steps[1..], back.steps(3), "{what}");
            assert_eq!(cheek.steps(catch_edge), front.steps(1), "{what}");
        }
        let pivot = pivot(&s);
        for (plate, back_at_right) in [(left, true), (right, false)] {
            for contour in ear::cheek(plate, &pivot, back_at_right) {
                assert_simple(&contour.to_path(), &what);
            }
        }
        assert_simple(&back.outline(0.0), &what);
    }
}
