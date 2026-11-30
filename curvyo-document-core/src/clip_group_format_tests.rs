//! Format 101 (`specs/0067-clipping` slices 1 and 2, ADR 0109 §1 and §2, `adrs.md` K2): the golden
//! `clip_group_v101.curvyo` reads back a shape clip, a text clip, a nested clip group and a clipped
//! picture, and its residue (a dangling id, a grandchild, a group as the clip, a clip on a layer)
//! as plain groups; `clip_group_damaged_v101.curvyo` (a `clip` on a leaf) is refused at open.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the goldens of the current format only. A unit-test module:
//! the residue and the damage are written with the raw tree, as a merge or a hand edit would.

use std::io::{Cursor, Read};
use std::path::PathBuf;

use crate::{
    Affine, Document, FontKind, FontRef, Length, NodeId, OpenError, Point, RectBounds,
    TextLayoutValues, pack, unpack,
};
use serde_json::Value;

const PEER: u64 = 7;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() && name.contains("_v101") {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn format_of(bytes: &[u8]) -> u64 {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut manifest = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest)
        .unwrap();
    let json: Value = serde_json::from_str(&manifest).unwrap();
    json["format_version"].as_u64().unwrap()
}

fn rect(d: &Document, x: f64, size: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(size),
        height: Length::from_mm(size),
    })
}

fn text(d: &Document, string: &str) -> NodeId {
    d.create_text(
        string,
        &FontRef {
            family: "Source Sans 3".to_owned(),
            style: "Bold".to_owned(),
            face_hash: "c".repeat(64),
            face_index: 0,
            kind: FontKind::Outline,
        },
        Length::from_mm(20.0),
        Affine::translation(crate::Vec2::new(0.0, 60.0)),
        &TextLayoutValues::DEFAULT,
    )
    .unwrap()
}

/// Writes `value` under `clip` on `group` with the raw tree, the way a merge or an old build
/// would leave it.
fn raw_clip(d: &Document, group: NodeId, value: loro::LoroValue) {
    let tree = d.loro().get_tree(crate::document::OBJECTS_TREE);
    let meta = tree.get_meta(crate::paths::tree_id_of(group)).unwrap();
    meta.insert("clip", value).unwrap();
    d.loro().commit();
}

fn id_text(id: NodeId) -> String {
    crate::history::encode_node(crate::paths::tree_id_of(id))
}

/// The clip groups and their residue, in this order: shape, text, nested (outer), dangling,
/// grandchild, group as the clip, layer.
#[allow(clippy::many_single_char_names)]
fn golden_document() -> Document {
    let d = Document::new(PEER);
    let content = rect(&d, 0.0, 100.0);
    let circle = rect(&d, 30.0, 40.0);
    d.set_clip(&[content, circle]).unwrap();
    let behind = rect(&d, 0.0, 100.0);
    let word = text(&d, "CURVYO");
    d.set_clip(&[behind, word]).unwrap();
    let (a, b, c) = (
        rect(&d, 200.0, 50.0),
        rect(&d, 210.0, 20.0),
        rect(&d, 205.0, 10.0),
    );
    let inner = d.set_clip(&[a, b]).unwrap();
    d.set_clip(&[inner, c]).unwrap();
    let (e, f) = (rect(&d, 300.0, 10.0), rect(&d, 320.0, 10.0));
    let dangling = d.group_objects(&[e, f]).unwrap();
    raw_clip(&d, dangling, "99:99".into());
    let (g, h, i) = (
        rect(&d, 400.0, 10.0),
        rect(&d, 420.0, 10.0),
        rect(&d, 440.0, 10.0),
    );
    let deep = d.group_objects(&[g, h]).unwrap();
    let outer = d.group_objects(&[deep, i]).unwrap();
    raw_clip(&d, outer, id_text(g).into());
    let (j, k, l) = (
        rect(&d, 500.0, 10.0),
        rect(&d, 520.0, 10.0),
        rect(&d, 540.0, 10.0),
    );
    let pair = d.group_objects(&[j, k]).unwrap();
    let holder = d.group_objects(&[l, pair]).unwrap();
    raw_clip(&d, holder, id_text(pair).into());
    // Slice 2 (criterion 35, one bump with slice 1 since both ship in one PR): a picture clipped
    // by a circle-like square and a ring of two squares.
    let picture = d
        .add_images(&[crate::NewImage {
            bytes: std::sync::Arc::from(&b"golden picture bytes"[..]),
            placement: crate::Affine::new(40.0, 0.0, 0.0, 20.0, 600.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let frame = rect(&d, 610.0, 10.0);
    d.set_clip(&[picture, frame]).unwrap();
    let layer = d.new_layer(None);
    raw_clip(&d, layer, id_text(content).into());
    d
}

#[test]
fn the_golden_reads_back_every_clip_group_and_residue_as_plain_groups() {
    let bytes = read_or_write("clip_group_v101.curvyo", || {
        pack(&golden_document(), "0.1.0").unwrap()
    });
    assert_eq!(format_of(&bytes), 101);
    let d = unpack(2, &bytes).unwrap();
    assert_eq!(d.own_step_count(), 0, "opening writes no step");
    let clips = d.clip_groups();
    assert_eq!(
        clips.len(),
        5,
        "shape, text, nested outer and inner, picture: {clips:?}"
    );
    let text_clip = clips
        .iter()
        .find(|(_, clip)| matches!(d.object(*clip), Some(crate::ObjectSnapshot::Text(_))))
        .expect("a text clip");
    assert!(d.is_clip_group(text_clip.0));
    let nested = clips
        .iter()
        .filter(|(group, _)| d.parent_group(*group).is_some_and(|p| d.is_clip_group(p)))
        .count();
    assert_eq!(nested, 1, "one clip group is the content of another");
    let again = unpack(2, &pack(&d, "0.1.0").unwrap()).unwrap();
    assert_eq!(again.clip_groups().len(), 5, "saves back unchanged");
    let pictures = clips
        .iter()
        .filter(|(group, _)| {
            d.leaves_of(*group)
                .iter()
                .any(|leaf| matches!(d.object(*leaf), Some(crate::ObjectSnapshot::Image(_))))
        })
        .count();
    assert_eq!(pictures, 1, "a clipped picture");
}

#[test]
fn the_damaged_golden_is_refused_at_open() {
    let bytes = read_or_write("clip_group_damaged_v101.curvyo", || {
        let d = Document::new(PEER);
        let a = rect(&d, 0.0, 10.0);
        raw_clip(&d, a, id_text(a).into());
        pack(&d, "0.1.0").unwrap()
    });
    assert!(matches!(unpack(2, &bytes), Err(OpenError::Damaged)));
}

#[test]
fn a_clip_that_is_not_an_id_string_is_refused_at_open() {
    let d = Document::new(PEER);
    let (a, b) = (rect(&d, 0.0, 10.0), rect(&d, 5.0, 10.0));
    let group = d.set_clip(&[a, b]).unwrap();
    raw_clip(&d, group, 5_i64.into());
    assert!(matches!(
        unpack(2, &pack(&d, "0.1.0").unwrap()),
        Err(OpenError::Damaged)
    ));
}
