//! The cost of a QR series (`specs/0170-qr-studio` criterion 70, ADR 0111 decision 17), in thread CPU time,
//! never wall time: 100 styled codes within 1 s, 10,000 within 30 s, and the retained structures of 10,000
//! rows (table, rows, pre-flight, encode cache) under 200 MB. Asserted in release builds, printed in debug
//! builds: `cargo test --release -p curvyo-editor-wasm --test budget series_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_codes_core::batch::Source;
use curvyo_document_core::{Document, Point};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::series::{self, EncodeCache, SeriesEdit, SeriesView};
use curvyo_ui_core::{ExtensionSettings, instance};

const QR: &str = "curvyo.codes/qr";

fn check(label: &str, took: Duration, budget: Duration) {
    println!("{label}: {took:?} (budget {budget:?})");
    if !cfg!(debug_assertions) {
        assert!(took <= budget, "{label}: {took:?} is over {budget:?}");
    }
}

/// A styled counter series of `rows` codes (dots, separate finders, a background).
fn styled(rows: i64) -> (Document, ExtensionSettings, curvyo_document_core::NodeId) {
    let document = Document::new(1);
    let extensions = ExtensionSettings::default();
    let id = instance::place(&document, &extensions, QR, Point::new(0.0, 0.0)).unwrap();
    for (key, value) in [
        ("content_type", ParamValue::Choice("text".into())),
        (
            "text_text",
            ParamValue::Text("https://example.com/p/{serial}?batch=A".into()),
        ),
        ("module_shape", ParamValue::Choice("dot".into())),
        ("output", ParamValue::Choice("separate".into())),
        ("background", ParamValue::Switch(true)),
    ] {
        instance::change_value(&document, &extensions, id, key, &value).unwrap();
    }
    series::apply(
        &document,
        &extensions,
        id,
        &SeriesEdit::Source(Source::Counter),
    )
    .unwrap();
    series::apply(&document, &extensions, id, &SeriesEdit::CounterEnd(rows)).unwrap();
    (document, extensions, id)
}

fn generate_all(rows: i64) -> (Duration, usize) {
    let (document, _, id) = styled(rows);
    let snapshot = document.generated(id).unwrap();
    let view = SeriesView::build(&snapshot, None);
    let mut cache = EncodeCache::default();
    let ((), took) = cpu_time_of(|| {
        for index in 0..view.check.rows {
            cache.cell(&view, index).unwrap();
        }
    });
    assert_eq!(cache.encodes, u64::try_from(rows).unwrap());
    let retained = cache.bytes() + view.check.retained_bytes();
    (took, retained)
}

#[test]
fn a_hundred_styled_codes_are_generated_within_1_s() {
    let (took, _) = generate_all(100);
    check("100 styled codes", took, Duration::from_secs(1));
}

#[test]
fn ten_thousand_styled_codes_are_generated_within_30_s_and_the_memory_is_bounded() {
    let (took, retained) = generate_all(10_000);
    check("10,000 styled codes", took, Duration::from_secs(30));
    println!("retained {retained} bytes");
    assert!(retained < 200 * 1024 * 1024, "{retained}");
    assert!(
        retained <= curvyo_ui_core::series::CACHE_CAP_BYTES + 5 * 1024 * 1024,
        "the cache is capped at 64 MB: {retained}"
    );
}
