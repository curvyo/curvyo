//! Format 105 (`specs/0176-performance-interaction` criterion 12, ADR s5nn Decision 6): the
//! placement register on Bézier and B-spline paths, its goldens `path_placement_v105.curvyo` (a
//! moved path and a moved compound path) and `path_placement_damaged_v105.curvyo` (a linear part
//! on a Bézier path), and older files opening with nothing written. `CURVYO_WRITE_FIXTURES=1`
//! rewrites the goldens.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use crate::container::{pack, unpack};
use crate::document::{CURRENT_FORMAT_VERSION, Document, OBJECTS_TREE};
use crate::error::OpenError;
use crate::paths::tree_id_of;
use crate::{AnchorId, Length, NewAnchor, NodeId, Point, StyleEdit, Vec2};

const GOLDEN: &str = "path_placement_v105.curvyo";
const DAMAGED: &str = "path_placement_damaged_v105.curvyo";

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

fn square(first: u64, x: f64) -> Vec<NewAnchor> {
    [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
        .iter()
        .zip(0..)
        .map(|(&(dx, dy), k)| {
            NewAnchor::corner(AnchorId::new(1, first + k), Point::new(x + dx, dy))
        })
        .collect()
}

/// A square and a compound path of two squares, each moved twice by dyadic offsets; `place`
/// moves them through the placement, else through every anchor (as before format 105).
fn moved_document(place: bool) -> Document {
    let d = Document::new(1);
    // Never two adjacent steps with one label: an older file shows those as one row.
    let width = StyleEdit::StrokeWidth(Length::from_mm(0.5));
    let path = d.create_path(&square(1, 0.0), true);
    d.edit_style(&[path], &width).unwrap();
    let first = d.create_path(&square(11, 30.0), true);
    d.edit_style(&[first], &width).unwrap();
    let second = d.create_path(&square(21, 50.0), true);
    let compound = d
        .replace_with_path(
            &[first, second],
            first,
            &[(square(31, 30.0), true), (square(41, 50.0), true)],
            "combine_paths",
        )
        .unwrap();
    for (k, offset) in [Vec2::new(2.5, -1.25), Vec2::new(-0.5, 4.0)]
        .into_iter()
        .enumerate()
    {
        if k > 0 {
            let wider = StyleEdit::StrokeWidth(Length::from_mm(0.75));
            d.edit_style(&[compound], &wider).unwrap();
        }
        if place {
            d.translate_objects(&[path, compound], offset).unwrap();
        } else {
            let moves: Vec<_> = [path, compound]
                .iter()
                .flat_map(|&id| {
                    d.path(id)
                        .unwrap()
                        .all_anchors()
                        .map(|a| (id, a.id, a.point.translated(offset)))
                        .collect::<Vec<_>>()
                })
                .collect();
            d.move_anchors(&moves).unwrap();
        }
    }
    d
}

/// One Bézier path whose placement holds a turn: damage.
fn damaged_file() -> Vec<u8> {
    let d = Document::new(1);
    let id = d.create_path(&square(1, 0.0), true);
    let meta = d
        .loro()
        .get_tree(OBJECTS_TREE)
        .get_meta(tree_id_of(id))
        .unwrap();
    crate::path_placement::write(&meta, crate::Affine::new(0.0, 1.0, -1.0, 0.0, 5.0, 5.0));
    d.loro().commit();
    pack(&d, "0.1.0").unwrap()
}

fn golden(name: &str, make: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture(name), make()).unwrap();
    }
    std::fs::read(fixture(name)).unwrap()
}

fn all_points(d: &Document) -> Vec<(NodeId, Vec<(f64, f64)>)> {
    d.object_ids()
        .into_iter()
        .map(|id| {
            let points = d
                .path(id)
                .unwrap()
                .all_anchors()
                .map(|a| (a.point.x, a.point.y))
                .collect();
            (id, points)
        })
        .collect()
}

#[test]
fn the_golden_reads_the_moved_paths_where_they_were_moved() {
    let bytes = golden(GOLDEN, || pack(&moved_document(true), "0.1.0").unwrap());
    assert_eq!(manifest_version(&bytes), 105);
    let document = unpack(2, &bytes).unwrap();
    assert_eq!(document.own_step_count(), 0, "opening writes nothing");
    assert_eq!(all_points(&document), all_points(&moved_document(false)));
    assert!(
        document.object_ids().iter().all(|&id| document
            .path(id)
            .unwrap()
            .spiro_transform
            .is_none()),
        "a Bézier placement is flattened into the read"
    );
}

#[test]
fn a_linear_part_on_a_bezier_placement_is_damage() {
    let bytes = golden(DAMAGED, damaged_file);
    assert!(matches!(unpack(2, &bytes), Err(OpenError::Damaged)));
}

/// Criteria 7 and 12: `document.json` of a document moved through placements equals the one of
/// the same moves written into every anchor.
#[test]
fn document_json_is_the_same_whichever_way_the_move_was_stored() {
    let placed = moved_document(true).export_json().unwrap();
    let anchored = moved_document(false).export_json().unwrap();
    assert_eq!(placed, anchored);
}

#[test]
fn a_file_saved_before_format_105_opens_with_nothing_written() {
    let bytes = std::fs::read(fixture("compound_v8.curvyo")).unwrap();
    let document = unpack(2, &bytes).unwrap();
    assert_eq!(document.own_step_count(), 0);
    let tree = document.loro().get_tree(OBJECTS_TREE);
    assert!(document.object_ids().iter().all(|&id| {
        tree.get_meta(tree_id_of(id))
            .unwrap()
            .get(crate::path_placement::KEY)
            .is_none()
    }));
}

#[test]
fn every_file_this_build_saves_is_at_least_105() {
    let plain = pack(&Document::new(1), "0.1.0").unwrap();
    assert_eq!(manifest_version(&plain), u64::from(CURRENT_FORMAT_VERSION));
    const { assert!(CURRENT_FORMAT_VERSION >= 105) };
}
