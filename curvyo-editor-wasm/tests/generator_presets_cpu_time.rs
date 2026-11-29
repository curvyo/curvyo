//! The cost of applying a generator preset (`specs/0151-generator-ui-polish` criterion 30): on
//! the pending object, applying a preset and drawing the frame costs no more than a field edit and
//! its frame, for the biggest default ghost of each kind (thread CPU time, not wall time). Asserted
//! in release builds with a small allowance for timer noise, printed in debug builds:
//! `cargo test --release -p curvyo-editor-wasm --test budget generator_presets_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool};

/// Timer noise a single measurement may carry on top of the field edit's cost.
const NOISE: Duration = Duration::from_millis(3);

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 900.0);
    s.seed_record_ids(&[0x33; 16]);
    s.set_tool(Tool::Generators);
    s
}

/// The best of five runs of `body`, so one scheduling hiccup does not decide.
fn best_of(mut body: impl FnMut(usize)) -> Duration {
    (0..5).map(|run| cpu_time_of(|| body(run)).1).min().unwrap()
}

fn check(kind: &str, key: &str, values: [&str; 2]) {
    let mut s = session();
    s.toggle_generator_kind(kind);
    s.pointer_hover(Point::new(400.0, 300.0), false, false);
    let _ = s.set_generated_value(key, values[0]);
    let first: serde_json::Value =
        serde_json::from_str(&s.save_generator_preset(Some("A"), true, 1)).unwrap();
    let _ = s.set_generated_value(key, values[1]);
    let second: serde_json::Value =
        serde_json::from_str(&s.save_generator_preset(Some("B"), true, 2)).unwrap();
    let ids = [
        first["id"].as_str().unwrap().to_owned(),
        second["id"].as_str().unwrap().to_owned(),
    ];
    let edit = best_of(|run| {
        let answer = s.set_generated_value(key, values[run % 2]);
        assert!(!answer.contains("error"), "{answer}");
        let _ = s.draw_list();
    });
    let apply = best_of(|run| {
        let answer = s.apply_generator_preset(&ids[run % 2]);
        assert!(!answer.contains("error"), "{answer}");
        let _ = s.draw_list();
    });
    println!("{kind}: apply {apply:?}, field edit {edit:?}");
    if !cfg!(debug_assertions) {
        assert!(
            apply <= edit + edit / 4 + NOISE,
            "{kind}: applying ({apply:?}) costs more than a field edit ({edit:?})"
        );
    }
}

#[test]
fn applying_a_preset_costs_no_more_than_a_field_edit() {
    check("curvyo.generators/gear", "teeth", ["24", "25"]);
    check("curvyo.generators/box", "inner_width", ["120", "121"]);
    check("curvyo.generators/rounded-box", "thickness", ["3", "4"]);
    check("curvyo.codes/qr", "content", ["\"ZQX-1\"", "\"ZQX-2\""]);
}
