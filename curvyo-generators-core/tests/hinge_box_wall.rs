//! The hinge box's In wall hinge (`specs/0167-hinge-box` slice 4, ADR 0106 Amendment 3): the
//! row, the parts, the fits after the kerf, the clamps it shares with the Pin and the two goldens.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::{
    Bound, ClosedPath, Contribution, Degrees, Extension, GenerateRequest, Generated, ParamKind,
    ParamValue, Seed, StoredParams,
};
use curvyo_generators_core::{GENERATORS, HINGE_BOX, manifest};

const Q: f64 = 0.2;

fn mm(value: f64) -> ParamValue {
    ParamValue::Length(Length::from_mm(value))
}

fn deg(value: f64) -> ParamValue {
    ParamValue::Angle(Degrees(value))
}

fn choice(id: &str) -> ParamValue {
    ParamValue::Choice(id.to_owned())
}

fn stored(entries: &[(&str, ParamValue)]) -> StoredParams {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.to_stored()))
        .collect()
}

fn generate_stored(params: &StoredParams) -> Generated {
    GENERATORS
        .generate(&GenerateRequest {
            kind: HINGE_BOX,
            params,
            seed: Seed(1),
            edit: None,
            glyphs: None,
        })
        .unwrap()
}

fn generate(entries: &[(&str, ParamValue)]) -> Generated {
    generate_stored(&stored(entries))
}

fn wall(entries: &[(&str, ParamValue)]) -> Generated {
    let mut all = vec![("hinge", choice("wall"))];
    all.extend_from_slice(entries);
    generate(&all)
}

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

fn keys(g: &Generated) -> Vec<String> {
    g.parts.iter().map(|p| p.key.to_string()).collect()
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

/// The material intervals of `path` along the vertical line `x = at`.
fn across(path: &ClosedPath, at: f64) -> Vec<(f64, f64)> {
    let pts = points(path);
    let mut cuts = Vec::new();
    for pair in pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if (a.x > at) != (b.x > at) {
            cuts.push(a.y + (at - a.x) / (b.x - a.x) * (b.y - a.y));
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.chunks(2).map(|c| (c[0], c[1])).collect()
}

fn clamp_of(g: &Generated, key: &str) -> Option<(ParamValue, Bound)> {
    g.clamps
        .iter()
        .find(|c| c.key == key)
        .map(|c| (c.value.clone(), c.bound))
}

// ---------- criterion 34: the row ----------

#[test]
fn the_hinge_row_has_in_wall_as_its_third_cell_and_in_wall_is_the_default() {
    let kind = manifest()
        .contributions
        .into_iter()
        .find_map(|c| match c {
            Contribution::Generator(k) if k.id == "hinge-box" => Some(k),
            _ => None,
        })
        .unwrap();
    let row = kind
        .groups
        .iter()
        .flat_map(|g| g.params.iter())
        .find(|p| p.key == "hinge")
        .unwrap();
    let ParamKind::Choice { options } = &row.kind else {
        panic!("Hinge is a choice");
    };
    let cells: Vec<(&str, &str)> = options.iter().map(|o| (o.id, o.label)).collect();
    assert_eq!(
        cells,
        [("pin", "Pin"), ("band", "Band"), ("wall", "In wall")]
    );
    assert_eq!(row.default, choice("wall"));
    // In wall shows the Pin's rows: every hidden row names the Band only (the axle hole names
    // both, and shows for In wall).
    for param in kind.groups.iter().flat_map(|g| g.params.iter()) {
        if param.key == "hinge_hole" || param.key == "hinge_angle" {
            continue;
        }
        let text = format!("{:?}", param.shown_when);
        assert!(!text.contains("\"wall\""), "{}: {text}", param.key);
    }
}

#[test]
fn switching_to_in_wall_and_back_keeps_every_hidden_value() {
    let band = generate(&[
        ("hinge", choice("band")),
        ("hinge_radius", mm(12.0)),
        ("slit_pattern", choice("wave")),
        ("hinge_angle", deg(130.0)),
    ]);
    let mut params = band.params.clone();
    params.insert("hinge".to_owned(), choice("wall").to_stored());
    let in_wall = generate_stored(&params);
    for (key, value) in &band.params {
        if key != "hinge" {
            assert_eq!(value, &in_wall.params[key], "{key} kept under In wall");
        }
    }
    let mut back = in_wall.params.clone();
    back.insert("hinge".to_owned(), choice("band").to_stored());
    assert_eq!(generate_stored(&back).parts, band.parts);
}

// ---------- criterion 35: the parts ----------

#[test]
fn the_default_in_wall_box_has_nine_parts_and_no_bearing() {
    let g = wall(&[]);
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
            "disc-left",
            "disc-right"
        ]
    );
    assert!(g.clamps.is_empty(), "{:?}", g.clamps);
    assert!(g.warnings.is_empty(), "{:?}", g.warnings);
    // Each cheek wall is its outline and the axle hole.
    assert_eq!(part(&g, "left").len(), 2);
    assert_eq!(part(&g, "right").len(), 2);
    let open = wall(&[("lid_seat", ParamValue::Switch(false))]);
    assert_eq!(keys(&open).len(), 8);
}

// ---------- criteria 36 and 37: fits after the kerf ----------

#[test]
fn hole_disc_slot_pin_and_the_lid_gaps_have_their_nominal_sizes_after_the_kerf() {
    for t in [1.5, 3.0, 6.0] {
        for kerf in [0.0, 0.2] {
            let clearance = 0.1;
            let g = wall(&[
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
            let outer_width = 120.0 + 2.0 * t;
            for cheek in ["left", "right"] {
                let hole = bounds(&part(&g, cheek)[1]);
                within(hole.2 - hole.0 + kerf, 2.0 * (1.5 * t + Q), "hole diameter");
            }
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
            let lid = &part(&g, "lid")[0];
            let b = bounds(lid);
            // The pins' ends are flush with the cheek walls' outer faces.
            within(b.3 - b.1 - kerf, outer_width, "lid with pins");
            let front = across(lid, b.0 + 1.0);
            assert_eq!(front.len(), 1);
            within(
                front[0].1 - front[0].0 - kerf,
                outer_width - 2.0 * Q,
                "lid width",
            );
            // The back part between the ears: a running gap from each ear's inner face.
            let tail = across(lid, b.2 - 3.0 * t);
            assert_eq!(tail.len(), 1);
            within(
                tail[0].1 - tail[0].0 - kerf,
                outer_width - 2.0 * t - 2.0 * Q,
                "lid between the ears",
            );
            // A pin: the lid's points beyond its long edge (the pins stand q past it).
            let pin: Vec<Point> = points(lid)
                .into_iter()
                .filter(|p| p.y < front[0].0 - Q / 2.0)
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

// ---------- criteria 34, 37, 38: the Pin's clamps ----------

#[test]
fn in_wall_has_no_stop_so_any_angle_stays_and_keeps_the_least_height() {
    for angle in [100.0, 170.0] {
        let g = wall(&[("hinge_angle", deg(angle))]);
        assert_eq!(clamp_of(&g, "hinge_angle"), None, "{angle}");
    }
    let flat = wall(&[("inner_height", mm(12.0))]);
    let (value, bound) = clamp_of(&flat, "inner_height").unwrap();
    assert_eq!(bound, Bound::DependentMinimum);
    assert!((value.length().unwrap().as_mm() - 16.0).abs() < 1e-9);
}

#[test]
fn an_unknown_hinge_still_reads_pin_with_a_notice() {
    let g = generate(&[("hinge", choice("strap"))]);
    assert!(g.warnings.iter().any(|w| w.id == "unknown_hinge"));
    assert_eq!(g.parts, generate(&[("hinge", choice("pin"))]).parts);
}

// ---------- criterion 40: goldens ----------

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
fn golden_the_default_in_wall_box() {
    golden("hinge_box_wall.txt", &wall(&[]));
}

#[test]
fn golden_an_in_wall_box_at_150_degrees_with_kerf_hinged_on_the_left_with_the_catch() {
    golden(
        "hinge_box_wall_150_left.txt",
        &wall(&[
            ("hinge_angle", deg(150.0)),
            ("kerf", mm(0.2)),
            ("hinge_side", choice("left")),
            ("catch", ParamValue::Switch(true)),
        ]),
    );
}

// ---------- the axle hole row ----------

fn width_of(g: &Generated, key: &str) -> f64 {
    let paths = &g.parts.iter().find(|p| p.key == key).unwrap().paths;
    let xs = paths.iter().flat_map(|p| p.segments.iter().map(|s| s.to.x));
    xs.fold(f64::MIN, f64::max) - paths[0].start.x
}

#[test]
fn the_axle_hole_is_automatic_clamped_at_its_least_and_widens_the_ear() {
    let auto = wall(&[]);
    assert_eq!(
        auto.params["hinge_hole"],
        mm(0.0).to_stored(),
        "automatic stays 0"
    );
    let reported = auto
        .automatic
        .iter()
        .find(|(k, _)| *k == "hinge_hole")
        .unwrap();
    assert_eq!(reported.1, mm(3.0 * 3.0 + 0.4));
    let small = wall(&[("hinge_hole", mm(2.0))]);
    assert!(small.clamps.iter().any(|c| c.key == "hinge_hole"));
    let big = wall(&[("hinge_hole", mm(16.0))]);
    assert!(big.clamps.is_empty(), "{:?}", big.clamps);
    assert!(width_of(&big, "left") > width_of(&auto, "left") + 2.0);
}
