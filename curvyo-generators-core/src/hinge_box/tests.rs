//! Unit tests of the Pin pivot (ADR 0106 decision 4, spec `0167` criteria 7 and 8) and the Band
//! leaves (criterion 5).

use super::band::back_leaf;
use super::pivot::{Pivot, RUNNING_GAP};

fn pivot(t: f64, degrees: f64) -> Pivot {
    Pivot::new(t, degrees * (core::f64::consts::PI / 180.0))
}

#[test]
fn the_axis_and_the_tail_follow_the_table_of_adr_0106() {
    // (t, angle, a, L, delta) from ADR 0106 decision 4, rounded there to 0.1 mm (a to 0.05).
    let table = [
        (1.5, 120.0, 2.45, 3.6, 2.0),
        (3.0, 110.0, 4.7, 9.6, 7.0),
        (3.0, 120.0, 4.7, 6.8, 3.6),
        (3.0, 150.0, 8.2, 8.6, 1.5),
        (6.0, 120.0, 9.2, 13.2, 6.9),
        (6.0, 150.0, 16.4, 17.2, 3.0),
    ];
    for (t, angle, a, tail, delta) in table {
        let p = pivot(t, angle);
        assert!((p.behind - a).abs() < 0.06, "{t} {angle}: a {}", p.behind);
        assert!((p.tail - tail).abs() < 0.06, "{t} {angle}: L {}", p.tail);
        assert!(
            (p.contact_depth() - delta).abs() < 0.06,
            "{t} {angle}: delta {}",
            p.contact_depth()
        );
        assert!(p.behind >= p.hole - 1e-9);
        assert!(p.contact_depth() >= t / 2.0 - 1e-6, "{t} {angle}");
    }
}

#[test]
fn the_pin_sizes_derive_from_the_thickness() {
    let p = pivot(3.0, 120.0);
    assert!((p.disc - 4.5).abs() < 1e-9);
    assert!((p.hole - 4.7).abs() < 1e-9);
    assert!((p.outer - 8.5).abs() < 1e-9);
    // The ring behind the slot keeps one thickness; the rest of the circle is the pin.
    assert!((p.back_reach() - 1.5).abs() < 1e-9);
    assert!((p.front_reach() - 18.0_f64.sqrt()).abs() < 1e-9);
    assert!((p.pin - (1.5 + 18.0_f64.sqrt())).abs() < 1e-9);
    assert!((p.hole - p.disc - RUNNING_GAP).abs() < 1e-12);
}

/// Whether the point `(y, z)` lies inside the back wall (outer face y = 0, top z = 0).
fn in_back_wall((y, z): (f64, f64), t: f64) -> bool {
    y > 1e-6 && y < t - 1e-6 && z < -1e-6
}

#[test]
fn opened_to_the_angle_the_tail_meets_the_back_wall_first_and_never_before() {
    for t in [1.5, 3.0, 6.0] {
        for angle in [110.0, 120.0, 135.0, 150.0] {
            let p = pivot(t, angle);
            // The lid's section behind and just ahead of the axis, its outline sampled.
            let back = -(p.behind + p.tail);
            let ahead = t;
            let mut outline = Vec::new();
            for k in 0..=200 {
                let y = back + (ahead - back) * f64::from(k) / 200.0;
                outline.push((y, 0.0));
                outline.push((y, t));
            }
            for k in 0..=20 {
                let z = t * f64::from(k) / 20.0;
                outline.push((back, z));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = (angle * 2.0) as u32;
            for step in 0..steps {
                let turn = f64::from(step) * 0.5 * (core::f64::consts::PI / 180.0);
                for point in &outline {
                    let at = p.turned(*point, turn);
                    assert!(
                        !in_back_wall(at, t),
                        "{t} mm, {angle}: lid enters the wall at {} degrees",
                        f64::from(step) * 0.5
                    );
                    assert!(
                        at.0 < 1e-6 || at.1 > -1e-6,
                        "{t} {angle}: lid below the top"
                    );
                }
            }
            let corner = p.turned((back, 0.0), angle * (core::f64::consts::PI / 180.0));
            assert!(
                corner.0.abs() < 1e-6,
                "{t} {angle}: contact at y {}",
                corner.0
            );
            assert!(
                -corner.1 >= t / 2.0 - 1e-6,
                "{t} {angle}: depth {}",
                -corner.1
            );
            assert!((-corner.1 - p.contact_depth()).abs() < 1e-9);
        }
    }
}

#[test]
fn the_band_back_leaf_is_five_thicknesses_and_the_joint() {
    assert!((back_leaf(3.0, 6.0) - 21.0).abs() < 1e-12);
}

mod plates {
    use curvyo_document_core::Length;
    use curvyo_extension_core::{ParamValue, StoredParams};

    use super::super::band::leaves;
    use super::super::walls::{plates, ring_tab_centres, side_tab};
    use super::super::{Hinge, Sizes, sizes_for_tests};
    use crate::contour::Contour;
    use crate::plate::Edge;
    use crate::simple_check::assert_simple;

    fn sizes(hinge: &str, entries: &[(&str, f64)]) -> Sizes {
        sizes_at(hinge, entries, 120.0)
    }

    fn sizes_at(hinge: &str, entries: &[(&str, f64)], angle: f64) -> Sizes {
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
            ParamValue::Choice(hinge.to_owned()).to_stored(),
        );
        params.insert(
            "hinge_angle".to_owned(),
            ParamValue::Angle(curvyo_extension_core::Degrees(angle)).to_stored(),
        );
        sizes_for_tests(&params)
    }

    fn assert_on_one_line(a: &[f64], b: &[f64], tolerance: f64) {
        assert_eq!(a.len(), b.len(), "the mated edges have the same pieces");
        assert_ne!(a.len(), 0);
        for (x, y) in a.iter().zip(b) {
            assert!((x - y).abs() <= tolerance + 1e-9, "{x} against {y}");
        }
    }

    #[test]
    fn the_base_and_every_wall_mate_at_five_thicknesses() {
        for hinge in ["pin", "band"] {
            for t in [1.5, 2.0, 3.0, 4.5, 6.0] {
                for clearance in [0.0, 0.2] {
                    let s = sizes(hinge, &[("thickness", t), ("clearance", clearance)]);
                    let p = plates(&s);
                    let (bottom, front, back, left, right) = (&p[0], &p[1], &p[2], &p[3], &p[4]);
                    let tol = clearance / 2.0;
                    assert_on_one_line(&front.steps(2), &bottom.steps(0), tol);
                    assert_on_one_line(&back.steps(2), &bottom.steps(2), tol);
                    assert_on_one_line(&left.steps(2), &bottom.steps(3), tol);
                    assert_on_one_line(&right.steps(2), &bottom.steps(1), tol);
                    assert_on_one_line(&front.steps(3), &left.steps(1), tol);
                    assert_on_one_line(&front.steps(1), &right.steps(3), tol);
                    // The Band's back wall is a thickness taller: its vertical joints sit that
                    // much lower on its plate.
                    let shift = if s.hinge == Hinge::Band { t } else { 0.0 };
                    let shifted: Vec<f64> = left.steps(3).iter().map(|y| y + shift).collect();
                    assert_on_one_line(&back.steps(1), &shifted, tol);
                }
            }
        }
    }

    /// The along-edge places where the side wall's top edge steps, from the back.
    fn top_runs(edge: &Edge, length: f64, back_at_right: bool) -> Vec<(f64, f64, f64)> {
        let Edge::Runs(runs) = edge else {
            return Vec::new();
        };
        let mut from_back: Vec<(f64, f64, f64)> = runs
            .iter()
            .map(|&(a, b, inset)| {
                if back_at_right {
                    (length - b, length - a, inset)
                } else {
                    (a, b, inset)
                }
            })
            .collect();
        from_back.sort_by(|x, y| x.0.total_cmp(&y.0));
        from_back
    }

    #[test]
    fn the_frame_tabs_meet_the_side_wall_notches_and_keep_clear_of_the_band_tab() {
        for hinge in ["pin", "band", "wall"] {
            for t in [1.5, 3.0, 6.0] {
                for clearance in [0.0, 0.2] {
                    let s = sizes(hinge, &[("thickness", t), ("clearance", clearance)]);
                    let ring = s.ring.unwrap();
                    let centres = ring_tab_centres(&s);
                    assert!(!centres.is_empty(), "{hinge} {t}");
                    let p = plates(&s);
                    for (plate, back_at_right) in [(&p[3], true), (&p[4], false)] {
                        let runs = top_runs(&plate.edges[0], s.outer_depth(), back_at_right);
                        let notches: Vec<&(f64, f64, f64)> =
                            runs.iter().filter(|r| r.2 > 0.0).collect();
                        assert_eq!(notches.len(), centres.len());
                        for (notch, centre) in notches.iter().zip(&centres) {
                            assert!((f64::midpoint(notch.0, notch.1) - centre).abs() < 1e-9);
                            let width = notch.1 - notch.0;
                            assert!((width - 2.0 * ring - clearance / 2.0).abs() < 1e-9);
                            assert!((notch.2 - ring).abs() < 1e-12);
                        }
                        let tabs: Vec<&(f64, f64, f64)> =
                            runs.iter().filter(|r| r.2 < 0.0).collect();
                        if s.hinge == Hinge::Band {
                            assert_eq!(tabs.len(), 1);
                            let (a, b) = side_tab(&s);
                            assert!((tabs[0].0 - a).abs() < 1e-9 && (tabs[0].1 - b).abs() < 1e-9);
                            assert!(notches[0].0 - b >= 2.0 * t - 1e-9, "2 t clear of the tab");
                        } else {
                            assert_eq!(tabs.len(), 0);
                        }
                    }
                }
            }
        }
    }

    fn bounds(contours: &[Contour]) -> (f64, f64, f64, f64) {
        contours[0].bounds()
    }

    #[test]
    fn the_band_leaves_add_up_to_the_lid_for_three_sizes_thicknesses_and_angles() {
        for (w, d) in [(120.0, 80.0), (200.0, 150.0), (60.0, 120.0)] {
            for t in [1.5, 3.0, 6.0] {
                for angle in [90.0, 120.0, 180.0] {
                    let s = sizes_at(
                        "band",
                        &[("inner_width", w), ("inner_depth", d), ("thickness", t)],
                        angle,
                    );
                    let r = s.radius.unwrap();
                    let l = leaves(&s, r, s.outer_depth());
                    assert!((l.back - (5.0 * t + s.joint)).abs() < 1e-9);
                    assert!((l.band - s.angle * (r + t / 2.0)).abs() < 1e-9);
                    assert!((l.back + l.band + l.free - s.outer_depth()).abs() < 1e-9);
                    assert!(l.free >= 4.0 * t - 1e-9, "the free leaf keeps 4 t");
                    let pattern = crate::slit_bend::SlitPattern {
                        kind: crate::slit_bend::SlitKind::Offset,
                        width: Length::from_mm(0.3),
                        spacing: Length::from_mm(2.0),
                        bridge: Length::from_mm(t),
                        rows: 2,
                    };
                    let lid = super::super::band::lid(&s, r, pattern, false);
                    let b = bounds(&lid);
                    assert!((b.2 - b.0 - s.outer_depth()).abs() < 0.1, "lid length");
                    assert!((b.3 - b.1 - s.outer_width()).abs() < 0.1, "lid width");
                }
            }
        }
    }

    #[test]
    fn the_defaults_give_a_21_mm_back_leaf_a_22_mm_band_and_a_43_mm_free_leaf() {
        let s = sizes("band", &[]);
        let r = s.radius.unwrap();
        assert!((r - 9.0).abs() < 1e-9);
        let l = leaves(&s, r, s.outer_depth());
        assert!((l.back - 21.0).abs() < 0.05, "{}", l.back);
        assert!((l.band - 22.0).abs() < 0.05, "{}", l.band);
        assert!((l.free - 43.0).abs() < 0.05, "{}", l.free);
    }

    #[test]
    fn every_plate_and_frame_is_a_simple_polygon_at_kerf_zero_and_two_tenths() {
        for hinge in ["pin", "band", "wall"] {
            for t in [1.5, 3.0, 6.0] {
                for kerf in [0.0, 0.2] {
                    let s = sizes(hinge, &[("thickness", t), ("kerf", kerf)]);
                    for (index, plate) in plates(&s).iter().enumerate() {
                        assert_simple(
                            &plate.outline(kerf),
                            &format!("{hinge} plate {index} at {t} mm"),
                        );
                    }
                    let frame = super::super::walls::frame(&s, s.ring.unwrap());
                    for contour in &frame.contours {
                        assert_simple(
                            &contour.offset(kerf / 2.0).to_path(),
                            &format!("{hinge} frame at {t}"),
                        );
                    }
                }
            }
        }
    }
}

/// The catch (spec `0167` criteria 20 to 23, ADR 0106 Amendment 2 decisions 2 to 5).
mod catches {
    use curvyo_extension_core::{GenerateRequest, ParamValue, Seed, StoredParams};

    use super::super::catch::{
        CATCH_PRESS, cheeks, far_end, inset, least_wall, notch_depth, notches, widest_hollow,
    };
    use super::super::pivot::{Pivot, RUNNING_GAP};
    use super::super::{Hinge, Sizes, band, sizes_for_tests};
    use crate::simple_check::assert_simple;

    const P: f64 = CATCH_PRESS;
    const Q: f64 = RUNNING_GAP;

    fn stored(entries: &[(&str, ParamValue)]) -> StoredParams {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.to_stored()))
            .collect()
    }

    fn mm(value: f64) -> ParamValue {
        ParamValue::Length(curvyo_document_core::Length::from_mm(value))
    }

    #[test]
    fn the_default_lugs_run_15_to_21_and_105_to_111_mm_between_cheeks_2t_less_p_apart() {
        let (t, length) = (3.0, 126.0);
        let n = notches(t, length, inset(t, length, false, None));
        assert!((n[0].1 - 15.0).abs() < 1e-9 && (n[1].0 - 21.0).abs() < 1e-9);
        assert!((n[2].1 - 105.0).abs() < 1e-9 && (n[3].0 - 111.0).abs() < 1e-9);
        assert!((n[1].1 - n[0].0 - 12.3).abs() < 1e-9, "one catch 12.3 mm");
        let c = cheeks(t, length, inset(t, length, false, None));
        for pair in [(0, 1), (2, 3)] {
            let (left, right) = (c[pair.0], c[pair.1]);
            assert!((right.0 - left.1 - (2.0 * t - P)).abs() < 1e-9, "the slot");
            assert!((left.1 - left.0 - t).abs() < 1e-9 && (left.2 + t).abs() < 1e-12);
            // The notch keeps q off the cheek's outer face; the lug overlaps the inner by p/2.
            let (outer, inner) = (n[pair.0], n[pair.1]);
            assert!((left.0 - outer.0 - Q).abs() < 1e-9);
            assert!((inner.1 - right.1 - Q).abs() < 1e-9);
            assert!((left.1 - outer.1 - P / 2.0).abs() < 1e-9, "press face");
        }
        assert!((notch_depth(t) - 3.2).abs() < 1e-12);
        assert!((far_end(t, length, inset(t, length, false, None)) - c[3].1).abs() < 1e-12);
    }

    #[test]
    fn the_least_catch_wall_and_the_widest_hollow_follow_amendment_2() {
        for (t, hollow, inner) in [
            (1.5, true, 31.6),
            (1.5, false, 27.6),
            (3.0, true, 54.6),
            (6.0, true, 108.6),
        ] {
            let got = least_wall(t, hollow) - 2.0 * t;
            assert!((got - inner).abs() < 1e-9, "{t} {hollow}: {got}");
        }
        assert!((widest_hollow(3.0, 126.0, inset(3.0, 126.0, true, None)) - 65.7).abs() < 1e-9);
        // At the least wall with the hollow on, the narrowest hollow still fits.
        for t in [1.5, 3.0, 6.0] {
            assert!(
                widest_hollow(
                    t,
                    least_wall(t, true),
                    inset(t, least_wall(t, true), true, None),
                ) >= 5.0 - 1e-9
            );
        }
    }

    fn sizes(hinge: &str, t: f64, depth: f64) -> Sizes {
        sizes_for_tests(&stored(&[
            ("hinge", ParamValue::Choice(hinge.to_owned())),
            ("catch", ParamValue::Switch(true)),
            ("thickness", mm(t)),
            ("inner_depth", mm(depth)),
        ]))
    }

    /// Whether `(y, z)` lies inside a cheek (y from the hinge wall's outer face, z up from the
    /// walls' top; the catch wall's outer face at `outer`).
    fn in_cheek((y, z): (f64, f64), outer: f64, t: f64) -> bool {
        y > outer - t + 1e-9 && y < outer - 1e-9 && z > 1e-9 && z < t - 1e-9
    }

    /// The section of the lid in a notch's columns near the free edge: its front face and a
    /// stretch of its top and bottom faces.
    fn notch_section(outer: f64, t: f64) -> Vec<(f64, f64)> {
        let front = outer - notch_depth(t);
        let mut points = Vec::new();
        for k in 0..=40 {
            let z = t * f64::from(k) / 40.0;
            points.push((front, z));
            let y = front - 4.0 * t * f64::from(k) / 40.0;
            points.push((y, 0.0));
            points.push((y, t));
        }
        points
    }

    fn turned((y, z): (f64, f64), (ay, az): (f64, f64), angle: f64) -> (f64, f64) {
        let (dy, dz) = (y - ay, z - az);
        let (sin, cos) = (libm::sin(angle), libm::cos(angle));
        (ay + dy * cos - dz * sin, az + dy * sin + dz * cos)
    }

    #[test]
    fn lifting_the_lid_never_drives_it_into_a_cheek_but_on_the_press_faces() {
        for hinge in ["pin", "band", "wall"] {
            for t in [1.5, 3.0, 6.0] {
                // The defaults and the least depth the clamps allow.
                for depth in [80.0, 10.0] {
                    let s = sizes(hinge, t, depth);
                    let outer = s.outer_depth();
                    let centre = match s.hinge {
                        Hinge::Pin | Hinge::Wall => (-Pivot::new(t, s.angle).behind, t / 2.0),
                        Hinge::Band => {
                            let l = band::leaves(&s, s.radius.unwrap(), outer);
                            (l.back + l.band / 2.0, t / 2.0)
                        }
                    };
                    for step in 0..=60 {
                        let angle = f64::from(step) * 0.25 * (core::f64::consts::PI / 180.0);
                        for point in notch_section(outer, t) {
                            let at = turned(point, centre, angle);
                            assert!(
                                !in_cheek(at, outer, t),
                                "{hinge} {t} mm depth {depth}: {at:?} at step {step}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn with_the_catch_the_base_and_the_walls_still_mate() {
        for hinge in ["pin", "band"] {
            for t in [1.5, 3.0, 6.0] {
                let s = sizes(hinge, t, 80.0);
                let p = super::super::walls::plates(&s);
                let (bottom, front, left, right) = (&p[0], &p[1], &p[3], &p[4]);
                for (a, b) in [
                    (front.steps(2), bottom.steps(0)),
                    (front.steps(3), left.steps(1)),
                    (front.steps(1), right.steps(3)),
                ] {
                    assert_eq!(a.len(), b.len());
                    for (x, y) in a.iter().zip(&b) {
                        assert!((x - y).abs() < 1e-9, "{hinge} {t}: {x} {y}");
                    }
                }
                // The cheeks are the catch wall's top: four tabs standing t up.
                let tabs: Vec<f64> = front.steps(0);
                assert_eq!(tabs.len(), 8, "{hinge} {t}");
            }
        }
    }

    #[test]
    fn in_plan_the_lid_meets_a_cheek_only_on_its_press_face() {
        for t in [1.5, 3.0, 6.0] {
            let length = least_wall(t, true) + 10.0;
            let notched = notches(t, length, inset(t, length, false, None));
            for cheek in cheeks(t, length, inset(t, length, false, None)) {
                // The lid's material over the cheek's span: the span less the notches.
                let mut covered = cheek.1 - cheek.0;
                for (a, b) in &notched {
                    covered -= (b.min(cheek.1) - a.max(cheek.0)).max(0.0);
                }
                assert!((covered - P / 2.0).abs() < 1e-9, "{t}: {covered}");
            }
        }
    }

    fn generated(entries: &[(&str, ParamValue)]) -> curvyo_extension_core::Generated {
        let params = stored(entries);
        super::super::generate(&GenerateRequest {
            kind: "hinge-box",
            params: &params,
            seed: Seed(1),
            edit: None,
            glyphs: None,
        })
    }

    #[test]
    fn with_the_catch_every_part_is_simple_and_the_plates_still_mate() {
        for hinge in ["pin", "band", "wall"] {
            for (w, d) in [(120.0, 80.0), (200.0, 150.0), (130.0, 60.0)] {
                for t in [1.5, 3.0, 6.0] {
                    for kerf in [0.0, 0.2] {
                        let g = generated(&[
                            ("hinge", ParamValue::Choice(hinge.to_owned())),
                            ("catch", ParamValue::Switch(true)),
                            ("inner_width", mm(w)),
                            ("inner_depth", mm(d)),
                            ("thickness", mm(t)),
                            ("kerf", mm(kerf)),
                        ]);
                        for part in &g.parts {
                            let what = format!("{hinge} {w}x{d} {t} mm kerf {kerf}: {}", part.key);
                            // The outline and the holes of a plate; the Band's slits are
                            // checked by the slice 1 tests.
                            let count = if part.key == "lid" {
                                1
                            } else {
                                part.paths.len()
                            };
                            for path in &part.paths[..count] {
                                assert_simple(path, &what);
                            }
                        }
                    }
                }
            }
        }
    }
}
