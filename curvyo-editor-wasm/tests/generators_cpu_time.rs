//! The cost of a parameter edit of a generated object (`specs/0141-parametric-generators`
//! criterion 4, ADR 0080 §8): the session's edit (the generator, the one commit and the frame's
//! canvas view) of a gear of 200 teeth with spokes, windows, bore and keyway, and of a box with
//! about 100 fingers per edge and a finger lid, at most 100 ms of thread CPU time. Asserted in
//! release builds, printed in debug builds, as the other budget tests do:
//! `cargo test --release -p curvyo-editor-wasm --test budget generators_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{Document, pack};
use curvyo_editor_wasm::{Session, Tool};

const BUDGET: Duration = Duration::from_millis(100);

fn session() -> Session {
    let mut session = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    session.resize_viewport(1600.0, 900.0);
    session
}

fn set(session: &mut Session, key: &str, value: &str) {
    let answer = session.set_generated_value(key, value);
    assert!(!answer.contains("error"), "{key}: {answer}");
}

fn check(label: &str, took: Duration) {
    check_against(label, took, BUDGET);
}

fn check_against(label: &str, took: Duration, budget: Duration) {
    println!("{label}: {took:?} (budget {budget:?})");
    if !cfg!(debug_assertions) {
        assert!(took <= budget, "{label}: {took:?} is over {budget:?}");
    }
}

#[test]
fn a_gear_of_200_teeth_with_spokes_bore_and_keyway_edits_within_the_budget() {
    let mut s = session();
    s.set_generator_kind("curvyo.generators/gear");
    assert!(s.place_generated(200.0, 200.0));
    for (key, value) in [
        ("teeth", "200"),
        ("module", "1"),
        ("web", "\"spokes\""),
        ("bore", "10"),
        ("keyway", "true"),
        ("spokes", "6"),
    ] {
        set(&mut s, key, value);
    }
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module", "1.5");
        s.draw_list()
    });
    check("gear, 200 teeth, spokes, bore and keyway", took);
    let panel = s.generated_panel_json();
    assert!(panel.contains("\"known\":true"), "{panel}");
}

#[test]
fn a_box_with_a_hundred_fingers_per_edge_and_a_finger_lid_edits_within_the_budget() {
    let mut s = session();
    s.set_generator_kind("curvyo.generators/box");
    assert!(s.place_generated(500.0, 300.0));
    for (key, value) in [
        ("inner_width", "400"),
        ("inner_depth", "400"),
        ("inner_height", "400"),
        ("finger_width", "2"),
        ("lid", "\"fingers\""),
    ] {
        set(&mut s, key, value);
    }
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "thickness", "3.2");
        s.draw_list()
    });
    check("box, 100 fingers per edge, finger lid", took);
}

#[test]
fn a_rounded_box_of_400_slots_edits_within_the_budget() {
    let mut s = session();
    s.set_generator_kind("curvyo.generators/rounded-box");
    assert!(s.place_generated(500.0, 300.0));
    for (key, value) in [
        ("inner_width", "400"),
        ("inner_depth", "300"),
        ("inner_height", "100"),
        ("wall_slits", "\"all\""),
        ("slit_spacing", "4"),
    ] {
        set(&mut s, key, value);
    }
    // 1,400 mm of wall at 4 mm columns: about 350 slots; the corner arcs add more.
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "corner_radius", "30");
        // The panel read generates again for the values the generator used (`instance::view`).
        let panel = s.generated_panel_json();
        assert!(panel.contains("slit_width"));
        s.draw_list()
    });
    check("rounded box, about 400 slots, edit and panel read", took);
    let panel = s.generated_panel_json();
    assert!(panel.contains("\"known\":true"), "{panel}");
}

/// `0149` criterion 11 (ADR 0083 §10): a path box of the default coffin edits within 100 ms.
#[test]
fn a_path_box_of_the_coffin_edits_within_the_budget() {
    use curvyo_document_core::{NewAnchor, Point};
    use curvyo_ui_core::AnchorIdMinter;
    let document = Document::new(1);
    let mut minter = AnchorIdMinter::new(9);
    let anchors: Vec<NewAnchor> = [
        (-50.0, -10.0),
        (-25.0, -30.0),
        (50.0, -20.0),
        (50.0, 20.0),
        (-25.0, 30.0),
        (-50.0, 10.0),
    ]
    .iter()
    .map(|&(x, y)| NewAnchor::corner(minter.mint(), Point::new(x, y)))
    .collect();
    let _source = document.create_path(&anchors, true);
    let mut s = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s.set_generator_kind("curvyo.generators/path-box");
    assert!(s.place_generated(50.0, 0.0), "pick the outline");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "inner_height", "60");
        s.draw_list()
    });
    check("path box, coffin", took);
}

/// A heart of four cubics at `scale`: the tip and the notch are corners, the lobes bend (the
/// fixture of `0149` slice 2, criterion 11).
fn heart_anchors(
    scale: f64,
    minter: &mut curvyo_ui_core::AnchorIdMinter,
) -> Vec<curvyo_document_core::NewAnchor> {
    use curvyo_document_core::{NewAnchor, Point, Vec2};
    // (point, handle in, handle out) of the cubics (0,40) > (-40,-10) > (0,-22) > (40,-10) > (0,40).
    let nodes = [
        ((0.0, 40.0), (10.0, -15.0), (-10.0, -15.0)),
        ((-40.0, -10.0), (0.0, 20.0), (0.0, -25.0)),
        ((0.0, -22.0), (-12.0, -10.0), (12.0, -10.0)),
        ((40.0, -10.0), (0.0, -25.0), (0.0, 20.0)),
    ];
    nodes
        .iter()
        .map(|&((x, y), hin, hout)| {
            let mut a = NewAnchor::corner(minter.mint(), Point::new(x * scale, y * scale));
            a.handle_in = Vec2::new(hin.0 * scale, hin.1 * scale);
            a.handle_out = Vec2::new(hout.0 * scale, hout.1 * scale);
            a
        })
        .collect()
}

/// The slots of the wall pieces: a rectangular slot has two long vertical edges.
fn slots_of(generated: &curvyo_extension_core::Generated) -> usize {
    let mut edges = 0;
    for part in &generated.parts {
        let height = part.paths[0]
            .segments
            .iter()
            .map(|c| c.to.y)
            .fold(f64::MIN, f64::max)
            - part.paths[0]
                .segments
                .iter()
                .map(|c| c.to.y)
                .fold(f64::MAX, f64::min);
        if (height - 56.0).abs() > 1e-6 {
            continue;
        }
        for path in &part.paths {
            let mut from = path.start;
            for c in &path.segments {
                if (c.to.x - from.x).abs() < 1e-9 && (c.to.y - from.y).abs() > 20.0 {
                    edges += 1;
                }
                from = c.to;
            }
        }
    }
    edges / 2
}

/// `0149` criterion 11 (ADR 0083 §13.13), slice 2: a heart box with at least 400 slots edits within
/// 300 ms, edit and commit included, and the pick hover (a draft) takes at most 100 ms.
#[test]
fn a_path_box_of_the_heart_with_400_slots_edits_within_300_ms_and_its_hover_within_100_ms() {
    use curvyo_extension_core::{GenerateRequest, ParamValue, Seed, StoredParams};
    use curvyo_ui_core::{ExtensionSettings, instance_source};
    let document = Document::new(1);
    let mut minter = curvyo_ui_core::AnchorIdMinter::new(9);
    let source = document.create_path(&heart_anchors(6.0, &mut minter), true);
    let mut s = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s.set_generator_kind("curvyo.generators/path-box");
    assert!(s.place_generated(240.0, -60.0), "pick the outline");
    set(&mut s, "slit_spacing", "1.4");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "inner_height", "60");
        s.draw_list()
    });
    check_against("path box, heart, edit", took, Duration::from_millis(300));

    // The slot count of the same box through the generator: at least 400.
    let mut anchors = Vec::new();
    let mut ids = curvyo_ui_core::AnchorIdMinter::new(11);
    anchors.extend(heart_anchors(6.0, &mut ids));
    let scratch = Document::new(1);
    let outline = scratch.create_path(&anchors, true);
    let path = instance_source::outline_of(&scratch.object(outline).expect("the object"))
        .expect("a closed outline");
    let mut params = StoredParams::new();
    params.insert("outline".to_owned(), ParamValue::Path(path).to_stored());
    params.insert(
        "slit_spacing".to_owned(),
        ParamValue::Length(curvyo_document_core::Length::from_mm(1.4)).to_stored(),
    );
    let generated = curvyo_ui_core::generate_object(
        "curvyo.generators",
        &GenerateRequest {
            kind: "path-box",
            params: &params,
            seed: Seed(1),
            edit: None,
            glyphs: None,
        },
    )
    .expect("the generators extension");
    let slots = slots_of(&generated);
    assert!(slots >= 400, "at least 400 slots: {slots}");

    let settings = ExtensionSettings::default();
    let (marks, hover) = cpu_time_of(|| {
        instance_source::hover_marks(&document, &settings, "curvyo.generators/path-box", source)
    });
    assert!(marks.is_ok(), "the heart hovers");
    check_against(
        "path box, heart, pick hover",
        hover,
        Duration::from_millis(100),
    );
}

/// The slits of a hinge box's Band lid: a slot has two long edges across the lid, between the
/// front edge and the back leaf (`back` from the back edge).
fn band_slots_of(generated: &curvyo_extension_core::Generated, back: f64) -> usize {
    let lid = &generated.parts[0];
    let xs = lid.paths[0].segments.iter().map(|c| c.to.x);
    let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let mut edges = 0;
    for path in &lid.paths {
        let mut from = path.start;
        for c in &path.segments {
            let across = (c.to.x - from.x).abs() < 1e-9 && (c.to.y - from.y).abs() > 2.0;
            if across && c.to.x > lo + 1.0 && c.to.x < hi - back {
                edges += 1;
            }
            from = c.to;
        }
    }
    edges / 2
}

/// `0167` criterion 12 (ADR 0106 decision 12): a Band hinge box of at least 400 slits, pinned so
/// it cannot get lighter, and the default Pin box each edit within 100 ms of thread CPU time,
/// the commit and the panel read included.
#[test]
fn a_band_hinge_box_of_400_slits_and_the_default_pin_box_edit_within_the_budget() {
    use curvyo_extension_core::{GenerateRequest, ParamValue, Seed, StoredParams};
    let heavy = [
        ("hinge", "\"band\""),
        ("inner_width", "500"),
        ("inner_depth", "300"),
        ("hinge_angle", "180"),
        ("hinge_radius", "1000"),
        ("slit_pattern", "\"offset\""),
        ("slit_rows", "20"),
        ("slit_spacing", "0.5"),
    ];
    let mut s = session();
    s.set_generator_kind("curvyo.generators/hinge-box");
    assert!(s.place_generated(500.0, 300.0));
    for (key, value) in heavy {
        set(&mut s, key, value);
    }
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "thickness", "3.2");
        let panel = s.generated_panel_json();
        assert!(panel.contains("hinge_radius"));
        s.draw_list()
    });
    check("hinge box, Band, 400 slits, edit and panel read", took);

    let mut params = StoredParams::new();
    for (key, value) in heavy {
        let value: serde_json::Value = serde_json::from_str(value).unwrap();
        let typed = match (key, value) {
            ("hinge" | "slit_pattern", serde_json::Value::String(id)) => ParamValue::Choice(id),
            ("slit_rows", n) => ParamValue::Count(u32::try_from(n.as_u64().unwrap()).unwrap()),
            ("hinge_angle", n) => {
                ParamValue::Angle(curvyo_extension_core::Degrees(n.as_f64().unwrap()))
            }
            (_, n) => {
                ParamValue::Length(curvyo_document_core::Length::from_mm(n.as_f64().unwrap()))
            }
        };
        params.insert(key.to_owned(), typed.to_stored());
    }
    let generated = curvyo_ui_core::generate_object(
        "curvyo.generators",
        &GenerateRequest {
            kind: "hinge-box",
            params: &params,
            seed: Seed(1),
            edit: None,
            glyphs: None,
        },
    )
    .expect("the generators extension");
    // Back leaf 5 t + j = 21 mm at the defaults.
    let slots = band_slots_of(&generated, 21.0);
    println!("hinge box, Band: {slots} slits");
    assert!(slots >= 400, "at least 400 slits: {slots}");

    let mut s = session();
    s.set_generator_kind("curvyo.generators/hinge-box");
    assert!(s.place_generated(500.0, 300.0));
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "thickness", "3.2");
        let panel = s.generated_panel_json();
        assert!(panel.contains("inner_width"));
        s.draw_list()
    });
    check("hinge box, Pin, defaults, edit and panel read", took);
}

/// `0167` criterion 40 (ADR 0106 Amendment 3 decision 10): the default In wall hinge box edits
/// within the Pin's 100 ms of thread CPU time, the commit and the panel read included.
#[test]
fn the_default_in_wall_hinge_box_edits_within_the_budget() {
    let mut s = session();
    s.set_generator_kind("curvyo.generators/hinge-box");
    assert!(s.place_generated(500.0, 300.0));
    set(&mut s, "hinge", "\"wall\"");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "thickness", "3.2");
        let panel = s.generated_panel_json();
        assert!(panel.contains("inner_width"));
        s.draw_list()
    });
    check("hinge box, In wall, defaults, edit and panel read", took);
}

/// `0151` criterion 18: a value edited in the pending block redraws the ghost (the pending
/// generation, the draft generation and the frame) within the same budget, for the biggest ghost of
/// each kind. Thread CPU time, not wall time.
fn pending_edit_budget(kind: &str, heavy: &[(&str, &str)], edit: (&str, &str), label: &str) {
    let mut s = session();
    s.set_tool(Tool::Generators);
    s.toggle_generator_kind(kind);
    s.pointer_hover(curvyo_document_core::Point::new(500.0, 300.0), false, false);
    for (key, value) in heavy {
        set(&mut s, key, value);
    }
    let (_, took) = cpu_time_of(|| {
        let _ = s.preview_generated_value(edit.0, edit.1);
        s.draw_list()
    });
    check(&format!("{label}: pending preview and ghost"), took);
    let (_, took) = cpu_time_of(|| {
        set(&mut s, edit.0, edit.1);
        s.draw_list()
    });
    check(&format!("{label}: pending commit and ghost"), took);
}

#[test]
fn the_pending_ghost_of_a_gear_a_box_and_a_rounded_box_redraws_within_the_budget() {
    pending_edit_budget(
        "curvyo.generators/gear",
        &[
            ("teeth", "200"),
            ("module", "1"),
            ("web", "\"spokes\""),
            ("bore", "10"),
            ("keyway", "true"),
            ("spokes", "6"),
        ],
        ("module", "1.5"),
        "gear, 200 teeth",
    );
    pending_edit_budget(
        "curvyo.generators/box",
        &[
            ("inner_width", "400"),
            ("inner_depth", "400"),
            ("inner_height", "400"),
            ("finger_width", "2"),
            ("lid", "\"fingers\""),
        ],
        ("thickness", "3.2"),
        "box, 100 fingers per edge",
    );
    pending_edit_budget(
        "curvyo.generators/rounded-box",
        &[
            ("inner_width", "400"),
            ("inner_depth", "300"),
            ("inner_height", "100"),
            ("wall_slits", "\"all\""),
            ("slit_spacing", "4"),
        ],
        ("corner_radius", "30"),
        "rounded box, about 400 slots",
    );
    pending_edit_budget(
        "curvyo.generators/hinge-box",
        &[
            ("hinge", "\"band\""),
            ("inner_width", "500"),
            ("inner_depth", "300"),
            ("hinge_angle", "180"),
            ("hinge_radius", "1000"),
            ("slit_rows", "20"),
            ("slit_spacing", "0.5"),
        ],
        ("thickness", "3.2"),
        "hinge box, Band, 400 slits",
    );
}
