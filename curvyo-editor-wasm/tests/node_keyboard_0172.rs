//! Criterion 84: Tab, Enter, X, Y reach and place every node of a path of 20 nodes without a
//! pointer (`specs/0172-node-edit-overhaul`). The fields' own Tab and Enter are the frontend's;
//! the session's half is the key table and the typed commits.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack, unpack};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

fn key(session: &mut Session, key: &str) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        ..KeyInput::default()
    })
}

#[test]
fn twenty_nodes_are_reached_and_placed_by_keys_only() {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..20)
        .map(|k| NewAnchor::corner(AnchorId::new(1, k + 1), Point::new(10.0 + k as f64, 10.0)))
        .collect();
    let _ = document.create_path(&anchors, false);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    for k in 0..20_u64 {
        assert_eq!(
            key(&mut session, "Tab"),
            KeyOutcome::NodeStepped,
            "node {k}"
        );
        assert_eq!(key(&mut session, "Enter"), KeyOutcome::FocusPosition);
        let (x, y) = (100.0 + 7.0 * k as f64, 200.0 - 3.0 * k as f64);
        assert_eq!(session.node_position_set("x", &x.to_string()), "committed");
        assert_eq!(session.node_position_set("y", &y.to_string()), "committed");
    }
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    let path = document
        .object_ids()
        .into_iter()
        .find_map(|id| document.path(id))
        .unwrap();
    assert_eq!(path.anchors.len(), 20);
    for (k, anchor) in path.anchors.iter().enumerate() {
        let expected = Point::new(100.0 + 7.0 * k as f64, 200.0 - 3.0 * k as f64);
        assert!(
            (anchor.point.x - expected.x).abs() < 1e-9
                && (anchor.point.y - expected.y).abs() < 1e-9,
            "node {k}: {:?}",
            anchor.point
        );
    }
}
