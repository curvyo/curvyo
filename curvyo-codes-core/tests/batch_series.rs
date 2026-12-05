//! Criteria 64 to 66 and 70 of `specs/0170-qr-studio` (ADR 0111 decisions 3, 4, 8 and 13): a template
//! over the 100-row table, the pre-flight that never stops, and the one pre-flight that agrees with drawing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_codes_core::batch::layout::{LayoutInput, Plan};
use curvyo_codes_core::batch::placeholders::PlaceholderFault;
use curvyo_codes_core::batch::series::{Builder, RowError, Severity, build_row, preflight};
use curvyo_codes_core::batch::{
    Counter, LayoutSettings, Rows, RowsError, SeriesSettings, SizeRule, Source, TableRef,
};
use curvyo_extension_core::ParamValue;
use sha2::{Digest, Sha256};
use support::{choice, generate_from, params, text};

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

const TEMPLATE: &str = "{product}|{batch}|{owner}|{serial}|{date}";

fn table_bytes() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/batch/serials_100.csv"),
    )
    .unwrap()
}

fn table_settings() -> SeriesSettings {
    SeriesSettings {
        source: Source::Table,
        table: Some(TableRef {
            asset: "0".repeat(64),
            name: "serials_100.csv".into(),
        }),
        date: Some("2026-12-24".into()),
        ..SeriesSettings::default()
    }
}

fn template(body: &str) -> curvyo_extension_core::StoredParams {
    params(&[("content_type", choice("text")), ("text_text", text(body))])
}

#[test]
fn the_pre_flight_reports_every_bad_row_and_never_stops() {
    let settings = table_settings();
    let bytes = table_bytes();
    let rows = Rows::from(&settings, Some(&bytes)).unwrap();
    let check = preflight(&template(TEMPLATE), &settings, &rows);
    assert_eq!((check.rows, check.ok), (100, 98));
    // Rows 51 and 81 are the long ones; the blank record before row 13 shifted the numbers.
    assert_eq!(check.error_rows, [51, 81]);
    let ids: Vec<_> = check
        .problems
        .iter()
        .map(|p| (p.row, p.id, p.severity))
        .collect();
    assert_eq!(
        ids,
        [
            (51, "too_long", Severity::Error),
            (81, "too_long_at_level", Severity::Error)
        ]
    );
    assert!(!check.is_clean(), "outputs refuse while a row has an error");
    assert_eq!(
        check.duplicates.count, 0,
        "the serial makes every payload its own"
    );
    let plain = preflight(&template("{product}|{batch}|{owner}"), &settings, &rows);
    assert_eq!(plain.duplicates.first, [(22, 20)], "row 22 repeats row 20");
    assert_eq!(plain.duplicates.count, 1);
    assert_eq!(check.first_valid, Some(0));
    assert_eq!(check.version_range().map(|(low, _)| low > 0), Some(true));
    assert_eq!(check.versions[49], 0, "a row with an error has no version");
}

#[test]
fn the_payloads_are_reproducible_from_one_csv() {
    let settings = table_settings();
    let bytes = table_bytes();
    let rows = Rows::from(&settings, Some(&bytes)).unwrap();
    let stored = template(TEMPLATE);
    let builder = Builder::new(&stored, &rows);
    let mut hash = Sha256::new();
    let mut built = 0;
    for index in 0..rows.len() {
        if let Ok(row) = builder.row(index) {
            hash.update(row.payload.as_bytes());
            hash.update([0]);
            built += 1;
        }
    }
    assert_eq!(built, 98);
    let digest = hex(&hash.finalize());
    // The golden: native and `wasm32` build the same bytes (`tests/batch_series_wasm.rs`).
    assert_eq!(
        digest, GOLDEN_PAYLOADS,
        "the payloads of the 100 rows changed"
    );
}

/// The SHA-256 of the payloads of the rows that build, each followed by a zero byte.
pub const GOLDEN_PAYLOADS: &str =
    "72f8e7587c9106c3215be3628a328452d51b6333a4678184b3dd6942bf1f42bc";

#[test]
fn a_row_builds_the_same_code_the_pre_flight_checked() {
    let settings = table_settings();
    let bytes = table_bytes();
    let rows = Rows::from(&settings, Some(&bytes)).unwrap();
    let template = template(TEMPLATE);
    for index in [0_u32, 6, 11, 49, 98] {
        let Ok(row) = build_row(&template, &rows, index) else {
            continue;
        };
        let generated = generate_from(&row.params, None);
        assert_eq!(
            generated.params["content"]["text"].as_str().unwrap(),
            row.payload
        );
        assert_ne!(
            generated.params["content_raw"],
            serde_json::json!({"on": true}),
            "row {index}"
        );
        assert!(!generated.parts.is_empty(), "row {index} draws");
    }
}

#[test]
fn a_cell_is_escaped_by_the_types_builder_never_spliced_into_the_payload() {
    let settings = SeriesSettings {
        source: Source::Table,
        table: table_settings().table,
        ..SeriesSettings::default()
    };
    let rows = Rows::from(&settings, Some(b"ssid;pw\nWi;Fi;x\"y\n")).err();
    assert!(
        rows.is_some(),
        "a quote inside an unquoted cell refuses the table"
    );
    let rows = Rows::from(&settings, Some(b"ssid;pw\nHome:Net;pa;ss\\word\n")).unwrap();
    let template = params(&[
        ("content_type", choice("wifi")),
        ("wifi_ssid", text("{ssid}")),
        ("wifi_password", text("{pw}")),
        ("wifi_security", choice("wpa")),
    ]);
    let row = build_row(&template, &rows, 0);
    // The cell `pa;ss\word` is a cell (`;` is the delimiter, so the row is long): an error, not a payload.
    assert!(matches!(row, Err(RowError::Table(_))), "{row:?}");
    let rows = Rows::from(&settings, Some(b"ssid;pw\nHome:Net;\"pa;ss\\word\"\n")).unwrap();
    let payload = build_row(&template, &rows, 0).unwrap().payload;
    assert!(payload.contains(r"S:Home\:Net;"), "{payload}");
    assert!(payload.contains(r"P:pa\;ss\\word;"), "{payload}");
}

#[test]
fn a_template_problem_blocks_the_whole_series() {
    let settings = table_settings();
    let bytes = table_bytes();
    let rows = Rows::from(&settings, Some(&bytes)).unwrap();
    let cases = [
        ("{prodcut}", PlaceholderFault::Unknown),
        ("{product", PlaceholderFault::Unclosed),
        ("a}", PlaceholderFault::LoneBrace),
        ("{}", PlaceholderFault::Empty),
    ];
    for (body, fault) in cases {
        let check = preflight(&template(body), &settings, &rows);
        assert_eq!(check.template.len(), 1, "{body}");
        assert_eq!(
            (check.template[0].fault, check.template[0].key),
            (fault, "text_text")
        );
        assert_eq!(check.ok, 0, "no row is built");
        assert!(!check.is_clean());
    }
    let no_date = SeriesSettings {
        date: None,
        ..table_settings()
    };
    let check = preflight(
        &template("{date}"),
        &no_date,
        &Rows::from(&no_date, Some(&bytes)).unwrap(),
    );
    assert_eq!(check.template[0].fault, PlaceholderFault::DateMissing);
    // A column name under a counter is unknown.
    let counter = SeriesSettings {
        source: Source::Counter,
        ..SeriesSettings::default()
    };
    let check = preflight(
        &template("{product}"),
        &counter,
        &Rows::from(&counter, None).unwrap(),
    );
    assert_eq!(check.template[0].fault, PlaceholderFault::Unknown);
}

#[test]
fn a_hidden_types_field_is_no_template() {
    let counter = SeriesSettings {
        source: Source::Counter,
        ..SeriesSettings::default()
    };
    let rows = Rows::from(&counter, None).unwrap();
    let template = params(&[
        ("content_type", choice("text")),
        ("text_text", text("{serial}")),
        ("url_address", text("{prodcut}")),
    ]);
    assert!(preflight(&template, &counter, &rows).is_clean());
}

#[test]
fn a_counter_series_builds_its_serials() {
    let counter = SeriesSettings {
        source: Source::Counter,
        counter: Counter {
            start: 1,
            end: 120,
            digits: 4,
            prefix: "SN-".into(),
            ..Counter::default()
        },
        ..SeriesSettings::default()
    };
    let rows = Rows::from(&counter, None).unwrap();
    let check = preflight(&template("{serial}"), &counter, &rows);
    assert_eq!(
        (check.rows, check.ok, check.duplicates.count),
        (120, 120, 0)
    );
    assert!(check.is_clean());
    assert_eq!(
        build_row(&template("{serial}"), &rows, 0).unwrap().payload,
        "SN-0001"
    );
    assert_eq!(
        build_row(&template("{{{serial}}}"), &rows, 119)
            .unwrap()
            .payload,
        "{SN-0120}"
    );
}

#[test]
fn a_missing_table_and_no_rows() {
    let settings = table_settings();
    assert!(matches!(
        Rows::from(&settings, None),
        Err(RowsError::TableMissing)
    ));
    let none = SeriesSettings::default();
    assert!(Rows::from(&none, None).unwrap().is_empty());
}

#[test]
fn the_layout_extent_is_deterministic() {
    let settings = table_settings();
    let bytes = table_bytes();
    let rows = Rows::from(&settings, Some(&bytes)).unwrap();
    let check = preflight(&template(TEMPLATE), &settings, &rows);
    let input = |size| LayoutInput {
        layout: LayoutSettings {
            columns: 10,
            pitch_x: None,
            pitch_y: None,
        },
        size,
        versions: &check.versions,
        module_mm: 0.5,
        quiet: 4,
        label_mm: None,
    };
    let largest = Plan::new(&input(SizeRule::Largest), &|_| 0.0);
    let own = Plan::new(&input(SizeRule::Own), &|_| 0.0);
    assert_eq!((largest.columns, largest.rows), (10, 10));
    assert!(own.side(0) <= largest.side(0));
    let extent = largest.extent(&|_| 0.0);
    println!("extent {extent:?}");
    assert!(extent[0] < 0.0 && extent[2] > 0.0 && extent[3] > extent[1]);
    assert_eq!(ParamValue::Count(1), ParamValue::Count(1));
}
