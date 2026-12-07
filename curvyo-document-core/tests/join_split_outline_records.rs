//! Join and Split of outlines of one compound path: the own tabs and entries of an operation
//! that name an outline still name the same outline afterwards (`0172` adrs N6).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{
    AnchorId, Document, DocumentSize, ItemRecord, NewAnchor, NewOperation, NewOutputPage, NodeId,
    Point, member_key_text,
};
use serde_json::json;

fn id(n: u64) -> AnchorId {
    AnchorId::new(1, n)
}

fn line(first: u64, y: f64) -> (Vec<NewAnchor>, bool) {
    (
        vec![
            NewAnchor::corner(id(first), Point::new(0.0, y)),
            NewAnchor::corner(id(first + 1), Point::new(10.0, y)),
            NewAnchor::corner(id(first + 2), Point::new(20.0, y)),
        ],
        false,
    )
}

/// A compound path of three open lines (outlines 0, 1, 2) with ids 100.., 200.., 300...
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
            &[line(100, 0.0), line(200, 5.0), line(300, 10.0)],
            "combine_paths",
        )
        .unwrap()
}

type Register = serde_json::Map<String, serde_json::Value>;

fn map(value: serde_json::Value) -> Register {
    let serde_json::Value::Object(map) = value else {
        panic!("not a map");
    };
    map
}

/// An operation on `path` carrying `tabs` and `entry` registers.
fn with_records<'a>(
    document: &'a Document,
    path: NodeId,
    tabs: &Register,
    entry: &Register,
) -> impl Fn(ItemRecord) -> Register + 'a {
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
    move |family| {
        document.operation_records(operation, family).unwrap()[&key]
            .as_object()
            .unwrap()
            .clone()
    }
}

/// Joining the end of outline 0 to the start of outline 1 merges them: a reference to either
/// names the merged outline, later outlines move down by one.
#[test]
fn join_moves_references_with_their_outline() {
    let document = Document::new(1);
    let path = compound(&document);
    let tabs = map(json!({"0": [1], "1": [2], "2": [3]}));
    let entry = map(json!({"1": {"start": 5u64}, "2": {"start": 7u64}}));
    let read = with_records(&document, path, &tabs, &entry);
    document
        .join_endpoints(path, id(102), path, id(200))
        .unwrap();
    // Outline 0 keeps its own reference over the one of the outline merged into it.
    assert_eq!(read(ItemRecord::Tabs), map(json!({"0": [1], "1": [3]})));
    assert_eq!(
        read(ItemRecord::Entry),
        map(json!({"0": {"start": 5u64}, "1": {"start": 7u64}}))
    );
}

/// Splitting outline 1 adds an outline after it: references to later outlines move up by one.
#[test]
fn split_moves_references_of_later_outlines() {
    let document = Document::new(1);
    let path = compound(&document);
    let tabs = map(json!({"0": [1], "1": [2], "2": [3]}));
    let entry = map(json!({"2": {"start": 7u64}}));
    let read = with_records(&document, path, &tabs, &entry);
    document.split_at_anchor(path, id(201), id(900)).unwrap();
    assert_eq!(
        read(ItemRecord::Tabs),
        map(json!({"0": [1], "1": [2], "3": [3]}))
    );
    assert_eq!(read(ItemRecord::Entry), map(json!({"3": {"start": 7u64}})));
}
