//! Feature `laser.power_ramp` (ADR dqvc and p4a3 decision 9; `specs/3q0n-machine-setup-and-jog`
//! S12-C1): a test grid whose recipe has one row of 3 to 20 columns. The golden lists the feature
//! as `readonly` v1, reads back and saves unchanged, and an older build opens it read-only. A
//! grid of two rows or more lists no feature. `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    CornerRadii, DerivedPart, DerivedRow, Document, DocumentSize, FixtureParams, GridItems,
    GridStep, Length, NewGridCell, NewGridObject, NewOutputPage, Point, RectBounds, SaveError,
    Shape, Style, TestGridWrite, pack, unpack,
};
use serde_json::{Map, Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn map(value: Value) -> Map<String, Value> {
    let Value::Object(map) = value else {
        panic!("a map")
    };
    map
}

/// A grid of `rows` rows of 5 columns: power 10 to 50 % on the columns, speed fixed.
fn document(rows: u8) -> Document {
    let d = Document::new(1);
    let profile: FixtureParams = map(json!({
        "id": "generic-laser", "name": "Generic laser", "origin": "top_left",
        "max_feed_mm_per_min": 6000, "max_power": 1000, "laser_mode": true,
        "motorised_z": false,
    }));
    let m = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: Some(&profile),
            work_area: DocumentSize::from_mm(600.0, 400.0),
        })
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    let recipe = map(json!({
        "id": "R4M7K", "kind": "cut",
        "columns": {"param": "power", "min": 10.0, "max": 50.0, "count": 5},
        "rows": {"param": "speed", "min": 3000, "max": if rows == 1 { 3000 } else { 6000 }, "count": rows},
        "fixed": {"passes": 1}, "cell_mm": 10.0, "crosshatch": false,
    }));
    let mut cells = Vec::new();
    let mut names = vec!["R4M7K labels".to_owned()];
    let mut settings = vec![map(
        json!({"main": {"power_pct": 10.0, "speed_mm_min": 3000, "passes": 1}}),
    )];
    let mut parts = vec![DerivedPart::Labels];
    for row in 0..rows {
        for column in 0..5_u8 {
            let (x, y) = (12.0 * f64::from(column), 12.0 * f64::from(row));
            cells.push(NewGridCell {
                shape: Shape::Rect {
                    bounds: RectBounds::from_corners(
                        Point::new(x, y),
                        Point::new(x + 10.0, y + 10.0),
                    ),
                    corner_radii: CornerRadii::uniform(Length::from_mm(0.0)),
                },
                style: Style::default(),
                tag: map(json!({"column": column, "row": row})),
                image: None,
            });
            names.push(format!("{} % · R4M7K", 10 + 10 * u32::from(column)));
            settings.push(map(json!({"main": {
                "power_pct": 10.0 + 10.0 * f64::from(column), "speed_mm_min": 3000, "passes": 1}})));
            parts.push(DerivedPart::Cell { column, row });
        }
    }
    let items = GridItems {
        cells,
        labels: Vec::new(),
    };
    let derived: Vec<DerivedRow<'_>> = (0..names.len())
        .map(|n| DerivedRow {
            part: parts[n],
            kind: "cut",
            name: &names[n],
            settings: &settings[n],
            options: None,
            at: usize::MAX,
        })
        .collect();
    d.place_test_grid(&NewGridObject {
        name: "Test grid R4M7K",
        write: TestGridWrite {
            manufacturing: m,
            recipe: &recipe,
            items: &items,
            rows: &derived,
        },
        lasered: None,
        step: GridStep::Add,
    })
    .unwrap();
    d
}

#[test]
fn s12_c01_the_golden_lists_the_feature_and_an_older_build_opens_it_read_only() {
    let name = "laser_power_ramp_v1.curvyo";
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), pack(&document(1), "0.1.0").unwrap()).unwrap();
    }
    let golden = std::fs::read(fixture_path(name)).unwrap();
    let features = features_of(&golden);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["laser.power_ramp"]
    );
    assert_eq!(features["laser.power_ramp"]["level"], "readonly");
    assert_eq!(features["laser.power_ramp"]["v"], 1);
    let opened = unpack(2, &golden).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let again = pack(&opened, "0.1.0").unwrap();
    assert_eq!(features_of(&again), features, "saves back with the feature");
    let older = unpack(3, &as_older_build_sees_it(&golden, "laser.power_ramp")).unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "laser.power_ramp"
    );
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "laser.power_ramp".into()
        })
    );
}

#[test]
fn s12_c01_a_grid_of_two_rows_lists_no_feature() {
    assert!(features_of(&pack(&document(2), "0.1.0").unwrap()).is_null());
}
