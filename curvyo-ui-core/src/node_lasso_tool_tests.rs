//! The Node tool's lasso through the tool (`specs/0175-editing-basics/` criteria 23 to 25, 28):
//! Alt at the press on nothing arms it, the keys at the release combine it.

use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, PathSnapshot, Point, Tolerance};

use crate::Modifiers;
use crate::node_tool::{HitTolerances, NodeTool, PointerDownOutcome, PointerUpOutcome};

const TOLERANCES: HitTolerances = HitTolerances {
    point: Tolerance::from_mm(2.0),
    handle: Tolerance::from_mm(4.0),
    segment: Tolerance::from_mm(1.0),
    drag_threshold: Tolerance::from_mm(0.5),
};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// Five nodes on a row at x = 0, 20, 40, 60, 80.
fn row(document: &Document) -> (NodeId, Vec<PathSnapshot>) {
    let anchors: Vec<NewAnchor> = (0_u32..5)
        .map(|i| NewAnchor::corner(AnchorId::new(1, u64::from(i)), pt(20.0 * f64::from(i), 0.0)))
        .collect();
    let id = document.create_path(&anchors, false);
    (id, vec![document.path(id).unwrap()])
}

fn selected(tool: &NodeTool) -> Vec<AnchorId> {
    tool.selection()
        .node_pairs()
        .iter()
        .map(|&(_, a)| a)
        .collect()
}

fn ids(list: &[u64]) -> Vec<AnchorId> {
    list.iter().map(|&i| AnchorId::new(1, i)).collect()
}

/// Press with Alt on nothing at the lower left of nodes 2 and 3 (x 20 to 40), a loop around
/// them, release with `held`.
fn lasso_around_two_and_three(
    tool: &mut NodeTool,
    document: &Document,
    paths: &[PathSnapshot],
    held: Modifiers,
) -> PointerUpOutcome {
    let start = pt(10.0, -10.0);
    assert_eq!(
        tool.pointer_down_with_alt(paths, start, TOLERANCES, held.shift, true),
        PointerDownOutcome::Missed
    );
    for to in [
        pt(50.0, -10.0),
        pt(50.0, 10.0),
        pt(10.0, 10.0),
        pt(11.0, -9.0),
    ] {
        tool.pointer_moved(paths, to, held.shift, TOLERANCES.drag_threshold);
    }
    tool.pointer_up(document, pt(11.0, -9.0), held)
}

#[test]
fn replace_add_and_remove_combine_the_enclosed_nodes() {
    let document = Document::new(1);
    let (path, paths) = row(&document);
    let steps = document.own_step_count();
    let mut tool = NodeTool::new();

    tool.select_nodes(vec![
        (path, AnchorId::new(1, 0)),
        (path, AnchorId::new(1, 1)),
    ]);
    let outcome = lasso_around_two_and_three(&mut tool, &document, &paths, Modifiers::NONE);
    assert_eq!(outcome, PointerUpOutcome::NodesSelected);
    assert_eq!(selected(&tool), ids(&[1, 2]), "plain replaces");

    tool.select_nodes(vec![(path, AnchorId::new(1, 0))]);
    lasso_around_two_and_three(&mut tool, &document, &paths, Modifiers::new(true, false));
    assert_eq!(selected(&tool), ids(&[0, 1, 2]), "Shift adds");

    tool.select_nodes(vec![
        (path, AnchorId::new(1, 0)),
        (path, AnchorId::new(1, 1)),
        (path, AnchorId::new(1, 2)),
    ]);
    lasso_around_two_and_three(&mut tool, &document, &paths, Modifiers::new(false, true));
    assert_eq!(selected(&tool), ids(&[0]), "Ctrl removes exactly them");

    tool.select_nodes(vec![
        (path, AnchorId::new(1, 0)),
        (path, AnchorId::new(1, 1)),
    ]);
    lasso_around_two_and_three(&mut tool, &document, &paths, Modifiers::new(true, true));
    assert_eq!(selected(&tool), ids(&[0]), "Ctrl wins over Shift");

    tool.select_nodes(vec![
        (path, AnchorId::new(1, 0)),
        (path, AnchorId::new(1, 1)),
    ]);
    let alt_ctrl = Modifiers {
        shift: false,
        ctrl: true,
        alt: true,
    };
    lasso_around_two_and_three(&mut tool, &document, &paths, alt_ctrl);
    assert_eq!(
        selected(&tool),
        ids(&[0]),
        "Alt with Ctrl is a removing lasso"
    );
    assert_eq!(
        document.own_step_count(),
        steps,
        "a selection change writes nothing"
    );
}

#[test]
fn a_lasso_around_nothing_keeps_or_empties_the_selection() {
    let document = Document::new(1);
    let (path, paths) = row(&document);
    let mut tool = NodeTool::new();
    let empty_loop = |tool: &mut NodeTool, held: Modifiers| {
        tool.pointer_down_with_alt(&paths, pt(10.0, 20.0), TOLERANCES, held.shift, true);
        for to in [pt(30.0, 20.0), pt(30.0, 40.0), pt(10.0, 40.0)] {
            tool.pointer_moved(&paths, to, held.shift, TOLERANCES.drag_threshold);
        }
        tool.pointer_up(&document, pt(10.0, 40.0), held)
    };
    tool.select_nodes(vec![(path, AnchorId::new(1, 4))]);
    empty_loop(&mut tool, Modifiers::new(false, true));
    assert_eq!(selected(&tool), ids(&[4]), "Remove keeps it");
    empty_loop(&mut tool, Modifiers::new(true, false));
    assert_eq!(selected(&tool), ids(&[4]), "Add keeps it");
    empty_loop(&mut tool, Modifiers::NONE);
    assert!(selected(&tool).is_empty(), "Replace empties it");
}

#[test]
fn escape_keeps_the_selection_and_a_short_lasso_is_a_click_on_nothing() {
    let document = Document::new(1);
    let (path, paths) = row(&document);
    let mut tool = NodeTool::new();
    tool.select_nodes(vec![(path, AnchorId::new(1, 4))]);
    tool.pointer_down_with_alt(&paths, pt(10.0, -10.0), TOLERANCES, false, true);
    tool.pointer_moved(&paths, pt(50.0, 10.0), false, TOLERANCES.drag_threshold);
    assert!(tool.lasso().is_some_and(crate::NodeLasso::armed));
    assert!(tool.cancel_drag());
    assert!(tool.lasso().is_none());
    assert_eq!(
        selected(&tool),
        ids(&[4]),
        "the selection is as before the press"
    );
    assert_eq!(
        tool.pointer_up(&document, pt(50.0, 10.0), Modifiers::NONE),
        PointerUpOutcome::NoOp
    );

    tool.pointer_down_with_alt(&paths, pt(10.0, -10.0), TOLERANCES, false, true);
    tool.pointer_moved(&paths, pt(10.1, -10.1), false, TOLERANCES.drag_threshold);
    assert_eq!(
        tool.pointer_up(&document, pt(10.1, -10.1), Modifiers::NONE),
        PointerUpOutcome::NoOp
    );
    assert!(
        selected(&tool).is_empty(),
        "below the threshold it clears like a click"
    );
}

#[test]
fn alt_on_a_node_is_a_normal_press_and_alt_after_the_press_does_nothing() {
    let document = Document::new(1);
    let (path, paths) = row(&document);
    let mut tool = NodeTool::new();
    let outcome = tool.pointer_down_with_alt(&paths, pt(40.0, 0.0), TOLERANCES, false, true);
    assert_eq!(outcome, PointerDownOutcome::Node);
    assert!(tool.lasso().is_none());
    assert_eq!(
        tool.selection().node_pairs(),
        &[(path, AnchorId::new(1, 2))]
    );
    tool.pointer_up(&document, pt(40.0, 0.0), Modifiers::NONE);

    tool.pointer_down_with_alt(&paths, pt(10.0, -10.0), TOLERANCES, false, false);
    assert!(tool.lasso().is_none(), "no Alt at the press: a marquee");
    assert!(tool.marquee().is_some());
}
