//! Format 104 (`specs/0180-dash-corners` criterion 18, `adrs.md` decisions 4 and 5): the style key
//! `stroke_dash_fit`, its golden `dash_fit_v104.curvyo` (one stroke ON by absence, one OFF, one with
//! a damaged value) and older files reading ON. `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

use std::path::PathBuf;

use loro::LoroValue;

use crate::container::{pack, unpack};
use crate::document::{CURRENT_FORMAT_VERSION, Document, OBJECTS_TREE};
use crate::path_model::NodeId;
use crate::paths::tree_id_of;
use crate::style_codec::KEY_STROKE_DASH_FIT;
use crate::{DashPattern, Length, Point, RectBounds, StyleEdit};

const GOLDEN: &str = "dash_fit_v104.curvyo";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn manifest_version(bytes: &[u8]) -> u64 {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

fn stored(document: &Document, id: NodeId) -> Option<LoroValue> {
    let tree = document.loro().get_tree(OBJECTS_TREE);
    let meta = tree.get_meta(tree_id_of(id)).unwrap();
    meta.get(KEY_STROKE_DASH_FIT)
        .map(|value| value.get_deep_value())
}

fn fits(document: &Document) -> Vec<bool> {
    document
        .object_ids()
        .into_iter()
        .map(|id| document.object(id).unwrap().style().stroke.dash_fit)
        .collect()
}

/// Three dashed rectangles: the fit ON by absence, OFF, and a damaged value. Made so that no two
/// steps in a row carry the same label (the history list of `0020` criterion 36).
fn golden_document() -> Document {
    let document = Document::new(1);
    let dash = || StyleEdit::StrokeDash(DashPattern::new(vec![6.0, 4.0]).unwrap());
    let rect = |x: f64| {
        document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(10.0),
        })
    };
    let on = rect(0.0);
    document.edit_style(&[on], &dash()).unwrap();
    let off = rect(20.0);
    document.edit_style(&[off], &dash()).unwrap();
    let damaged = rect(40.0);
    let tree = document.loro().get_tree(OBJECTS_TREE);
    let meta = tree.get_meta(tree_id_of(damaged)).unwrap();
    meta.insert(crate::style_codec::KEY_STROKE_DASH, vec![6.0, 4.0])
        .unwrap();
    meta.insert(KEY_STROKE_DASH_FIT, "yes").unwrap();
    document.loro().commit();
    document
        .edit_style(&[off], &StyleEdit::StrokeDashFit(false))
        .unwrap();
    document
}

fn golden() -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture(GOLDEN), pack(&golden_document(), "0.1.0").unwrap()).unwrap();
    }
    std::fs::read(fixture(GOLDEN)).unwrap()
}

#[test]
fn the_golden_reads_on_by_absence_off_and_a_damaged_value_as_on() {
    let bytes = golden();
    assert_eq!(manifest_version(&bytes), 104);
    let document = unpack(2, &bytes).unwrap();
    assert_eq!(fits(&document), [true, false, true]);
    assert_eq!(document.own_step_count(), 0, "opening writes nothing");
    let ids = document.object_ids();
    assert_eq!(stored(&document, ids[0]), None, "ON is never written");
    assert_eq!(stored(&document, ids[1]), Some(LoroValue::Bool(false)));
    assert_eq!(
        stored(&document, ids[2]),
        Some(LoroValue::String("yes".into())),
        "a damaged value is left as it is"
    );
    let again = unpack(3, &pack(&document, "0.1.0").unwrap()).unwrap();
    assert_eq!(fits(&again), [true, false, true], "saved back unchanged");
}

#[test]
fn turning_the_fit_on_again_removes_the_key() {
    let document = golden_document();
    let off = document.object_ids()[1];
    document
        .edit_style(&[off], &StyleEdit::StrokeDashFit(true))
        .unwrap();
    assert_eq!(stored(&document, off), None);
    assert!(document.object(off).unwrap().style().stroke.dash_fit);
}

#[test]
fn an_older_file_reads_every_dashed_stroke_on() {
    let bytes = std::fs::read(fixture("dash_v9.curvyo")).unwrap();
    let document = unpack(2, &bytes).unwrap();
    assert!(fits(&document).iter().all(|&on| on));
    assert_eq!(document.own_step_count(), 0);
}

#[test]
fn every_file_this_build_saves_is_at_least_104() {
    let plain = pack(&Document::new(1), "0.1.0").unwrap();
    assert_eq!(manifest_version(&plain), u64::from(CURRENT_FORMAT_VERSION));
    const { assert!(CURRENT_FORMAT_VERSION >= 104) };
}
