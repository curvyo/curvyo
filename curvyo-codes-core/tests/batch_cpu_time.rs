//! Budgets of ADR 0111 decision 17 (criterion 70), in thread CPU time, never wall time: the pre-flight of 100 rows
//! takes at most 20 ms and of 10,000 rows at most 1 s; the retained structures of 10,000 rows stay under 200 MB.
//! Asserted in a release build, printed in a debug build, as the other budget tests do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::time::Duration;

use curvyo_codes_core::batch::series::preflight;
use curvyo_codes_core::batch::{Rows, SeriesSettings, Source, TableRef};
use curvyo_extension_core::{Param, ParamValue};

/// The CPU time the calling thread has used so far; wall time where the file does not exist.
fn thread_cpu() -> Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .map_or_else(
            || {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                START.get_or_init(std::time::Instant::now).elapsed()
            },
            Duration::from_nanos,
        )
}

fn enforced() -> bool {
    !cfg!(debug_assertions) && std::path::Path::new("/proc/thread-self/schedstat").exists()
}

fn table(rows: usize) -> Vec<u8> {
    let mut text = String::from("product;batch;owner\n");
    for i in 0..rows {
        writeln!(text, "Lampe \u{c4}-{i};B{};\"M\u{fc}ller, Anna\"", i % 97).unwrap();
    }
    text.into_bytes()
}

fn measure(rows: usize) -> (Duration, usize, usize) {
    let bytes = table(rows);
    let settings = SeriesSettings {
        source: Source::Table,
        table: Some(TableRef {
            asset: "0".repeat(64),
            name: "t.csv".into(),
        }),
        ..SeriesSettings::default()
    };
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
        ParamValue::Text("{product}|{batch}|{owner}|{serial}".into()).to_stored(),
    );
    let started = thread_cpu();
    let parsed = Rows::from(&settings, Some(&bytes)).unwrap();
    let check = preflight(&template, &settings, &parsed);
    let spent = thread_cpu().saturating_sub(started);
    assert_eq!(check.ok as usize, rows);
    (spent, parsed.retained_bytes(), check.retained_bytes())
}

#[test]
fn the_pre_flight_of_100_rows_takes_at_most_20_ms() {
    let (spent, ..) = measure(100);
    println!("100 rows: {spent:?} (budget 20 ms)");
    if enforced() {
        assert!(spent <= Duration::from_millis(20), "{spent:?}");
    }
}

#[test]
fn the_pre_flight_of_10000_rows_takes_at_most_1_s_and_keeps_under_200_mb() {
    let (spent, table_bytes, check_bytes) = measure(10_000);
    println!("10,000 rows: {spent:?} (budget 1 s), retained {table_bytes} + {check_bytes} bytes");
    assert!(table_bytes + check_bytes < 200 * 1024 * 1024);
    if enforced() {
        assert!(spent <= Duration::from_secs(1), "{spent:?}");
    }
}
