//! Format 102 (`specs/0170-qr-studio` slice 5, ADR 0111): the register `generated_series`, its goldens
//! (`qr_series_v102.curvyo`, `qr_series_damaged_v102.curvyo`, `qr_series_missing_table_v102.curvyo`), the damage
//! rules and the asset of the table. `CURVYO_WRITE_FIXTURES=1` rewrites the goldens.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::affine::Affine;
use crate::container::{pack, unpack};
use crate::document::{CURRENT_FORMAT_VERSION, Document, OBJECTS_TREE};
use crate::error::OpenError;
use crate::generated_codec::GeneratedRecord;
use crate::generated_series::{SeriesChange, SeriesMap, series_is_valid};
use crate::path_model::NodeId;
use crate::paths::tree_id_of;

const GOLDEN: &str = "qr_series_v102.curvyo";
const DAMAGED: &str = "qr_series_damaged_v102.curvyo";
const MISSING: &str = "qr_series_missing_table_v102.curvyo";
const TABLE: &[u8] = b"\xEF\xBB\xBFproduct;batch\r\nLampe;7\r\nTisch;8\r\n";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn square() -> Vec<f64> {
    vec![
        0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 4.0, 0.0, 4.0, 0.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 0.0, 4.0,
        0.0, 4.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0,
    ]
}

fn record() -> GeneratedRecord {
    GeneratedRecord {
        kind: "curvyo.codes/qr".into(),
        seed: 5,
        params: serde_json::Map::new(),
        parts: vec![vec![square()]],
        part_keys: vec!["code".into()],
        part_paints: std::collections::BTreeMap::new(),
    }
}

fn series(asset: &str) -> SeriesMap {
    let Value::Object(map) = json!({
        "source": "table",
        "counter": { "start": 1, "end": 100, "step": 1, "digits": 0, "prefix": "", "suffix": "" },
        "table": { "asset": asset, "name": "lampen.csv" },
        "date": "2026-12-24",
        "size": "largest",
        "layout": { "columns": 2, "pitch_x": null, "pitch_y": { "mm": 30.0 } },
        "label": { "text": "{serial}", "font": { "font": null }, "size": { "mm": 3.0 } },
        "rows": 2,
        "extent": [-14.5, -14.5, 48.5, 14.5],
    }) else {
        unreachable!()
    };
    map
}

fn with_series(table_in_file: bool) -> (Document, NodeId, String) {
    let document = Document::new(1);
    let id = document
        .create_generated(&record(), Affine::IDENTITY)
        .unwrap();
    let hash = crate::assets::AssetHash::of(TABLE);
    if table_in_file {
        assert_eq!(document.insert_asset(TABLE).unwrap(), hash);
    }
    document
        .change_generated_with_series(
            id,
            &record(),
            Affine::IDENTITY,
            &SeriesChange::Set(series(hash.as_str())),
            "load_series_table",
            &[("field", "table".to_owned())],
        )
        .unwrap();
    (document, id, hash.as_str().to_owned())
}

fn golden() -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(
            fixture(GOLDEN),
            pack(&with_series(true).0, "0.1.0").unwrap(),
        )
        .unwrap();
        std::fs::write(
            fixture(MISSING),
            pack(&with_series(false).0, "0.1.0").unwrap(),
        )
        .unwrap();
        std::fs::write(fixture(DAMAGED), damaged_bytes()).unwrap();
    }
    std::fs::read(fixture(GOLDEN)).unwrap()
}

fn damaged_bytes() -> Vec<u8> {
    let (document, id, _) = with_series(true);
    let tree = document.loro().get_tree(OBJECTS_TREE);
    let meta = tree.get_meta(tree_id_of(id)).unwrap();
    // The extent runs backwards: x0 is beyond x1.
    let mut broken = series(crate::assets::AssetHash::of(TABLE).as_str());
    broken.insert("extent".into(), json!([5.0, 0.0, 1.0, 1.0]));
    meta.insert(
        crate::generated_series::KEY_SERIES,
        crate::generated_codec::json_to_loro(&Value::Object(broken)),
    )
    .unwrap();
    document.loro().commit();
    pack(&document, "0.1.0").unwrap()
}

#[test]
fn the_golden_is_the_current_format_and_round_trips_the_register_and_the_table() {
    let bytes = golden();
    let (document, _id, hash) = with_series(true);
    let reopened = unpack(2, &bytes).unwrap();
    assert_eq!(reopened.own_step_count(), 0, "opening writes nothing");
    let id = reopened.read_objects().objects.first().unwrap().id();
    let stored = reopened.generated_series(id).unwrap();
    assert_eq!(stored, series(&hash));
    assert_eq!(reopened.generated_series(id), document.generated_series(id));
    let parsed = crate::assets::AssetHash::parse(&hash).unwrap();
    assert_eq!(&*reopened.asset(&parsed).unwrap(), TABLE, "BOM included");
    assert!(reopened.used_table_hashes().contains(&parsed));
    // The path snapshot carries the extent and never stores it.
    let crate::ObjectSnapshot::Path(path) = reopened.object(id).unwrap() else {
        panic!("a path")
    };
    let extent = path.series_extent.unwrap().0;
    assert_eq!(
        (extent[0].x, extent[0].y, extent[2].x, extent[2].y),
        (-14.5, -14.5, 48.5, 14.5)
    );
    // Saved again, the same register.
    let again = unpack(3, &pack(&reopened, "0.1.0").unwrap()).unwrap();
    assert_eq!(again.generated_series(id), Some(series(&hash)));
}

#[test]
fn a_build_that_stops_at_95_refuses_the_file_by_its_version() {
    let manifest_version = |bytes: &[u8]| {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["format_version"]
            .as_u64()
            .unwrap()
    };
    // The golden was written at 102; later formats keep it readable.
    assert_eq!(manifest_version(&golden()), 102);
    // Every file this build saves is newer than a build at 95, with or without a series.
    let plain = pack(&Document::new(1), "0.1.0").unwrap();
    assert_eq!(manifest_version(&plain), u64::from(CURRENT_FORMAT_VERSION));
    const { assert!(CURRENT_FORMAT_VERSION > 101) };
}

#[test]
fn a_file_of_the_previous_format_opens_unchanged_and_writes_nothing() {
    let bytes = std::fs::read(fixture("generated_part_paint_v70.curvyo")).unwrap();
    let document = unpack(2, &bytes).unwrap();
    let id = document.read_objects().objects.first().unwrap().id();
    assert_eq!(document.generated_series(id), None);
    assert_eq!(document.own_step_count(), 0);
}

#[test]
fn a_damaged_register_is_refused_at_open() {
    golden();
    let bytes = std::fs::read(fixture(DAMAGED)).unwrap();
    assert!(matches!(unpack(2, &bytes), Err(OpenError::Damaged)));
}

#[test]
fn a_table_that_is_not_in_the_file_opens_with_its_register() {
    golden();
    let bytes = std::fs::read(fixture(MISSING)).unwrap();
    let document = unpack(2, &bytes).unwrap();
    let id = document.read_objects().objects.first().unwrap().id();
    let stored = document.generated_series(id).unwrap();
    let hash = crate::generated_series::series_table_hash(&stored).unwrap();
    assert!(
        document.asset(&hash).is_none(),
        "the bytes are missing, the register stays"
    );
}

#[test]
fn the_damage_rules() {
    let good = series(&"a".repeat(64));
    assert!(series_is_valid(&good));
    let broken = |key: &str, value: Value| {
        let mut map = good.clone();
        map.insert(key.to_owned(), value);
        series_is_valid(&map)
    };
    assert!(!broken("source", json!("nonsense")));
    assert!(!broken("source", json!(1)));
    assert!(!broken("table", json!({ "asset": "ABC", "name": "x" })));
    assert!(!broken(
        "table",
        json!({ "asset": "A".repeat(64), "name": "x" })
    ));
    assert!(!broken("table", json!(5)));
    assert!(!broken("rows", json!(-1)));
    assert!(!broken("rows", json!(4_294_967_296_u64)));
    assert!(!broken("rows", json!("2")));
    assert!(!broken("extent", json!([0.0, 0.0, 1.0])));
    assert!(!broken("extent", json!([1.0, 0.0, 0.0, 1.0])));
    assert!(!broken("extent", json!([0.0, 0.0, 1e8, 1.0])));
    assert!(!broken("extent", json!([0.0, 0.0, "x", 1.0])));
    assert!(broken("source", json!("none")));
    // A bad value of a field the extension reads is not damage: it reads as its default.
    assert!(broken("size", json!(5)));
    assert!(broken("layout", json!("x")));
    let mut no_table = good;
    no_table.remove("table");
    assert!(series_is_valid(&no_table));
}

#[test]
fn the_table_stays_through_the_pruner_and_goes_when_the_series_is_removed() {
    let (document, id, hash) = with_series(true);
    let parsed = crate::assets::AssetHash::parse(&hash).unwrap();
    document.prune_assets();
    assert!(document.asset(&parsed).is_some(), "named by a series");
    document
        .change_generated_with_series(
            id,
            &record(),
            Affine::IDENTITY,
            &SeriesChange::Remove,
            "change_series",
            &[],
        )
        .unwrap();
    assert!(document.generated_series(id).is_none());
    document.prune_assets();
    assert!(
        document.asset(&parsed).is_none(),
        "no series names it any more"
    );
}

#[test]
fn convert_to_paths_leaves_no_register_on_the_plain_path() {
    let (document, id, _) = with_series(true);
    let anchors = |x: f64| {
        (0..4_u32)
            .map(|i| {
                crate::NewAnchor::corner(
                    crate::AnchorId::new(9, u64::from(i) + 1),
                    crate::Point::new(x + f64::from(i), 0.0),
                )
            })
            .collect::<Vec<_>>()
    };
    document
        .convert_generated(id, &[vec![(anchors(0.0), true)]])
        .unwrap();
    assert!(document.generated_series(id).is_none());
    let tree = document.loro().get_tree(OBJECTS_TREE);
    let meta = tree.get_meta(tree_id_of(id)).unwrap();
    assert!(meta.get(crate::generated_series::KEY_SERIES).is_none());
}

#[test]
fn an_invalid_register_is_refused_by_the_command() {
    let (document, id, hash) = with_series(true);
    let mut bad = series(&hash);
    bad.insert("rows".into(), json!(-3));
    assert_eq!(
        document.change_generated_with_series(
            id,
            &record(),
            Affine::IDENTITY,
            &SeriesChange::Set(bad),
            "change_series",
            &[]
        ),
        Err(crate::GeneratedError::Invalid)
    );
}
