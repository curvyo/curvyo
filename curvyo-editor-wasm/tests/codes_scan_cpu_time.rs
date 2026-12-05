//! The cost of the scan checks of a version-40 QR code (`specs/0170-qr-studio` criterion 52, ADR 0108
//! amendment A8), in thread CPU time: one decoder test (Dot Separate, Background on) within 150 ms,
//! the same under every condition at its maximum within 400 ms, and the static checks of a code with
//! a gradient within 5 ms. Asserted in release builds, printed in debug builds:
//! `cargo test --release -p curvyo-editor-wasm --test budget codes_scan_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_codes_core::scan::{Conditions, GradientInk, Ink, RAMP_LEN};
use curvyo_document_core::{Affine, Color, Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool, run_code_scan};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::code_checks::{CodeFacts, Placement, ScanState, checks};
use curvyo_ui_core::code_scan_input::GroundSource;
use curvyo_ui_core::instance;

const QR: &str = "curvyo.codes/qr";

fn check(label: &str, took: Duration, budget: Duration) {
    println!("{label}: {took:?} (budget {budget:?})");
    if !cfg!(debug_assertions) {
        assert!(took <= budget, "{label}: {took:?} is over {budget:?}");
    }
}

/// A text of `bytes` mixed bytes (byte mode, so the version follows the length).
fn text(bytes: usize) -> String {
    (0..bytes)
        .map(|i| char::from(b'a' + u8::try_from((i * 7 + i / 5) % 26).unwrap()))
        .collect()
}

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Generators);
    s.resize_viewport(1600.0, 900.0);
    s.set_generator_kind(QR);
    assert!(s.place_generated(200.0, 200.0));
    s.set_tool(Tool::Select);
    for (key, value) in [
        ("content", serde_json::to_string(&text(2300)).unwrap()),
        ("module_shape", "\"dot\"".to_owned()),
        ("output", "\"separate\"".to_owned()),
        ("background", "true".to_owned()),
    ] {
        let answer = s.set_generated_value(key, &value);
        assert!(!answer.contains("error"), "{key}: {answer}");
    }
    s
}

#[test]
fn a_version_40_decoder_test_runs_within_150_ms() {
    let s = session();
    let request = s.code_scan_request_json();
    assert!(request.len() > 10);
    let (answer, took) = cpu_time_of(|| run_code_scan(&request));
    assert!(answer.contains("\"Match\""), "the code reads back");
    check("decoder test, version 40", took, Duration::from_millis(150));
}

#[test]
fn a_version_40_decoder_test_with_every_condition_runs_within_400_ms() {
    let mut s = session();
    assert!(s.set_code_scan_conditions(&serde_json::to_string(&Conditions::maximum()).unwrap()));
    let request = s.code_scan_request_json();
    let (answer, took) = cpu_time_of(|| run_code_scan(&request));
    assert!(answer.contains("\"report\""));
    check(
        "decoder test, version 40, every condition",
        took,
        Duration::from_millis(400),
    );
}

#[test]
fn the_static_checks_of_a_version_40_code_with_a_gradient_take_at_most_5_ms() {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, QR, Point::new(50.0, 40.0)).unwrap();
    for (key, value) in [
        ("content", ParamValue::Text(text(2300))),
        ("module_shape", ParamValue::Choice("dot".to_owned())),
    ] {
        instance::change_value(&document, &settings, id, key, &value).unwrap();
    }
    let snapshot = document.generated(id).unwrap();
    let view = instance::view(&settings, &snapshot);
    let ramp = (0..RAMP_LEN)
        .map(|i| {
            let v = u8::try_from(i).unwrap();
            Color { r: v, g: v, b: v }
        })
        .collect();
    let ink = Ink::Gradient(GradientInk {
        map: Affine::new(1.0 / 120.0, 0.0, 0.0, 0.0, 0.5, 0.0),
        radial: false,
        ramp,
    });
    let facts = CodeFacts {
        view: &view,
        record: &snapshot.record,
        ink: &ink,
        filled: true,
        ground: (Color::WHITE, GroundSource::Document),
        placement: Placement::Cnc { tool_mm: Some(1.0) },
        scan: ScanState::NeverRun,
    };
    let (found, took) = cpu_time_of(|| checks(&facts, Conditions::default()));
    assert!(found.encoding.why.iter().any(|l| l.id == "contrast"));
    check(
        "static checks, version 40, gradient",
        took,
        Duration::from_millis(5),
    );
}
