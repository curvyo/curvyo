//! The hinge box's catch and hinge side (`specs/0167-hinge-box` slices 2 and 3, ADR 0106
//! Amendment 2): the rows, the press on the part edges, the clamps with the keys they name, the
//! side equivalence, the layout and the four goldens.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::{
    Bound, ClosedPath, Contribution, Extension, GenerateRequest, Generated, ParamValue, Seed,
    StoredParams,
};
use curvyo_generators_core::{GENERATORS, HINGE_BOX, manifest};

const P: f64 = 0.1;
const Q: f64 = 0.2;

fn mm(value: f64) -> ParamValue {
    ParamValue::Length(Length::from_mm(value))
}

fn choice(id: &str) -> ParamValue {
    ParamValue::Choice(id.to_owned())
}

fn on() -> ParamValue {
    ParamValue::Switch(true)
}

fn with_pin<'a>(entries: &[(&'a str, ParamValue)]) -> Vec<(&'a str, ParamValue)> {
    let mut all = entries.to_vec();
    if !all.iter().any(|(key, _)| *key == "hinge") {
        all.push(("hinge", ParamValue::Choice("pin".to_owned())));
    }
    all
}

fn stored(entries: &[(&str, ParamValue)]) -> StoredParams {
    with_pin(entries)
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.to_stored()))
        .collect()
}

fn generate(entries: &[(&str, ParamValue)]) -> Generated {
    GENERATORS
        .generate(&GenerateRequest {
            kind: HINGE_BOX,
            params: &stored(entries),
            seed: Seed(1),
            edit: None,
            glyphs: None,
        })
        .unwrap()
}

fn part<'a>(g: &'a Generated, key: &str) -> &'a [ClosedPath] {
    &g.parts.iter().find(|p| p.key == key).unwrap().paths
}

fn points(path: &ClosedPath) -> Vec<Point> {
    let mut out = vec![path.start];
    let mut from = path.start;
    for s in &path.segments {
        for step in 1..=8 {
            let t = f64::from(step) / 8.0;
            let u = 1.0 - t;
            let mix = |a: f64, b: f64, c: f64, d: f64| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            out.push(Point::new(
                mix(from.x, s.c1.x, s.c2.x, s.to.x),
                mix(from.y, s.c1.y, s.c2.y, s.to.y),
            ));
        }
        from = s.to;
    }
    out
}

fn bounds(path: &ClosedPath) -> (f64, f64, f64, f64) {
    points(path)
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
            (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y))
        })
}

/// The material intervals of `path` along the line `x = at` (vertical) or `y = at`.
fn intervals(path: &ClosedPath, at: f64, vertical: bool) -> Vec<(f64, f64)> {
    let pts = points(path);
    let mut cuts = Vec::new();
    for pair in pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (u0, u1, v0, v1) = if vertical {
            (a.x, b.x, a.y, b.y)
        } else {
            (a.y, b.y, a.x, b.x)
        };
        if (u0 > at) != (u1 > at) {
            cuts.push(v0 + (at - u0) / (u1 - u0) * (v1 - v0));
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.chunks(2).map(|c| (c[0], c[1])).collect()
}

fn clamp_of(g: &Generated, key: &str) -> Option<(f64, Bound)> {
    g.clamps
        .iter()
        .find(|c| c.key == key)
        .map(|c| (c.value.length().unwrap().as_mm(), c.bound))
}

/// The rows of the hinge box with their group labels.
fn rows() -> Vec<(&'static str, &'static str)> {
    manifest()
        .contributions
        .into_iter()
        .find_map(|c| match c {
            Contribution::Generator(k) if k.id == "hinge-box" => Some(k),
            _ => None,
        })
        .unwrap()
        .groups
        .into_iter()
        .flat_map(|g| g.params.into_iter().map(move |p| (g.label, p.key)))
        .collect()
}

// ---------- criteria 19 and 25: the rows ----------

#[test]
fn catch_and_its_position_end_the_lid_group_and_hinge_side_the_second_hinge_row() {
    let all = rows();
    let lid: Vec<&str> = all.iter().filter(|r| r.0 == "Lid").map(|r| r.1).collect();
    // Catch, then its position (shown only while Catch is on).
    assert_eq!(lid[lid.len() - 2..], ["catch", "catch_inset"]);
    let hinge: Vec<&str> = all.iter().filter(|r| r.0 == "Hinge").map(|r| r.1).collect();
    assert_eq!(&hinge[..3], ["hinge", "hinge_side", "hinge_angle"]);
    let g = generate(&[]);
    assert_eq!(
        ParamValue::from_stored(&g.params["catch"]),
        Some(ParamValue::Switch(false))
    );
    assert_eq!(
        ParamValue::from_stored(&g.params["hinge_side"]),
        Some(choice("back"))
    );
}

#[test]
fn an_unknown_side_reads_back_with_a_notice() {
    let g = generate(&[("hinge_side", choice("top"))]);
    assert!(g.warnings.iter().any(|w| w.id == "unknown_hinge_side"));
    assert_eq!(g.parts, generate(&[]).parts);
}

#[test]
fn switching_catch_or_side_keeps_every_other_value() {
    let base = [("thickness", mm(3.0)), ("hinge", choice("band"))];
    let mut with = base.to_vec();
    with.push(("catch", on()));
    with.push(("hinge_side", choice("left")));
    let (a, b) = (generate(&base), generate(&with));
    for (key, value) in &a.params {
        if key != "catch" && key != "hinge_side" {
            assert_eq!(value, &b.params[key], "{key}");
        }
    }
}

// ---------- criterion 21: the press on the part edges ----------

#[test]
fn the_lug_is_the_press_wider_than_its_slot_on_the_part_edges() {
    for hinge in ["pin", "band", "wall"] {
        for t in [1.5, 3.0, 6.0] {
            for kerf in [0.0, 0.1, 0.2] {
                let g = generate(&[
                    ("hinge", choice(hinge)),
                    ("catch", on()),
                    ("thickness", mm(t)),
                    ("kerf", mm(kerf)),
                    ("inner_width", mm(140.0)),
                ]);
                let what = format!("{hinge} {t} mm kerf {kerf}");
                // The lid's free edge is its least x; a line through the notches.
                let lid = &part(&g, "lid")[0];
                let b = bounds(lid);
                let lugs = intervals(lid, b.0 + f64::midpoint(t, Q), true);
                assert_eq!(lugs.len(), 5, "{what}: {lugs:?}");
                // The catch wall's cheeks stand t above its top: a line through them.
                let front = &part(&g, "front")[0];
                let f = bounds(front);
                let cheeks = intervals(front, f.1 + t / 2.0, false);
                assert_eq!(cheeks.len(), 4, "{what}: {cheeks:?}");
                for (lug, slot) in [
                    (lugs[1], (cheeks[0].1, cheeks[1].0)),
                    (lugs[3], (cheeks[2].1, cheeks[3].0)),
                ] {
                    // Part edges: the drawn path moved back by half the kerf.
                    let lug = lug.1 - lug.0 - kerf;
                    let slot = slot.1 - slot.0 + kerf;
                    assert!(
                        (lug - slot - P).abs() < 0.03,
                        "{what}: {lug} against {slot}"
                    );
                    assert!((lug - 2.0 * t).abs() < 1e-6, "{what}: lug {lug}");
                }
                if kerf == 0.0 {
                    // The notches: q off the cheek's outer face, t + q deep.
                    let notch = lugs[1].0 - lugs[0].1;
                    assert!((notch - (t + Q - P / 2.0)).abs() < 1e-6, "{what}: {notch}");
                    let deep = intervals(lid, b.0 + t + Q + 1e-3, true);
                    assert_eq!(deep.len(), 1, "{what}: notches end t + q in");
                    let shallow = intervals(lid, b.0 + t + Q - 1e-3, true);
                    assert_eq!(shallow.len(), 5, "{what}");
                }
            }
        }
    }
}

#[test]
fn the_default_lugs_sit_six_thicknesses_from_the_ends_of_the_catch_wall() {
    for hinge in ["pin", "band", "wall"] {
        let g = generate(&[("hinge", choice(hinge)), ("catch", on())]);
        let lid = &part(&g, "lid")[0];
        let b = bounds(lid);
        let lugs = intervals(lid, b.0 + 1.0, true);
        // The Pin lid is q in from the cheek wall's outer face.
        let shift = if hinge == "band" { 0.0 } else { Q };
        for (lug, centre) in [(lugs[1], 18.0), (lugs[3], 108.0)] {
            let at = f64::midpoint(lug.0, lug.1) - lugs[0].0 + shift;
            assert!((at - centre).abs() < 1e-6, "{hinge}: {at}");
        }
        let front = &part(&g, "front")[0];
        let f = bounds(front);
        let cheeks = intervals(front, f.1 + 1.5, false);
        let slot = f64::midpoint(cheeks[0].1, cheeks[1].0) - f.0;
        assert!((slot - 18.0).abs() < 1e-6, "{hinge}: slot at {slot}");
    }
}

// ---------- criterion 22: hollow and catch-wall limits ----------

#[test]
fn the_hollow_keeps_two_thicknesses_from_both_catches() {
    let g = generate(&[("catch", on()), ("hollow_width", mm(80.0))]);
    let (value, bound) = clamp_of(&g, "hollow_width").unwrap();
    assert_eq!(bound, Bound::Dependent);
    assert!((value - 65.7).abs() < 1e-9, "{value}");
    let limit = g.limits.iter().find(|(k, _)| *k == "hollow_width").unwrap();
    assert!((limit.1.length().unwrap().as_mm() - 65.7).abs() < 1e-9);
    // The hollow's depth keeps its meaning: the catch wall is as tall as without the catch.
    let off = generate(&[]);
    let h = |g: &Generated| {
        let b = bounds(&part(g, "front")[0]);
        b.3 - b.1
    };
    assert!(
        (h(&g) - h(&off) - 3.0).abs() < 1e-9,
        "only the cheeks stand up"
    );
}

#[test]
fn a_catch_wall_too_short_for_two_catches_raises_its_size_and_keeps_the_catch() {
    for (t, hollow, least) in [
        (1.5, true, 31.6),
        (1.5, false, 27.6),
        (3.0, true, 54.6),
        (6.0, true, 108.6),
    ] {
        for (side, key) in [
            ("back", "inner_width"),
            ("front", "inner_width"),
            ("left", "inner_depth"),
            ("right", "inner_depth"),
        ] {
            let g = generate(&[
                ("catch", on()),
                ("hinge_side", choice(side)),
                ("thickness", mm(t)),
                ("finger_hollow", ParamValue::Switch(hollow)),
                ("inner_width", mm(20.0)),
                ("inner_depth", mm(20.0)),
            ]);
            let (value, bound) = clamp_of(&g, key).unwrap_or_else(|| panic!("{side} {t}"));
            assert_eq!(bound, Bound::DependentMinimum);
            assert!((value - least).abs() < 1e-9, "{side} {t} {hollow}: {value}");
            assert_eq!(g.params["catch"], on().to_stored(), "never switched off");
        }
    }
}

// ---------- criterion 23: tail and band unchanged ----------

#[test]
#[allow(clippy::cast_possible_truncation)]
fn the_catch_leaves_the_pin_tail_and_the_band_slits_as_they_were() {
    for hinge in ["pin", "band", "wall"] {
        for t in [1.5, 3.0, 6.0] {
            let base = [
                ("hinge", choice(hinge)),
                ("thickness", mm(t)),
                ("inner_width", mm(150.0)),
            ];
            let mut with = base.to_vec();
            with.push(("catch", on()));
            let (off, on) = (generate(&base), generate(&with));
            let (a, b) = (part(&off, "lid"), part(&on, "lid"));
            assert_eq!(a.len(), b.len());
            assert_eq!(a[1..], b[1..], "{hinge} {t}: the slits stay");
            let (ba, bb) = (bounds(&a[0]), bounds(&b[0]));
            assert!((ba.2 - bb.2).abs() < 1e-9 && (ba.0 - bb.0).abs() < 1e-9);
            // Away from the free edge the outline is the same.
            let far = |path: &ClosedPath, b: (f64, f64, f64, f64)| -> Vec<(i64, i64)> {
                let mut v: Vec<(i64, i64)> = points(path)
                    .into_iter()
                    .filter(|p| p.x > b.0 + 2.0 * (t + Q))
                    .map(|p| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            };
            assert_eq!(far(&a[0], ba), far(&b[0], bb), "{hinge} {t}");
        }
    }
}

// ---------- criteria 26 to 28: the hinge side ----------

/// The points of `path` taken `quarters` quarter turns (`(x, y)` to `(-y, x)`), moved so its
/// least corner is the origin.
fn normal(path: &ClosedPath, quarters: u8) -> Vec<Point> {
    let turn = |p: Point| (0..quarters).fold(p, |p, _| Point::new(-p.y, p.x));
    let pts: Vec<Point> = points(path).into_iter().map(turn).collect();
    let (x0, y0) = pts
        .iter()
        .fold((f64::MAX, f64::MAX), |b, p| (b.0.min(p.x), b.1.min(p.y)));
    pts.iter().map(|p| Point::new(p.x - x0, p.y - y0)).collect()
}

fn same(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| (p.x - q.x).abs() < 1e-6 && (p.y - q.y).abs() < 1e-6)
}

#[test]
fn every_side_is_the_back_box_turned_with_its_sizes_swapped() {
    for (side, swap, quarters) in [("left", true, 1), ("right", true, 3), ("front", false, 2)] {
        for hinge in ["pin", "band", "wall"] {
            for catch in [false, true] {
                for (w, d, h) in [
                    (120.0, 80.0, 50.0),
                    (200.0, 150.0, 60.0),
                    (90.0, 130.0, 40.0),
                ] {
                    for t in [1.5, 3.0, 6.0] {
                        let common = [
                            ("hinge", choice(hinge)),
                            ("catch", ParamValue::Switch(catch)),
                            ("thickness", mm(t)),
                            ("inner_height", mm(h)),
                        ];
                        let (bw, bd) = if swap { (d, w) } else { (w, d) };
                        let mut turned = common.to_vec();
                        turned.extend([
                            ("hinge_side", choice(side)),
                            ("inner_width", mm(w)),
                            ("inner_depth", mm(d)),
                        ]);
                        let mut back = common.to_vec();
                        back.extend([("inner_width", mm(bw)), ("inner_depth", mm(bd))]);
                        let (g, b) = (generate(&turned), generate(&back));
                        let what = format!("{side} {hinge} catch {catch} {w}x{d} {t}");
                        assert_eq!(
                            g.parts.iter().map(|p| &p.key).collect::<Vec<_>>(),
                            b.parts.iter().map(|p| &p.key).collect::<Vec<_>>(),
                            "{what}"
                        );
                        for (mine, theirs) in g.parts.iter().zip(&b.parts) {
                            // The plan parts lie in the page axes; every other part as built.
                            let turn = if matches!(mine.key.as_ref(), "bottom" | "ring") {
                                quarters
                            } else {
                                0
                            };
                            for (a, c) in mine.paths.iter().zip(&theirs.paths) {
                                assert!(
                                    same(&normal(a, 0), &normal(c, turn)),
                                    "{what}: {}",
                                    mine.key
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn on_the_left_or_right_the_band_raises_the_inner_width() {
    for side in ["left", "right"] {
        let g = generate(&[
            ("hinge", choice("band")),
            ("hinge_side", choice(side)),
            ("inner_width", mm(20.0)),
        ]);
        let (value, bound) = clamp_of(&g, "inner_width").unwrap();
        assert_eq!(bound, Bound::DependentMinimum);
        let need = 27.0 + 2.0 * std::f64::consts::PI / 3.0 * 7.5;
        assert!((value - need).abs() < 1e-6, "{side}: {value}");
        assert!(clamp_of(&g, "inner_depth").is_none());
    }
}

#[test]
fn every_side_lays_its_parts_out_without_overlap_with_the_bottom_in_page_axes() {
    for side in ["back", "left", "right", "front"] {
        for hinge in ["pin", "band", "wall"] {
            let g = generate(&[
                ("hinge_side", choice(side)),
                ("hinge", choice(hinge)),
                ("catch", on()),
            ]);
            let boxes: Vec<_> = g.parts.iter().map(|p| bounds(&p.paths[0])).collect();
            for (i, a) in boxes.iter().enumerate() {
                for c in &boxes[i + 1..] {
                    let apart = a.2 <= c.0 || c.2 <= a.0 || a.3 <= c.1 || c.3 <= a.1;
                    assert!(apart, "{side} {hinge}: {a:?} overlaps {c:?}");
                }
            }
            let bottom = bounds(&part(&g, "bottom")[0]);
            assert!(
                (bottom.2 - bottom.0 - 126.0).abs() < 1e-6,
                "{side}: width along x"
            );
            assert!(
                (bottom.3 - bottom.1 - 86.0).abs() < 1e-6,
                "{side}: depth along y"
            );
            let width = g.handles.iter().find(|h| h.key == "inner_width").unwrap();
            assert!(
                (width.anchor.x - bottom.2).abs() < 1e-6,
                "{side}: on its right edge"
            );
            let depth = g.handles.iter().find(|h| h.key == "inner_depth").unwrap();
            assert!(
                (depth.anchor.y - bottom.1).abs() < 1e-6,
                "{side}: on its top edge"
            );
        }
    }
}

#[test]
fn the_height_knob_keeps_off_the_far_cheek() {
    let g = generate(&[("catch", on())]);
    let front = bounds(&part(&g, "front")[0]);
    let knob = g.handles.iter().find(|h| h.key == "inner_height").unwrap();
    // Midway between the far cheek's outer face (108 + 6 - 0.05) and the edge's right end.
    let want = front.0 + f64::midpoint(113.95, 126.0);
    assert!((knob.anchor.x - want).abs() < 1e-6, "{}", knob.anchor.x);
}

// ---------- criteria 24 and 29: goldens ----------

fn dump(generated: &Generated) -> String {
    let mut text = String::new();
    for part in &generated.parts {
        for path in &part.paths {
            writeln!(
                text,
                "part {} start {:.6} {:.6}",
                part.key, path.start.x, path.start.y
            )
            .unwrap();
            for s in &path.segments {
                writeln!(
                    text,
                    "{:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                    s.c1.x, s.c1.y, s.c2.x, s.c2.y, s.to.x, s.to.y
                )
                .unwrap();
            }
        }
    }
    text
}

fn golden(name: &str, generated: &Generated) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let actual = dump(generated);
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    assert!(
        expected == actual,
        "{name} differs; rerun with UPDATE_GOLDENS=1 after review"
    );
}

#[test]
fn golden_the_default_pin_box_with_the_catch() {
    golden("hinge_box_pin_catch.txt", &generate(&[("catch", on())]));
}

#[test]
fn golden_the_default_band_box_with_the_catch() {
    golden(
        "hinge_box_band_catch.txt",
        &generate(&[("hinge", choice("band")), ("catch", on())]),
    );
}

#[test]
fn golden_a_pin_box_hinged_on_the_left_with_the_catch() {
    golden(
        "hinge_box_pin_left.txt",
        &generate(&[("hinge_side", choice("left")), ("catch", on())]),
    );
}

#[test]
fn golden_a_band_box_hinged_on_the_front() {
    golden(
        "hinge_box_band_front.txt",
        &generate(&[("hinge", choice("band")), ("hinge_side", choice("front"))]),
    );
}

// ---------- the catch position row ----------

fn lug_centres(g: &Generated) -> Vec<f64> {
    let lid = &part(g, "lid")[0];
    let b = bounds(lid);
    let lugs = intervals(lid, b.0 + 1.0, true);
    lugs.iter()
        .map(|l| f64::midpoint(l.0, l.1) - lugs[0].0)
        .collect()
}

#[test]
fn the_catch_position_is_automatic_six_thicknesses_and_typed_values_move_the_lugs() {
    let auto = generate(&[("hinge", choice("band")), ("catch", on())]);
    let reported = auto
        .automatic
        .iter()
        .find(|(k, _)| *k == "catch_inset")
        .unwrap();
    assert_eq!(reported.1, mm(18.0));
    let typed = generate(&[
        ("hinge", choice("band")),
        ("catch", on()),
        ("catch_inset", mm(30.0)),
    ]);
    assert!(typed.clamps.is_empty(), "{:?}", typed.clamps);
    let (a, b) = (lug_centres(&auto), lug_centres(&typed));
    assert!((b[1] - a[1] - 12.0).abs() < 1e-6, "{a:?} {b:?}");
    // Past the most the wall allows: clamped with a notice; below the least: raised.
    let far = generate(&[("catch", on()), ("catch_inset", mm(80.0))]);
    assert!(far.clamps.iter().any(|c| c.key == "catch_inset"));
    let near = generate(&[("catch", on()), ("catch_inset", mm(2.0))]);
    assert!(near.clamps.iter().any(|c| c.key == "catch_inset"));
}
