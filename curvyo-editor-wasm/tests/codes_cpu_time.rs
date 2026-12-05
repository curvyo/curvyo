//! The cost of a parameter edit of a QR code (`specs/0144-qr-and-barcodes` criterion 17, ADR 0091
//! §10): the session's edit (encode, style, the one commit and the frame's canvas view) of a code of
//! version 10 within 20 ms and of version 40 within 100 ms of thread CPU time, for Square Merged
//! and Dot Separate. Asserted in release builds, printed in debug builds, as the other budget tests
//! do: `cargo test --release -p curvyo-editor-wasm --test budget codes_cpu_time:: -- --nocapture`. The
//! size of the saved file with the code is printed too (ADR 0091 §10).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::{Document, pack};
use curvyo_editor_wasm::{Session, Tool};

const QR: &str = "curvyo.codes/qr";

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

fn measure(version: usize, bytes: usize, budget: Duration) {
    for (name, dot) in [("Square Merged", false), ("Dot Separate", true)] {
        let mut s = session();
        s.set_generator_kind(QR);
        assert!(s.place_generated(200.0, 200.0));
        set(
            &mut s,
            "content",
            &serde_json::to_string(&text(bytes)).unwrap(),
        );
        if dot {
            set(&mut s, "module_shape", "\"dot\"");
        }
        let panel = s.generated_panel_json();
        assert!(!panel.contains("Too long"), "{panel}");
        // Two edits that change the module size (the generator, the one commit, the canvas view).
        let (_, took) = cpu_time_of(|| {
            set(&mut s, "module_size", "1.5");
            s.draw_list()
        });
        let size = s.pack("0.1.0").unwrap().len();
        println!("version {version}, {name}: the saved file is {size} bytes");
        check(&format!("QR version {version}, {name}"), took, budget);
    }
}

#[test]
fn a_version_10_code_edits_within_20_ms() {
    measure(10, 150, Duration::from_millis(20));
}

#[test]
fn a_version_40_code_edits_within_100_ms() {
    measure(40, 2300, Duration::from_millis(100));
}

/// Slice 4 (ADR 0091 P9): version 40 Dot Separate with the Finder colour and the Background on edits
/// within the same 100 ms (one more rectangle and a split of three finders, no tracing).
#[test]
fn a_version_40_dot_code_with_both_colours_edits_within_100_ms() {
    let mut s = session();
    s.set_generator_kind(QR);
    assert!(s.place_generated(200.0, 200.0));
    set(
        &mut s,
        "content",
        &serde_json::to_string(&text(2300)).unwrap(),
    );
    set(&mut s, "module_shape", "\"dot\"");
    set(&mut s, "background", "true");
    set(
        &mut s,
        "background_colour",
        "{\"r\": 250, \"g\": 240, \"b\": 200}",
    );
    set(&mut s, "finder_colour_on", "true");
    set(&mut s, "finder_colour", "{\"r\": 200, \"g\": 0, \"b\": 0}");
    let panel = s.generated_panel_json();
    assert!(!panel.contains("Too long"), "{panel}");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module_size", "1.5");
        s.draw_list()
    });
    check(
        "QR version 40, Dot Separate with both colours",
        took,
        Duration::from_millis(100),
    );
}

const EAN13: &str = "curvyo.codes/ean-13";

fn fonts_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

/// A session with the included faces listed and the ones wanted loaded (the human-readable text).
fn session_with_fonts() -> Session {
    let index: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fonts_dir().join("index.json")).unwrap())
            .unwrap();
    let faces = index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
            )
        })
        .collect();
    let mut s = session();
    s.set_font_list(curvyo_ui_core::FontBlock::Included, faces, Vec::new());
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
    s
}

/// Criterion 17, slice 2: a 1D code with its text regenerates within 20 ms (the glyph table is
/// built once per face, not per edit).
#[test]
fn a_one_d_code_with_text_edits_within_20_ms() {
    let mut s = session_with_fonts();
    s.set_generator_kind(EAN13);
    assert!(s.place_generated(200.0, 200.0));
    set(&mut s, "text_size", "2.5");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module_width", "0.4");
        s.draw_list()
    });
    check("EAN-13 with text", took, Duration::from_millis(20));
}

/// Criterion 12 and 17, slice 3: a Data Matrix of the largest size regenerates within 100 ms like a
/// version 40 QR code (Square Merged and Dot Separate).
#[test]
fn a_144_by_144_data_matrix_edits_within_100_ms() {
    let high: String = (0..1555)
        .map(|i| char::from(0xa1 + u8::try_from(i * 7 % 90).unwrap()))
        .collect();
    for (name, dot) in [("Square Merged", false), ("Dot Separate", true)] {
        let mut s = session();
        s.set_generator_kind("curvyo.codes/data-matrix");
        assert!(s.place_generated(200.0, 200.0));
        set(&mut s, "content", &serde_json::to_string(&high).unwrap());
        if dot {
            set(&mut s, "module_shape", "\"dot\"");
        }
        let (_, took) = cpu_time_of(|| {
            set(&mut s, "module_size", "1.5");
            s.draw_list()
        });
        let size = s.pack("0.1.0").unwrap().len();
        println!("144 x 144, {name}: the saved file is {size} bytes");
        check(
            &format!("Data Matrix 144, {name}"),
            took,
            Duration::from_millis(100),
        );
    }
}

// ---- `specs/0170-qr-studio` slice 1 (criterion S8, ADR 0108 decision 10) -----------------------------------

/// A typed code: the QR is an Email whose Body has `bytes` mixed bytes, so the payload builder runs
/// in every edit and the symbol has the version that follows.
fn typed_session(bytes: usize) -> Session {
    let mut s = session();
    s.set_generator_kind(QR);
    assert!(s.place_generated(200.0, 200.0));
    set(&mut s, "content_type", "\"email\"");
    set(&mut s, "email_to", "\"a@example.org\"");
    set(
        &mut s,
        "email_body",
        &serde_json::to_string(&text(bytes)).unwrap(),
    );
    let panel = s.generated_panel_json();
    assert!(!panel.contains("Too long"), "{panel}");
    s
}

#[test]
fn a_typed_code_of_1000_bytes_regenerates_within_100_ms() {
    let mut s = typed_session(1000);
    let (_, took) = cpu_time_of(|| {
        // The field edit builds the payload, encodes, styles and commits.
        set(&mut s, "email_subject", "\"Subject\"");
        s.draw_list()
    });
    check(
        "typed code, 1000 bytes, a field edit",
        took,
        Duration::from_millis(100),
    );
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module_size", "1.5");
        s.draw_list()
    });
    check(
        "typed code, 1000 bytes, a style edit",
        took,
        Duration::from_millis(100),
    );
}

/// The least CPU time of five edits of the module size that change the size (each is a full
/// regeneration, the canvas view included); the least leaves out a preempted run.
fn least_of_five(s: &mut Session) -> Duration {
    (0..5)
        .map(|n| {
            let size = format!("{}", 1.5 + f64::from(n) * 0.05);
            cpu_time_of(|| {
                set(s, "module_size", &size);
                s.draw_list()
            })
            .1
        })
        .min()
        .unwrap()
}

/// ADR 0108 decision 10 and plan 1.11: a typed code of version 40 Dot Separate, the worst case of
/// ADR 0091 §10 (94 ms measured), edits within that 94 ms plus 1 ms. The same bytes as Raw text are
/// measured beside it and printed: the typed path measured 1 to 3 ms over it on the build machine,
/// which is the noise of two sessions timed one after the other, so no relative bound is asserted.
#[test]
fn a_typed_version_40_dot_code_edits_within_95_ms() {
    let mut typed = typed_session(2280);
    set(&mut typed, "module_shape", "\"dot\"");
    let payload = {
        let block: serde_json::Value = serde_json::from_str(&typed.generated_panel_json()).unwrap();
        let row = block["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["param"]["key"] == "content")
            .unwrap();
        row["value"]["value"].as_str().unwrap().to_owned()
    };
    let mut raw = session();
    raw.set_generator_kind(QR);
    assert!(raw.place_generated(200.0, 200.0));
    set(
        &mut raw,
        "content",
        &serde_json::to_string(&payload).unwrap(),
    );
    set(&mut raw, "module_shape", "\"dot\"");
    // Each is measured twice in turn, so a cold start or a drift costs neither side alone.
    let (mut typed_took, mut raw_took) = (Duration::MAX, Duration::MAX);
    for _ in 0..2 {
        raw_took = raw_took.min(least_of_five(&mut raw));
        typed_took = typed_took.min(least_of_five(&mut typed));
    }
    println!("typed {typed_took:?}, the same bytes as raw text {raw_took:?}");
    check(
        "typed QR version 40 Dot Separate",
        typed_took,
        Duration::from_millis(95),
    );
}

#[test]
fn a_typed_version_40_square_code_edits_within_95_ms() {
    let mut s = typed_session(2280);
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module_size", "1.5");
        s.draw_list()
    });
    check(
        "typed QR version 40, a style edit",
        took,
        Duration::from_millis(95),
    );
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "email_subject", "\"Subject\"");
        s.draw_list()
    });
    check(
        "typed QR version 40, a field edit",
        took,
        Duration::from_millis(95),
    );
}

/// Slice 2 (criterion 33): a full card of about 1,000 bytes (every part filled, a long note) edits
/// within 100 ms of thread CPU time, in vCard 3.0 and 4.0.
#[test]
fn a_full_contact_card_of_1000_bytes_regenerates_within_100_ms() {
    for version in ["\"v3\"", "\"v4\""] {
        let mut s = session();
        s.set_generator_kind(QR);
        assert!(s.place_generated(200.0, 200.0));
        set(&mut s, "content_type", "\"contact\"");
        set(&mut s, "contact_format", version);
        for (key, value) in [
            ("contact_given", "\"Maria\""),
            ("contact_family", "\"M\u{fc}ller\""),
            ("contact_organisation", "\"Curvyo GmbH\""),
            (
                "contact_phones",
                "[{\"type\":\"mobile\",\"number\":\"+49 170 1234567\"},{\"type\":\"work\",\"number\":\"+49 30 123456\"}]",
            ),
            (
                "contact_emails",
                "[{\"type\":\"work\",\"address\":\"maria@example.com\"}]",
            ),
            (
                "contact_addresses",
                "[{\"type\":\"work\",\"street\":\"Hauptstr. 1\",\"city\":\"Berlin\",\"postal\":\"10115\",\"country\":\"Germany\"}]",
            ),
            ("contact_websites", "[{\"url\":\"https://example.com\"}]"),
            (
                "contact_social",
                "[{\"type\":\"github\",\"profile\":\"mariam\"}]",
            ),
        ] {
            set(&mut s, key, value);
        }
        set(
            &mut s,
            "contact_note",
            &serde_json::to_string(&text(700)).unwrap(),
        );
        let panel = s.generated_panel_json();
        assert!(!panel.contains("Too long"), "{panel}");
        let block: serde_json::Value = serde_json::from_str(&panel).unwrap();
        let payload = block["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["param"]["key"] == "content")
            .and_then(|row| row["value"]["value"].as_str().map(str::len))
            .unwrap();
        assert!(payload >= 1000, "the card is {payload} bytes");
        let (_, took) = cpu_time_of(|| {
            set(&mut s, "contact_title", "\"CTO\"");
            s.draw_list()
        });
        check("full card, a field edit", took, Duration::from_millis(100));
        let (_, took) = cpu_time_of(|| {
            set(&mut s, "module_size", "1.5");
            s.draw_list()
        });
        check("full card, a style edit", took, Duration::from_millis(100));
    }
}

/// Slice 3 (criterion 49, S8): a calendar event of about 1,000 bytes (a long description) edits within
/// 100 ms of thread CPU time.
#[test]
fn a_calendar_event_of_1000_bytes_regenerates_within_100_ms() {
    let mut s = session();
    s.set_generator_kind(QR);
    assert!(s.place_generated(200.0, 200.0));
    set(&mut s, "content_type", "\"calendar\"");
    for (key, value) in [
        ("calendar_title", "\"Open day\""),
        ("calendar_start_date", "\"2026-09-12\""),
        ("calendar_start_time", "\"10:00\""),
        ("calendar_zone", "\"utc\""),
    ] {
        set(&mut s, key, value);
    }
    set(
        &mut s,
        "calendar_description",
        &serde_json::to_string(&text(900)).unwrap(),
    );
    let panel = s.generated_panel_json();
    assert!(!panel.contains("Too long"), "{panel}");
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "calendar_location", "\"Berlin\"");
        s.draw_list()
    });
    check("event, a field edit", took, Duration::from_millis(100));
    let (_, took) = cpu_time_of(|| {
        set(&mut s, "module_size", "1.5");
        s.draw_list()
    });
    check("event, a style edit", took, Duration::from_millis(100));
}
