//! The determinism of a series (`specs/0170-qr-studio` criterion 70, ADR 0111 decision 17): the SHA-256 of
//! the payloads of the 100-row table, their versions and the extent of the grid are fixed, natively and
//! in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-codes-core --test batch_golden
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_codes_core::batch::layout::{LayoutInput, Plan};
use curvyo_codes_core::batch::series::{Builder, preflight};
use curvyo_codes_core::batch::{LayoutSettings, Rows, SeriesSettings, SizeRule, Source, TableRef};
use curvyo_extension_core::{Param, ParamValue};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const TABLE: &[u8] = include_bytes!("fixtures/batch/serials_100.csv");

/// The payloads of the 98 rows that build, each followed by a zero byte.
const PAYLOADS: &str = "72f8e7587c9106c3215be3628a328452d51b6333a4678184b3dd6942bf1f42bc";
/// The versions of the 100 rows, 0 for a row with an error.
const VERSIONS: &str = "b6ad3697a6cdcc3c224dad3f37125a982a232d6568688c00531a5512ba46873a";
/// The extent of the grid at 0.5 mm modules, quiet zone 4, 10 columns, Largest version.
const EXTENT: [f64; 4] = [-10.25, -10.25, 239.75, 239.75];

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

#[test]
fn the_series_of_the_hundred_row_table_is_the_same_everywhere() {
    let settings = SeriesSettings {
        source: Source::Table,
        table: Some(TableRef {
            asset: "0".repeat(64),
            name: "t.csv".into(),
        }),
        date: Some("2026-12-24".into()),
        ..SeriesSettings::default()
    };
    let rows = Rows::from(&settings, Some(TABLE)).unwrap();
    let mut template = Param::defaults(
        &curvyo_codes_core::manifest()
            .generators()
            .next()
            .unwrap()
            .schema(),
    );
    template.insert(
        "content_type".into(),
        ParamValue::Choice("text".into()).to_stored(),
    );
    template.insert(
        "text_text".into(),
        ParamValue::Text("{product}|{batch}|{owner}|{serial}|{date}".into()).to_stored(),
    );
    let builder = Builder::new(&template, &rows);
    let mut hash = Sha256::new();
    for index in 0..rows.len() {
        if let Ok(row) = builder.row(index) {
            hash.update(row.payload.as_bytes());
            hash.update([0]);
        }
    }
    assert_eq!(hex(&hash.finalize()), PAYLOADS);
    let check = preflight(&template, &settings, &rows);
    assert_eq!(hex(&Sha256::digest(check.versions.clone())), VERSIONS);
    let plan = Plan::new(
        &LayoutInput {
            layout: LayoutSettings {
                columns: 10,
                pitch_x: None,
                pitch_y: None,
            },
            size: SizeRule::Largest,
            versions: &check.versions,
            module_mm: 0.5,
            quiet: 4,
            label_mm: None,
        },
        &|_| 0.0,
    );
    let extent = plan.extent(&|_| 0.0);
    for (found, expected) in extent.iter().zip(EXTENT) {
        assert!((found - expected).abs() < 1e-9, "{extent:?}");
    }
}
