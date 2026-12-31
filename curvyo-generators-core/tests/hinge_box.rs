//! The hinge box (`specs/0167-hinge-box` slice 1, ADR 0106): parts per hinge, the Pin's fits,
//! the Band's slits, hidden values, clamps, edits and the golden outlines.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::{
    Bound, ClosedPath, Degrees, Edit, Extension, GenerateRequest, Generated, ParamValue,
    ScaleFactor, Seed, StoredParams,
};
use curvyo_generators_core::{GENERATORS, HINGE_BOX};

fn mm(value: f64) -> ParamValue {
    ParamValue::Length(Length::from_mm(value))
}

fn deg(value: f64) -> ParamValue {
    ParamValue::Angle(Degrees(value))
}

fn choice(id: &str) -> ParamValue {
    ParamValue::Choice(id.to_owned())
}

fn with_pin<'a>(entries: &[(&'a str, ParamValue)]) -> Vec<(&'a str, ParamValue)> {
    let mut all = entries.to_vec();
    if !all.iter().any(|(key, _)| *key == "hinge") {
        all.push(("hinge", ParamValue::Choice("pin".to_owned())));
    }
    all
}

fn params(entries: &[(&str, ParamValue)]) -> StoredParams {
    with_pin(entries)
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.to_stored()))
        .collect()
}

fn generate_edit(stored: &StoredParams, edit: Option<Edit<'_>>) -> Generated {
    GENERATORS
        .generate(&GenerateRequest {
            kind: HINGE_BOX,
            params: stored,
            seed: Seed(1),
            edit,
            glyphs: None,
        })
        .unwrap()
}

fn generate(entries: &[(&str, ParamValue)]) -> Generated {
    generate_edit(&params(entries), None)
}

fn keys(generated: &Generated) -> Vec<String> {
    generated.parts.iter().map(|p| p.key.to_string()).collect()
}

fn part<'a>(generated: &'a Generated, key: &str) -> &'a [ClosedPath] {
    &generated
        .parts
        .iter()
        .find(|p| p.key == key)
        .unwrap_or_else(|| panic!("no part {key}"))
        .paths
}

/// The path's points, every cubic flattened into eight pieces.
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

fn value_mm(generated: &Generated, key: &str) -> f64 {
    ParamValue::from_stored(&generated.params[key])
        .and_then(|v| v.length().map(Length::as_mm))
        .unwrap()
}

// ---------- criteria 1 to 4: kind, defaults, rows per hinge, parts ----------

#[test]
fn the_default_box_is_a_pin_box_with_a_seat_frame_and_eleven_parts() {
    let g = generate(&[]);
    assert_eq!(
        keys(&g),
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
    let stored = |key: &str| ParamValue::from_stored(&g.params[key]).unwrap();
    assert_eq!(stored("hinge"), choice("pin"));
    assert_eq!(stored("hinge_angle"), deg(120.0));
    assert_eq!(stored("lid_seat"), ParamValue::Switch(true));
    assert_eq!(stored("finger_hollow"), ParamValue::Switch(true));
    assert!((value_mm(&g, "inner_width") - 120.0).abs() < 1e-9);
    assert!(g.clamps.is_empty(), "{:?}", g.clamps);
    assert_eq!(g.warnings.len(), 0);
}

#[test]
fn the_band_box_has_seven_plates_and_an_automatic_radius_of_three_thicknesses() {
    let g = generate(&[("hinge", choice("band"))]);
    assert_eq!(
        keys(&g),
        ["lid", "bottom", "front", "back", "left", "right", "ring"]
    );
    let radius = g
        .automatic
        .iter()
        .find(|(key, _)| *key == "hinge_radius")
        .unwrap();
    assert_eq!(radius.1, mm(9.0));
    let stored = ParamValue::from_stored(&g.params["slit_pattern"]).unwrap();
    assert_eq!(stored, choice("offset"), "Offset is the Band's default");
    assert!(g.clamps.is_empty(), "{:?}", g.clamps);
}

#[test]
fn without_the_frame_the_ring_is_absent_and_the_numbers_move_up() {
    let off = ("lid_seat", ParamValue::Switch(false));
    assert_eq!(keys(&generate(std::slice::from_ref(&off))).len(), 10);
    let band = keys(&generate(&[off, ("hinge", choice("band"))]));
    assert_eq!(band, ["lid", "bottom", "front", "back", "left", "right"]);
}

#[test]
fn switching_the_hinge_keeps_the_hidden_band_values() {
    let own = [
        ("hinge", choice("band")),
        ("hinge_radius", mm(12.0)),
        ("slit_pattern", choice("wave")),
        ("slit_width", mm(0.5)),
        ("slit_spacing", mm(3.0)),
    ];
    let band = generate(&own);
    assert!((value_mm(&band, "hinge_radius") - 12.0).abs() < 1e-9);
    let mut stored = band.params.clone();
    stored.insert("hinge".to_owned(), choice("pin").to_stored());
    let pin = generate_edit(&stored, None);
    for key in ["hinge_radius", "slit_pattern", "slit_width", "slit_spacing"] {
        assert_eq!(pin.params[key], band.params[key], "{key} kept under Pin");
    }
    let mut back = pin.params.clone();
    back.insert("hinge".to_owned(), choice("band").to_stored());
    let again = generate_edit(&back, None);
    assert_eq!(keys(&again), keys(&band));
    assert_eq!(again.parts, band.parts, "the Band box is back as it was");
}

#[test]
fn an_unknown_hinge_reads_pin_with_a_notice() {
    let g = generate(&[("hinge", choice("strap"))]);
    assert_eq!(keys(&g).len(), 11);
    assert!(g.warnings.iter().any(|w| w.id == "unknown_hinge"));
}

// ---------- criterion 7: the Pin's parts and fits ----------

#[test]
fn hole_disc_slot_pin_and_lid_have_their_nominal_sizes_after_the_kerf() {
    let q = 0.2;
    for t in [1.5, 3.0, 6.0] {
        for kerf in [0.0, 0.2] {
            let clearance = 0.1;
            let g = generate(&[
                ("thickness", mm(t)),
                ("kerf", mm(kerf)),
                ("clearance", mm(clearance)),
            ]);
            let within = |got: f64, want: f64, what: &str| {
                assert!(
                    (got - want).abs() < 0.05,
                    "{t} mm, kerf {kerf}: {what} {got} not {want}"
                );
            };
            // The cut part is the drawn outline less half the kerf all round (holes: more).
            let disc = part(&g, "disc-left");
            let outer = bounds(&disc[0]);
            // One outline: the circle with a slot open to its rim (the picture of the customer).
            assert_eq!(disc.len(), 1, "{t} mm: the disc is one outline");
            within(outer.3 - outer.1 - kerf, 3.0 * t, "disc diameter");
            // The ring behind the slot keeps a thickness (less the slot's quarter clearance).
            let ring = crossings(disc, f64::midpoint(outer.1, outer.3));
            assert_eq!(ring.len(), 2, "{t} mm: rim and slot end");
            within(
                ring[1] - ring[0] - kerf,
                t - clearance / 4.0,
                "ring behind the slot",
            );
            let bearing = part(&g, "bearing-right");
            let hole = bounds(&bearing[1]);
            within(hole.2 - hole.0 + kerf, 2.0 * (1.5 * t + q), "hole diameter");
            let lid = part(&g, "lid");
            let b = bounds(&lid[0]);
            let outer_width = 120.0 + 2.0 * t;
            within(
                b.3 - b.1 - kerf,
                outer_width - 2.0 * q + 2.0 * (t + q),
                "lid with pins",
            );
            // The lid's front end, clear of the pins: its width.
            let front: Vec<Point> = points(&lid[0])
                .into_iter()
                .filter(|p| p.x < b.0 + 1.0)
                .collect();
            let (lo, hi) = front.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(p.y), hi.max(p.y))
            });
            within(hi - lo - kerf, outer_width - 2.0 * q, "lid width");
            // The pin: the points beyond the lid's edge, along the lid.
            let pin: Vec<Point> = points(&lid[0])
                .into_iter()
                .filter(|p| p.y < lo - 0.5 * t)
                .collect();
            let (pa, pb) = pin.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(p.x), hi.max(p.x))
            });
            within(
                pb - pa - kerf,
                0.5 * t + 2.0_f64.sqrt() * t,
                "pin length: the disc less the ring",
            );
        }
    }
}

// ---------- criteria 5 and 6: the Band's slits ----------

/// The x crossings of the horizontal line at `y` with every path of `paths`.
fn crossings(paths: &[ClosedPath], y: f64) -> Vec<f64> {
    let mut xs = Vec::new();
    for path in paths {
        let pts = points(path);
        for pair in pts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.y > y) != (b.y > y) {
                xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    xs
}

/// Whether a piece of material runs uncut from `from` to `to` along the line at `y`.
fn uncut(paths: &[ClosedPath], y: f64, (from, to): (f64, f64)) -> bool {
    crossings(paths, y)
        .chunks(2)
        .any(|pair| pair.len() == 2 && pair[0] <= from + 1e-6 && pair[1] >= to - 1e-6)
}

fn band_case(entries: &[(&str, ParamValue)]) {
    let mut all = vec![("hinge", choice("band"))];
    all.extend(entries.iter().cloned());
    let g = generate(&all);
    let t = value_mm(&g, "thickness");
    let joint = value_mm(&g, "finger_width");
    let depth = value_mm(&g, "inner_depth") + 2.0 * t;
    let width = value_mm(&g, "inner_width") + 2.0 * t;
    let angle = ParamValue::from_stored(&g.params["hinge_angle"])
        .and_then(|v| v.degrees())
        .unwrap()
        * (core::f64::consts::PI / 180.0);
    let radius = match value_mm(&g, "hinge_radius") {
        0.0 => g
            .automatic
            .iter()
            .find(|(k, _)| *k == "hinge_radius")
            .and_then(|(_, v)| v.length())
            .unwrap()
            .as_mm(),
        own => own,
    };
    let lid = part(&g, "lid");
    let outline = bounds(&lid[0]);
    assert!(
        (outline.2 - outline.0 - depth).abs() < 0.1,
        "lid as deep as the box"
    );
    assert!(
        (outline.3 - outline.1 - width).abs() < 0.1,
        "lid flush with the side walls"
    );
    let (x0, y0) = (outline.0, outline.1);
    let back = 5.0 * t + joint;
    let band = angle * (radius + t / 2.0);
    let free = depth - back - band;
    assert!(free >= 4.0 * t - 0.1, "free leaf {free}");
    // Every point of a slit lies on the band; the side tab notches sit on the back leaf.
    let mut slit_x = (f64::MAX, f64::MIN);
    for path in lid {
        for p in points(path) {
            let (x, y) = (p.x - x0, p.y - y0);
            let inside = y > 1e-3 && y < width - 1e-3 && x > 1e-3 && x < depth - back + 2.0 * t;
            if inside {
                slit_x = (slit_x.0.min(x), slit_x.1.max(x));
            }
        }
    }
    assert!(
        slit_x.0 >= free - 1e-3,
        "a slit before the band at {}",
        slit_x.0
    );
    assert!(
        slit_x.1 <= free + band + 1e-3,
        "a slit after the band at {}",
        slit_x.1
    );
    // No band of material runs uncut across the bend.
    let mut y = 0.05;
    while y < width - 0.05 {
        assert!(
            !uncut(lid, y0 + y, (x0 + free, x0 + free + band)),
            "uncut band at {y} of {entries:?}"
        );
        y += 0.1;
    }
    // Back and free leaf are solid: a line just inside either edge runs through.
    assert!(uncut(lid, y0 + 0.5 * width, (x0 + 0.5, x0 + free - 0.5)));
}

#[test]
fn the_slits_cover_the_whole_band_and_nothing_else_and_leave_no_uncut_band() {
    band_case(&[]);
    band_case(&[("slit_pattern", choice("straight"))]);
    band_case(&[
        ("slit_pattern", choice("wave")),
        ("hinge_radius", mm(6.0)),
        ("hinge_angle", deg(180.0)),
    ]);
    band_case(&[("thickness", mm(1.5)), ("hinge_angle", deg(45.0))]);
    band_case(&[
        ("thickness", mm(6.0)),
        ("inner_depth", mm(150.0)),
        ("inner_width", mm(200.0)),
    ]);
}

// ---------- criteria 8, 10, 11: clamps ----------

fn clamp_of(g: &Generated, key: &str) -> Option<(ParamValue, Bound)> {
    g.clamps
        .iter()
        .find(|c| c.key == key)
        .map(|c| (c.value.clone(), c.bound))
}

#[test]
fn the_pin_angle_is_clamped_to_110_to_150_degrees_and_the_band_runs_45_to_180() {
    let low = generate(&[("hinge_angle", deg(100.0))]);
    assert_eq!(
        clamp_of(&low, "hinge_angle"),
        Some((deg(110.0), Bound::DependentMinimum))
    );
    let high = generate(&[("hinge_angle", deg(170.0))]);
    assert_eq!(
        clamp_of(&high, "hinge_angle"),
        Some((deg(150.0), Bound::Dependent))
    );
    let band = generate(&[("hinge", choice("band")), ("hinge_angle", deg(170.0))]);
    assert_eq!(clamp_of(&band, "hinge_angle"), None);
    let wide = generate(&[("hinge", choice("band")), ("hinge_angle", deg(200.0))]);
    assert_eq!(
        clamp_of(&wide, "hinge_angle"),
        Some((deg(180.0), Bound::Maximum))
    );
}

#[test]
fn the_thickness_runs_1_5_to_6_mm_for_both_hinges() {
    for hinge in ["pin", "band", "wall"] {
        let thin = generate(&[("hinge", choice(hinge)), ("thickness", mm(1.0))]);
        assert_eq!(
            clamp_of(&thin, "thickness"),
            Some((mm(1.5), Bound::DependentMinimum))
        );
        let thick = generate(&[("hinge", choice(hinge)), ("thickness", mm(8.0))]);
        assert_eq!(
            clamp_of(&thick, "thickness"),
            Some((mm(6.0), Bound::Dependent))
        );
    }
}

#[test]
fn a_typed_hinge_radius_keeps_two_thicknesses_and_a_free_leaf_of_four() {
    let small = generate(&[("hinge", choice("band")), ("hinge_radius", mm(2.0))]);
    assert_eq!(
        clamp_of(&small, "hinge_radius"),
        Some((mm(6.0), Bound::DependentMinimum))
    );
    let large = generate(&[("hinge", choice("band")), ("hinge_radius", mm(80.0))]);
    let (value, bound) = clamp_of(&large, "hinge_radius").unwrap();
    assert_eq!(bound, Bound::Dependent);
    // (86 - 21 - 12) / (2 pi / 3) - 1.5
    let most = 53.0 / (2.0 * std::f64::consts::PI / 3.0) - 1.5;
    assert!((value.length().unwrap().as_mm() - most).abs() < 1e-6);
    let limit = large
        .limits
        .iter()
        .find(|(k, _)| *k == "hinge_radius")
        .unwrap();
    assert!((limit.1.length().unwrap().as_mm() - most).abs() < 1e-6);
}

#[test]
fn a_band_box_too_shallow_for_its_hinge_raises_the_inner_depth() {
    let g = generate(&[("hinge", choice("band")), ("inner_depth", mm(20.0))]);
    let (value, bound) = clamp_of(&g, "inner_depth").unwrap();
    assert_eq!(bound, Bound::DependentMinimum);
    // 21 + 12 + (2 pi / 3) (6 + 1.5) - 6
    let need = 27.0 + 2.0 * std::f64::consts::PI / 3.0 * 7.5;
    assert!((value.length().unwrap().as_mm() - need).abs() < 1e-6);
}

#[test]
fn the_hollow_never_cuts_into_a_joint() {
    let g = generate(&[("inner_width", mm(20.0)), ("hollow_width", mm(40.0))]);
    let (value, bound) = clamp_of(&g, "hollow_width").unwrap();
    assert_eq!(bound, Bound::Dependent);
    assert!((value.length().unwrap().as_mm() - 14.0).abs() < 1e-9);
    let off = generate(&[("finger_hollow", ParamValue::Switch(false))]);
    let front = bounds(&part(&off, "front")[0]);
    let on = generate(&[]);
    assert_eq!(
        bounds(&part(&on, "front")[0]),
        front,
        "the hollow cuts inside the edge"
    );
    assert!(part(&on, "front")[0].segments.len() > part(&off, "front")[0].segments.len());
}

// ---------- criterion 15: the frame ----------

#[test]
fn the_frame_opening_is_the_footprint_one_ring_width_in() {
    for kerf in [0.0, 0.2] {
        let g = generate(&[
            ("kerf", mm(kerf)),
            ("ring_width", mm(4.0)),
            ("ring_thickness", mm(2.0)),
        ]);
        let ring = part(&g, "ring");
        assert_eq!(ring.len(), 2);
        let hole = bounds(&ring[1]);
        assert!((hole.2 - hole.0 + kerf - (120.0 - 8.0)).abs() < 1e-6);
        assert!((hole.3 - hole.1 + kerf - (80.0 - 8.0)).abs() < 1e-6);
        let outline = bounds(&ring[0]);
        // Tabs on the side runs only: as wide as the outer width, as deep as the inside.
        assert!((outline.2 - outline.0 - kerf - 126.0).abs() < 1e-6);
        assert!((outline.3 - outline.1 - kerf - 80.0).abs() < 1e-6);
    }
}

#[test]
fn the_frame_width_and_thickness_never_change_the_tabs() {
    let base = generate(&[]);
    // Automatic: the width is two thicknesses, the material one.
    let reported = |g: &Generated, key: &str| {
        g.automatic
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(reported(&base, "ring_width"), Some(mm(6.0)));
    assert_eq!(reported(&base, "ring_thickness"), Some(mm(3.0)));
    // The width moves the opening only: the side walls (their notches) do not change at all.
    for width in [3.0, 12.0] {
        let g = generate(&[("ring_width", mm(width))]);
        assert_eq!(part(&g, "left"), part(&base, "left"), "width {width}");
        assert_eq!(part(&g, "right"), part(&base, "right"), "width {width}");
        let (a, b) = (
            bounds(&part(&g, "ring")[0]),
            bounds(&part(&base, "ring")[0]),
        );
        assert!((a.2 - a.0 - (b.2 - b.0)).abs() < 1e-9, "width {width}");
        let hole = bounds(&part(&g, "ring")[1]);
        assert!(
            (hole.2 - hole.0 - (120.0 - 2.0 * width)).abs() < 1e-6,
            "width {width}"
        );
    }
    // The material thickness changes the notch depth, never the tabs' width or reach.
    let thin = generate(&[("ring_thickness", mm(2.0))]);
    let (a, b) = (
        bounds(&part(&thin, "ring")[0]),
        bounds(&part(&base, "ring")[0]),
    );
    assert!((a.2 - a.0 - (b.2 - b.0)).abs() < 1e-9);
    assert!((a.3 - a.1 - (b.3 - b.1)).abs() < 1e-9);
    let cross = |g: &Generated| crossings(part(g, "left"), bounds(&part(g, "left")[0]).1 + 0.5);
    assert_eq!(cross(&thin).len(), cross(&base).len());
}

// ---------- criterion 13: edits ----------

#[test]
fn draft_draws_every_part_without_slits_and_scale_keeps_the_thickness() {
    let stored = params(&[("hinge", choice("band"))]);
    let draft = generate_edit(&stored, Some(Edit::Draft));
    assert_eq!(part(&draft, "lid").len(), 1);
    let full = generate_edit(&stored, None);
    assert!(part(&full, "lid").len() > 1 || part(&full, "lid")[0].segments.len() > 100);
    let scaled = generate_edit(&stored, Some(Edit::Scale(ScaleFactor(1.5))));
    assert!((value_mm(&scaled, "inner_width") - 180.0).abs() < 1e-9);
    assert!((value_mm(&scaled, "inner_height") - 75.0).abs() < 1e-9);
    assert!((value_mm(&scaled, "thickness") - 3.0).abs() < 1e-9);
    assert_eq!(scaled.params["hinge"], stored["hinge"]);
}

#[test]
fn the_parts_lie_in_rows_without_overlap() {
    for hinge in ["pin", "band", "wall"] {
        let g = generate(&[("hinge", choice(hinge))]);
        let boxes: Vec<(f64, f64, f64, f64)> =
            g.parts.iter().map(|p| bounds(&p.paths[0])).collect();
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let apart = a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1;
                assert!(apart, "{hinge}: {a:?} overlaps {b:?}");
            }
        }
        // The lid alone above the plates.
        assert!(boxes[0].3 < boxes[1..].iter().map(|b| b.1).fold(f64::MAX, f64::min));
    }
}

#[test]
fn generation_is_deterministic_and_every_path_is_closed() {
    for hinge in ["pin", "band", "wall"] {
        let a = generate(&[("hinge", choice(hinge))]);
        let b = generate(&[("hinge", choice(hinge))]);
        assert_eq!(a.parts, b.parts);
        for part in &a.parts {
            for path in &part.paths {
                let end = path.segments.last().unwrap().to;
                assert!((end.x - path.start.x).abs() < 1e-9 && (end.y - path.start.y).abs() < 1e-9);
            }
        }
    }
}

// ---------- criterion 17: goldens ----------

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
fn golden_the_default_pin_box() {
    golden("hinge_box_default.txt", &generate(&[]));
}

#[test]
fn golden_a_pin_box_at_150_degrees_with_kerf() {
    golden(
        "hinge_box_pin_150.txt",
        &generate(&[("hinge_angle", deg(150.0)), ("kerf", mm(0.2))]),
    );
}

#[test]
fn golden_the_default_band_box() {
    golden(
        "hinge_box_band.txt",
        &generate(&[("hinge", choice("band"))]),
    );
}

#[test]
fn golden_a_band_box_with_wave_radius_6_and_180_degrees() {
    golden(
        "hinge_box_band_wave.txt",
        &generate(&[
            ("hinge", choice("band")),
            ("slit_pattern", choice("wave")),
            ("hinge_radius", mm(6.0)),
            ("hinge_angle", deg(180.0)),
        ]),
    );
}
