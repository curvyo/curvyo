//! `Document::remove_small_paths` (`specs/0172-node-edit-overhaul` criteria 51, 52, 55): one
//! commit, undo restores everything, text carriers and tab/entry references follow their outline.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

use curvyo_document_core::{
    Affine, AnchorId, CarrierRef, Document, DocumentSize, FontKind, FontRef, ItemRecord, Length,
    NewAnchor, NewOperation, NewOutputPage, NodeId, ObjectSnapshot, OnPathValues, Point,
    SmallPathRemoval, SmallPathRemovalError, TextLayoutValues, member_key_text,
};
use serde_json::json;

fn id(n: u64) -> AnchorId {
    AnchorId::new(1, n)
}

fn square(first: u64, x: f64, size: f64) -> (Vec<NewAnchor>, bool) {
    let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    (
        corners
            .iter()
            .zip(first..)
            .map(|(&(cx, cy), n)| NewAnchor::corner(id(n), Point::new(x + cx, cy)))
            .collect(),
        true,
    )
}

fn simple(document: &Document, first: u64, x: f64, size: f64) -> NodeId {
    let (anchors, closed) = square(first, x, size);
    document.create_path(&anchors, closed)
}

/// A compound path of three squares (outlines 0, 1, 2) with ids 100.., 200.., 300...
fn compound(document: &Document) -> NodeId {
    let base = document.create_path(
        &[
            NewAnchor::corner(id(1), Point::new(900.0, 900.0)),
            NewAnchor::corner(id(2), Point::new(901.0, 900.0)),
        ],
        false,
    );
    document
        .replace_with_path(
            &[base],
            base,
            &[
                square(100, 0.0, 50.0),
                square(200, 10.0, 0.2),
                square(300, 30.0, 10.0),
            ],
            "combine_paths",
        )
        .unwrap()
}

fn undo_last(document: &Document) {
    let step = document.own_steps().last().unwrap().step;
    document.undo_step(step).unwrap();
}

fn outline_ids(document: &Document, path: NodeId) -> Vec<Vec<u64>> {
    document
        .path(path)
        .unwrap()
        .subpaths()
        .map(|o| o.anchors.iter().map(|a| a.id.as_u128() as u64).collect())
        .collect()
}

/// AC 51, 55: one outline of a compound goes in one step, the object stays compound with its
/// id, and one Undo brings the outline back.
#[test]
fn a_compound_path_loses_an_outline_and_undo_restores_it() {
    let document = Document::new(1);
    let path = compound(&document);
    let before = outline_ids(&document, path);
    let steps = document.own_steps().len();
    document
        .remove_small_paths(&SmallPathRemoval {
            objects: vec![],
            outlines: vec![(path, vec![1])],
        })
        .unwrap();
    assert_eq!(document.own_steps().len(), steps + 1);
    assert_eq!(
        document.own_steps().last().unwrap().label,
        "remove_small_paths"
    );
    assert_eq!(
        outline_ids(&document, path),
        vec![before[0].clone(), before[2].clone()]
    );
    undo_last(&document);
    assert_eq!(outline_ids(&document, path), before);
}

/// AC 51: the first outline can go; the next one takes its place.
#[test]
fn the_first_outline_can_go() {
    let document = Document::new(1);
    let path = compound(&document);
    let before = outline_ids(&document, path);
    document
        .remove_small_paths(&SmallPathRemoval {
            objects: vec![],
            outlines: vec![(path, vec![0, 2])],
        })
        .unwrap();
    assert_eq!(outline_ids(&document, path), vec![before[1].clone()]);
}

/// AC 52, 55: objects go whole, an emptied group goes with them, one step restores all in place.
#[test]
fn whole_objects_and_emptied_groups_go_in_one_step() {
    let document = Document::new(1);
    let a = simple(&document, 10, 0.0, 0.2);
    let b = simple(&document, 20, 5.0, 0.2);
    let keep = simple(&document, 30, 10.0, 20.0);
    let group = document.group_objects(&[a, b]).unwrap();
    let order = document.object_ids();
    let steps = document.own_steps().len();
    document
        .remove_small_paths(&SmallPathRemoval {
            objects: vec![a, b],
            outlines: vec![],
        })
        .unwrap();
    assert_eq!(document.own_steps().len(), steps + 1);
    assert!(document.path(a).is_none() && document.path(b).is_none());
    assert!(!document.contains_node(group), "the emptied group went");
    assert!(document.path(keep).is_some());
    undo_last(&document);
    assert_eq!(document.object_ids(), order);
    assert!(document.contains_node(group));
}

#[test]
fn a_refused_removal_writes_nothing() {
    let document = Document::new(1);
    let path = compound(&document);
    let other = simple(&document, 10, 0.0, 1.0);
    let steps = document.own_steps().len();
    let refuse = |removal: SmallPathRemoval| document.remove_small_paths(&removal).unwrap_err();
    assert_eq!(
        refuse(SmallPathRemoval {
            objects: vec![other],
            outlines: vec![(path, vec![3])]
        }),
        SmallPathRemovalError::BadOutline
    );
    assert_eq!(
        refuse(SmallPathRemoval {
            objects: vec![],
            outlines: vec![(path, vec![0, 1, 2])]
        }),
        SmallPathRemovalError::BadOutline,
        "no outline would stay"
    );
    assert_eq!(
        refuse(SmallPathRemoval {
            objects: vec![],
            outlines: vec![(other, vec![0])]
        }),
        SmallPathRemovalError::BadOutline,
        "a plain path is removed whole"
    );
    assert!(document.path(other).is_some());
    assert_eq!(document.own_steps().len(), steps);
}

fn text_on(document: &Document, carrier: NodeId, outline: u32) -> NodeId {
    let font = FontRef {
        family: "Source Sans 3".to_owned(),
        style: "Regular".to_owned(),
        face_hash: "c".repeat(64),
        face_index: 0,
        kind: FontKind::Outline,
    };
    let text = document
        .create_text(
            "On",
            &font,
            Length::from_mm(10.0),
            Affine::IDENTITY,
            &TextLayoutValues::DEFAULT,
        )
        .unwrap();
    document
        .put_text_on_path(
            text,
            CarrierRef {
                node: carrier,
                outline,
            },
            &OnPathValues::at(Length::from_mm(0.0)),
            false,
        )
        .unwrap();
    text
}

fn carried_outline(document: &Document, text: NodeId) -> u32 {
    match document.read_objects().get(text) {
        Some(ObjectSnapshot::Text(t)) => t.on_path.as_ref().unwrap().carrier.outline,
        other => panic!("not a text: {other:?}"),
    }
}

/// AC 55: a text on outline 2 follows it to outline 1 when outline 1 is dropped; undo restores.
#[test]
fn a_text_on_a_later_outline_follows_it() {
    let document = Document::new(1);
    let path = compound(&document);
    let text = text_on(&document, path, 2);
    document
        .remove_small_paths(&SmallPathRemoval {
            objects: vec![],
            outlines: vec![(path, vec![1])],
        })
        .unwrap();
    assert_eq!(carried_outline(&document, text), 1);
    undo_last(&document);
    assert_eq!(carried_outline(&document, text), 2);
}

/// AC 55: the own tabs and entries of an operation that name outlines follow them; a reference to
/// the dropped outline is removed; undo restores the registers.
#[test]
fn tab_and_entry_references_follow_their_outline() {
    let document = Document::new(1);
    let path = compound(&document);
    let page = document
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let manufacturing = document
        .pages()
        .into_iter()
        .find(|p| p.id == page.id)
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    let operation = document
        .add_operation(
            manufacturing,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![path]],
        )
        .unwrap();
    let key = member_key_text(&[path]);
    let map = |value: serde_json::Value| value.as_object().unwrap().clone();
    let tabs = map(json!({"1": [{"at": 100_000_000u64}], "2": [{"at": 300_000_000u64}]}));
    let entry = map(json!({"1": {"start": 5u64}, "2": {"start": 7u64}}));
    document
        .write_operation_records(
            operation,
            &[
                (ItemRecord::Tabs, key.clone(), Some(tabs.clone())),
                (ItemRecord::Entry, key.clone(), Some(entry.clone())),
            ],
            "records",
        )
        .unwrap();
    document
        .remove_small_paths(&SmallPathRemoval {
            objects: vec![],
            outlines: vec![(path, vec![1])],
        })
        .unwrap();
    let read = |family| {
        document.operation_records(operation, family).unwrap()[&key]
            .as_object()
            .unwrap()
            .clone()
    };
    assert_eq!(
        read(ItemRecord::Tabs),
        map(json!({"1": [{"at": 300_000_000u64}]}))
    );
    assert_eq!(read(ItemRecord::Entry), map(json!({"1": {"start": 7u64}})));
    undo_last(&document);
    assert_eq!(read(ItemRecord::Tabs), tabs);
    assert_eq!(read(ItemRecord::Entry), entry);
}
