//! Clean up on an SVG whose paths have duplicate nodes, the way a DXF or a trace converter leaves
//! them (`specs/0172-node-edit-overhaul` criterion 89). The golden is in
//! `tests/fixtures/node_edit/duplicates.clean_up.golden`; regenerate with
//! `UPDATE_GOLDEN=1 cargo test -p curvyo-editor-wasm clean_up_golden_0172`.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use std::fmt::Write as _;
use std::path::PathBuf;

use curvyo_document_core::{NodeKind, ObjectSnapshot, Point, unpack};
use curvyo_editor_wasm::Session;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/node_edit")
}

/// Every outline of every path as text, plus the closest consecutive pair of anchors.
fn outlines_of(session: &Session) -> (String, f64) {
    let document = unpack(99, &session.pack("0.1.0").unwrap()).unwrap();
    let mut text = String::new();
    let mut closest = f64::INFINITY;
    for (leaf, node) in document.read_nodes().iter().enumerate() {
        let NodeKind::Leaf(ObjectSnapshot::Path(path)) = &node.kind else {
            continue;
        };
        for (index, outline) in path.subpaths().enumerate() {
            writeln!(
                text,
                "node {leaf} outline {index} closed={} nodes={}",
                outline.closed,
                outline.anchors.len()
            )
            .unwrap();
            let count = outline.anchors.len();
            for (k, a) in outline.anchors.iter().enumerate() {
                writeln!(
                    text,
                    "  {:.6} {:.6} in {:.6} {:.6} out {:.6} {:.6}",
                    a.point.x,
                    a.point.y,
                    a.handle_in.x,
                    a.handle_in.y,
                    a.handle_out.x,
                    a.handle_out.y
                )
                .unwrap();
                if k + 1 < count || outline.closed {
                    let b: Point = outline.anchors[(k + 1) % count].point;
                    closest = closest.min(libm::hypot(a.point.x - b.x, a.point.y - b.y));
                }
            }
        }
    }
    (text, closest)
}

#[test]
fn clean_up_leaves_no_close_pair_and_matches_the_golden() {
    let bytes = std::fs::read(fixtures().join("duplicates.svg")).unwrap();
    let mut session = Session::new(7);
    let outcome = session.import_svg(&bytes, "duplicates.svg").unwrap();
    assert!(
        format!("{outcome:?}").starts_with("Imported"),
        "{outcome:?}"
    );
    let (before, closest_before) = outlines_of(&session);
    assert!(closest_before < 0.001, "the fixture has duplicates");

    assert!(session.clean_up_available());
    let steps = session.undo_len();
    let first = session.clean_up();
    assert!(first.changed);
    assert_eq!(session.undo_len(), steps + 1);
    let (after, closest) = outlines_of(&session);
    assert!(closest >= 0.001, "closest consecutive pair {closest}");
    assert_ne!(before, after);

    let second = session.clean_up();
    assert!(
        second.nothing && !second.changed,
        "a second Clean up changes nothing"
    );

    let golden = fixtures().join("duplicates.clean_up.golden");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &after).unwrap();
    }
    assert_eq!(after, std::fs::read_to_string(&golden).unwrap());
}
