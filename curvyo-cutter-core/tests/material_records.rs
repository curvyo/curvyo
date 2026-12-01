//! The cutter material record goldens of `specs/0159-cutting-plotter` criterion 63
//! (`tests/fixtures/materials/`): a material with sets for three tools, a Design Space setting and
//! a test history reads back and writes byte for byte; a damaged one and one of a newer format
//! are skipped with their reason; another family's record is skipped silently (`adrs.md` L1).
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the full golden.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_cutter_core::{
    CutTest, CutterMaterial, CutterSet, MachineTie, MaterialError, MaterialSpeed, MaterialTool,
    Passes, PressurePct, SetSource, Thickness, is_cutter_material_record,
    merge_cutter_material_record, read_material_record, write_material_record,
};
use curvyo_library_core::{MergeReason, RecordMerge};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const ID: &str = "7a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";

fn set(tool: MaterialTool, pressure: u64, speed: u64, passes: u64, source: SetSource) -> CutterSet {
    CutterSet {
        tool,
        pressure: PressurePct::new(pressure).unwrap(),
        speed: MaterialSpeed::new(speed).unwrap(),
        passes: Passes::new(passes).unwrap(),
        source,
    }
}

fn full() -> CutterMaterial {
    CutterMaterial {
        id: ID.to_owned(),
        modified: 1_764_500_000_000,
        name: "Vinyl".to_owned(),
        machine: MachineTie {
            id: "generic-hpgl-cutter".to_owned(),
            name: "Generic HPGL cutter".to_owned(),
        },
        thickness: Thickness::from_mm(0.08),
        design_space_setting: "Premium Vinyl".to_owned(),
        sets: vec![
            set(
                MaterialTool::DragKnife,
                40,
                20,
                1,
                SetSource::Test("K7Q2M".to_owned()),
            ),
            set(MaterialTool::ScoringTool, 25, 30, 1, SetSource::Typed),
            set(MaterialTool::Pen, 10, 100, 1, SetSource::Typed),
        ],
        tests: vec![CutTest {
            id: "K7Q2M".to_owned(),
            cells: 5,
            pressure_from: PressurePct::new(20).unwrap(),
            pressure_to: PressurePct::new(60).unwrap(),
            speed: MaterialSpeed::new(20).unwrap(),
            passes: Passes::ONE,
            best: Some(2),
            second: Some(3),
        }],
    }
}

fn name() -> String {
    format!("{ID}.json")
}

#[test]
fn c63_the_full_record_reads_back_and_writes_byte_for_byte() {
    let golden = include_str!("fixtures/materials/full.json");
    let text = write_material_record(&full());
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/materials/full.json");
        std::fs::write(path, &text).unwrap();
        return;
    }
    assert_eq!(text, golden);
    assert_eq!(read_material_record(&name(), golden), Ok(full()));
    assert!(is_cutter_material_record(golden));
}

#[test]
fn c63_damaged_and_newer_records_are_skipped_with_their_reason() {
    let damaged = include_str!("fixtures/materials/damaged.json");
    assert_eq!(
        read_material_record(&name(), damaged),
        Err(MaterialError::Damaged("Pressure is 1 to 100 %.".to_owned()))
    );
    let newer = include_str!("fixtures/materials/newer.json");
    assert_eq!(
        read_material_record(&name(), newer),
        Err(MaterialError::Newer)
    );
    let incoming = include_str!("fixtures/materials/full.json");
    assert_eq!(
        merge_cutter_material_record(ID, damaged, Some(incoming)),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Damaged
        }
    );
}

/// `adrs.md` L1: a laser material or a fabric in `materials/` is another family's.
#[test]
fn l1_another_familys_record_is_skipped_silently() {
    let full = include_str!("fixtures/materials/full.json");
    for kind in ["laser", "embroidery"] {
        let other = full.replacen("\"kind\": \"cutter\"", &format!("\"kind\": \"{kind}\""), 1);
        assert_eq!(
            read_material_record(&name(), &other),
            Err(MaterialError::OtherFamily)
        );
        assert!(!is_cutter_material_record(&other));
    }
}
