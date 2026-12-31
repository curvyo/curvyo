//! Format 71 (`specs/0166-stroke-burn` criteria 3, 20, 21; `adrs.md` B2, B3, B10): the goldens
//! `laser_burn_v71.curvyo` and `laser_burn_damaged_v71.curvyo` read back every operation Burns and
//! every own `burn.<key>` as plain values and save back unchanged; an older file opens with no
//! Burns and writes nothing; a file of the next format is refused. The laser extension's reading
//! of the same goldens is in `curvyo-laser-core/tests/burn_document_goldens.rs`.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the goldens of the current format only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, DocumentSize, ItemRecord, NewOperation, NewOutputPage,
    NodeId, OWN_BURN_COMMIT_LABEL, OpenError, Point, RectBounds, member_key_text, pack, unpack,
};
use serde_json::{Map, Value, json};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() && name.contains("_v71") {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn map(value: Value) -> Map<String, Value> {
    let Value::Object(map) = value else {
        panic!("a map")
    };
    map
}

fn laser(d: &Document) -> NodeId {
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Laser",
        profile: None,
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn op(d: &Document, mfg: NodeId, kind: &str, name: &str, members: &[Vec<NodeId>]) -> NodeId {
    let id = d
        .add_operation(
            mfg,
            &NewOperation {
                kind,
                name,
                settings: None,
            },
            99,
            &[],
        )
        .unwrap();
    if !members.is_empty() {
        d.set_operation_members(id, members, true).unwrap();
    }
    id
}

fn rect(d: &Document, x: f64) -> NodeId {
    d.create_rect(RectBounds::from_corners(
        Point::new(x, 10.0),
        Point::new(x + 20.0, 30.0),
    ))
}

fn own(d: &Document, op: NodeId, item: NodeId, text: &str) {
    let key = member_key_text(&[item]);
    assert!(
        d.write_operation_burns(op, &[(key, Some(text))], OWN_BURN_COMMIT_LABEL)
            .unwrap()
    );
}

/// A Cut with Stroke and an item with an own Path; a Score with Both; a Cut-out left unset with
/// an item with an own Stroke.
fn golden_document() -> Document {
    let d = Document::new(1);
    let mfg = laser(&d);
    let a = rect(&d, 0.0);
    let cut = op(&d, mfg, "cut", "Cut 1", &[vec![a]]);
    assert!(
        d.write_operation_options(cut, &map(json!({"burn": "stroke", "z_offset_mm": 0.0})))
            .unwrap()
    );
    own(&d, cut, a, "path");
    let b = rect(&d, 40.0);
    let score = op(&d, mfg, "score", "Score 1", &[vec![b]]);
    assert!(
        d.write_operation_options(score, &map(json!({"burn": "both", "z_offset_mm": 0.0})))
            .unwrap()
    );
    let c = rect(&d, 80.0);
    let cut_out = op(&d, mfg, "cut_out", "Cut-out 1", &[vec![c]]);
    own(&d, cut_out, c, "stroke");
    d
}

/// A bad operation value, a value of the wrong type, Burns on an Image, a bad own value.
fn damaged_document() -> Document {
    let d = Document::new(1);
    let mfg = laser(&d);
    for (n, (kind, options)) in [
        ("cut", json!({"burn": "outline"})),
        ("score", json!({"burn": 1})),
        ("image", json!({"burn": "path"})),
    ]
    .into_iter()
    .enumerate()
    {
        let id = op(&d, mfg, kind, &format!("Damaged {}", n + 1), &[]);
        assert!(d.write_operation_options(id, &map(options)).unwrap());
    }
    let item = rect(&d, 0.0);
    let cut = op(&d, mfg, "cut", "Damaged own", &[vec![item]]);
    own(&d, cut, item, "outline");
    d
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (file.name().unwrap().to_string(), content)
        })
        .collect()
}

#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
fn rezip(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        writer
            .start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn format_of(bytes: &[u8]) -> u64 {
    let json: Value = serde_json::from_slice(&members(bytes)["manifest.json"]).unwrap();
    json["format_version"].as_u64().unwrap()
}

/// Opens `bytes` without a step and saves them back with the same records.
fn open_unchanged(bytes: &[u8]) -> Document {
    let opened = unpack(2, bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let again = unpack(2, &pack(&opened, "0.1.0").unwrap()).unwrap();
    let ops = |d: &Document| d.operations(d.manufacturings()[0].id).unwrap();
    for (a, b) in ops(&opened).iter().zip(ops(&again)) {
        assert_eq!(a.options, b.options, "{}", a.name);
        assert_eq!(
            opened.operation_records(a.id, ItemRecord::Burn).unwrap(),
            again.operation_records(b.id, ItemRecord::Burn).unwrap()
        );
    }
    opened
}

#[test]
fn criterion_20_the_golden_reads_back_every_burn() {
    let bytes = read_or_write("laser_burn_v71.curvyo", || {
        pack(&golden_document(), "0.1.0").unwrap()
    });
    assert_eq!(format_of(&bytes), 71);
    let d = open_unchanged(&bytes);
    let ops = d.operations(d.manufacturings()[0].id).unwrap();
    let by_name = |name: &str| ops.iter().find(|o| o.name == name).unwrap();
    assert_eq!(by_name("Cut 1").options.as_ref().unwrap()["burn"], "stroke");
    assert_eq!(by_name("Score 1").options.as_ref().unwrap()["burn"], "both");
    assert!(
        by_name("Cut-out 1").options.is_none(),
        "unset writes nothing"
    );
    let cut = by_name("Cut 1");
    let records = d.operation_records(cut.id, ItemRecord::Burn).unwrap();
    assert_eq!(records.values().collect::<Vec<_>>(), [&json!("path")]);
    let cut_out = by_name("Cut-out 1");
    let records = d.operation_records(cut_out.id, ItemRecord::Burn).unwrap();
    assert_eq!(records.values().collect::<Vec<_>>(), [&json!("stroke")]);
}

#[test]
fn criterion_20_every_damaged_burn_is_kept_and_saved_back() {
    let bytes = read_or_write("laser_burn_damaged_v71.curvyo", || {
        pack(&damaged_document(), "0.1.0").unwrap()
    });
    let d = open_unchanged(&bytes);
    let ops = d.operations(d.manufacturings()[0].id).unwrap();
    let damaged = ops.iter().find(|o| o.name == "Damaged own").unwrap();
    let records = d.operation_records(damaged.id, ItemRecord::Burn).unwrap();
    assert_eq!(records.values().collect::<Vec<_>>(), [&json!("outline")]);
}

/// Criteria 3, 21: a file of 70 opens with no Burns and writes nothing on open; a file newer than
/// this build (71 when it was written, later formats followed) is refused.
#[test]
fn criteria_3_21_an_older_file_opens_unchanged_and_a_newer_one_is_refused() {
    const { assert!(CURRENT_FORMAT_VERSION >= 71) };
    let newer = CURRENT_FORMAT_VERSION + 1;
    let older = std::fs::read(fixture_path("generated_part_paint_v70.curvyo")).unwrap();
    let opened = unpack(2, &older).unwrap();
    assert_eq!(opened.own_step_count(), 0);
    let bytes = pack(&golden_document(), "0.1.0").unwrap();
    let mut files = members(&bytes);
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest["format_version"] = json!(newer);
    files.insert(
        "manifest.json".to_owned(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    assert!(matches!(
        unpack(2, &rezip(&files)),
        Err(OpenError::FormatTooNew { found, supported })
            if found == newer && supported == CURRENT_FORMAT_VERSION
    ));
}
