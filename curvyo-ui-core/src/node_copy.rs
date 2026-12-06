//! The subpaths a node copy takes from the selected nodes (`specs/0175-editing-basics/`
//! criteria 29 to 32, ADR 0113 decision 5): a pure value of positions, handles as offsets and
//! kinds, with no ids, so a paste mints fresh ones.
//!
//! A run of neighbouring selected nodes of one outline becomes one open subpath in path order. On
//! a closed outline the closing segment joins its last and first node, so a run may wrap around;
//! every node of a closed outline selected gives a closed subpath. A selected node with no
//! selected neighbour is counted, not copied. Only Bézier paths without a width profile take
//! part; the nodes of any other path are skipped and reported.

use curvyo_document_core::{
    AnchorId, AnchorKind, AnchorSnapshot, NewAnchor, NodeId, PathSnapshot, Point, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One copied node: its anchor position in document millimetres, both handles as offsets (a
/// retracted handle stays retracted) and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CopiedNode {
    /// The anchor position.
    pub point: Point,
    /// The handle toward the previous node, relative to `point`.
    pub handle_in: Vec2,
    /// The handle toward the next node, relative to `point`.
    pub handle_out: Vec2,
    /// Corner, Symmetric, Asymmetric or Smooth.
    pub kind: AnchorKind,
}

impl CopiedNode {
    fn of(anchor: &AnchorSnapshot) -> Self {
        Self {
            point: anchor.point,
            handle_in: anchor.handle_in,
            handle_out: anchor.handle_out,
            kind: anchor.kind,
        }
    }
}

/// The copied subpaths, each its nodes in path order and whether it is closed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeCopy {
    /// One entry per subpath, in the order of the paths and outlines they came from.
    pub subpaths: Vec<(Vec<CopiedNode>, bool)>,
}

impl NodeCopy {
    /// How many nodes the copy holds.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.subpaths.iter().map(|(nodes, _)| nodes.len()).sum()
    }

    /// The subpaths as new outlines with fresh anchor ids from `mint`, ready for the document.
    pub fn outlines(&self, mut mint: impl FnMut() -> AnchorId) -> Vec<(Vec<NewAnchor>, bool)> {
        self.subpaths
            .iter()
            .map(|(nodes, closed)| {
                let anchors = nodes
                    .iter()
                    .map(|node| NewAnchor {
                        id: mint(),
                        point: node.point,
                        handle_in: node.handle_in,
                        handle_out: node.handle_out,
                        kind: node.kind,
                    })
                    .collect();
                (anchors, *closed)
            })
            .collect()
    }
}

/// What a node copy took and what it left out, for the notices.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeCopyTake {
    /// The runs; empty when no run of two nodes exists.
    pub copy: NodeCopy,
    /// Selected nodes with no selected neighbour, not copied (criterion 31).
    pub single_nodes: usize,
    /// Whether selected nodes of a Spiro, B-spline or width-profile path were left out
    /// (ADR 0113 decision 5).
    pub unsupported: bool,
}

/// The node copy of the `selected` nodes of `paths`, paths in the order of `paths`, outlines in
/// storage order, runs in path order.
#[must_use]
pub fn take_node_copy(paths: &[PathSnapshot], selected: &[(NodeId, AnchorId)]) -> NodeCopyTake {
    let mut take = NodeCopyTake {
        copy: NodeCopy {
            subpaths: Vec::new(),
        },
        single_nodes: 0,
        unsupported: false,
    };
    let chosen_pairs: HashSet<(NodeId, AnchorId)> = selected.iter().copied().collect();
    for path in paths {
        let flags = |anchors: &[AnchorSnapshot]| -> Vec<bool> {
            anchors
                .iter()
                .map(|a| chosen_pairs.contains(&(path.id, a.id)))
                .collect()
        };
        if !path.curve_kind.is_bezier() || !path.width_points.is_empty() {
            take.unsupported |= path
                .subpaths()
                .any(|outline| flags(outline.anchors).contains(&true));
            continue;
        }
        for outline in path.subpaths() {
            let chosen = flags(outline.anchors);
            if chosen.contains(&true) {
                take_outline(&mut take, outline.anchors, &chosen, outline.closed);
            }
        }
    }
    take
}

/// Adds the runs of one outline. `chosen[i]` says whether anchor `i` is selected.
fn take_outline(
    take: &mut NodeCopyTake,
    anchors: &[AnchorSnapshot],
    chosen: &[bool],
    closed: bool,
) {
    let count = anchors.len();
    if closed && count >= 2 && chosen.iter().all(|&c| c) {
        take.copy
            .subpaths
            .push((anchors.iter().map(CopiedNode::of).collect(), true));
        return;
    }
    // Runs of consecutive selected indices, in index order.
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for (index, _) in chosen.iter().enumerate().filter(|&(_, &c)| c) {
        match runs.last_mut() {
            Some(run) if run.last() == Some(&(index - 1)) => run.push(index),
            _ => runs.push(vec![index]),
        }
    }
    // On a closed outline the closing segment joins the last run to the first one.
    if closed
        && runs.len() > 1
        && runs.first().is_some_and(|run| run[0] == 0)
        && runs
            .last()
            .is_some_and(|run| run.last() == Some(&(count - 1)))
    {
        let first = runs.remove(0);
        if let Some(last) = runs.last_mut() {
            last.extend(first);
        }
    }
    for run in runs {
        if run.len() >= 2 {
            let nodes = run.iter().map(|&i| CopiedNode::of(&anchors[i])).collect();
            take.copy.subpaths.push((nodes, false));
        } else {
            take.single_nodes += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorKind, Document};

    use super::*;

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn make(document: &Document, tag: u64, points: &[(f64, f64)], closed: bool) -> PathSnapshot {
        let anchors: Vec<NewAnchor> = points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(tag, i as u64), pt(x, y)))
            .collect();
        let id = document.create_path(&anchors, closed);
        document.path(id).unwrap()
    }

    /// The nodes at these positions of `path`, counted over all its outlines.
    fn pick(path: &PathSnapshot, indices: &[usize]) -> Vec<(NodeId, AnchorId)> {
        let all: Vec<AnchorId> = path.all_anchors().map(|a| a.id).collect();
        indices.iter().map(|&i| (path.id, all[i])).collect()
    }

    fn xs(take: &NodeCopyTake) -> Vec<(Vec<f64>, bool)> {
        take.copy
            .subpaths
            .iter()
            .map(|(nodes, closed)| (nodes.iter().map(|n| n.point.x).collect(), *closed))
            .collect()
    }

    const SQUARE: [(f64, f64); 5] = [
        (0.0, 0.0),
        (10.0, 0.0),
        (20.0, 0.0),
        (30.0, 0.0),
        (40.0, 0.0),
    ];

    #[test]
    fn a_run_of_neighbours_is_one_open_subpath_in_path_order() {
        let document = Document::new(1);
        let path = make(&document, 1, &SQUARE, false);
        // Selected in a different order than the path's.
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[3, 1, 2]));
        assert_eq!(xs(&take), vec![(vec![10.0, 20.0, 30.0], false)]);
        assert_eq!(take.single_nodes, 0);
    }

    #[test]
    fn separate_runs_are_separate_subpaths_and_single_nodes_are_counted() {
        let document = Document::new(1);
        let path = make(&document, 1, &SQUARE, false);
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 3]));
        assert_eq!(xs(&take), vec![(vec![0.0, 10.0], false)]);
        assert_eq!(take.single_nodes, 1);
        let none = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 2, 4]));
        assert_eq!(none.copy.subpaths, vec![]);
        assert_eq!(none.single_nodes, 3);
    }

    #[test]
    fn all_nodes_of_a_closed_subpath_give_a_closed_subpath() {
        let document = Document::new(1);
        let path = make(
            &document,
            1,
            &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
            true,
        );
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2, 3]));
        assert_eq!(take.copy.subpaths.len(), 1);
        assert!(take.copy.subpaths[0].1, "the closed flag is copied");
        assert_eq!(take.copy.node_count(), 4);
    }

    #[test]
    fn all_but_one_of_a_closed_subpath_is_one_open_run_across_the_closing_segment() {
        let document = Document::new(1);
        let path = make(
            &document,
            1,
            &[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)],
            true,
        );
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 3]));
        // Nodes 3, 0, 1 are neighbours over the closing segment, in path order from node 3.
        assert_eq!(xs(&take), vec![(vec![30.0, 0.0, 10.0], false)]);
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2]));
        assert_eq!(xs(&take), vec![(vec![0.0, 10.0, 20.0], false)]);
    }

    #[test]
    fn handles_are_offsets_and_a_retracted_handle_stays_retracted() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor {
                    id: AnchorId::new(1, 0),
                    point: pt(100.0, 50.0),
                    handle_in: Vec2::ZERO,
                    handle_out: Vec2::new(5.0, -3.0),
                    kind: AnchorKind::Corner,
                },
                NewAnchor {
                    id: AnchorId::new(1, 1),
                    point: pt(120.0, 50.0),
                    handle_in: Vec2::new(-5.0, 3.0),
                    handle_out: Vec2::ZERO,
                    kind: AnchorKind::Symmetric,
                },
            ],
            false,
        );
        let path = document.path(id).unwrap();
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1]));
        let nodes = &take.copy.subpaths[0].0;
        assert_eq!(nodes[0].handle_in, Vec2::ZERO);
        assert_eq!(nodes[0].handle_out, Vec2::new(5.0, -3.0));
        assert_eq!(nodes[1].handle_out, Vec2::ZERO);
        assert_eq!(nodes[1].kind, AnchorKind::Symmetric);
    }

    #[test]
    fn a_compound_path_gives_runs_per_outline() {
        let document = Document::new(1);
        let id = document
            .create_outlines(
                &[
                    (
                        vec![
                            NewAnchor::corner(AnchorId::new(1, 0), pt(0.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 1), pt(10.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 2), pt(10.0, 10.0)),
                        ],
                        true,
                    ),
                    (
                        vec![
                            NewAnchor::corner(AnchorId::new(1, 3), pt(50.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 4), pt(60.0, 0.0)),
                        ],
                        false,
                    ),
                ],
                &curvyo_document_core::Style::default(),
            )
            .unwrap();
        let path = document.path(id).unwrap();
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2, 3, 4]));
        assert_eq!(
            xs(&take),
            vec![(vec![0.0, 10.0, 10.0], true), (vec![50.0, 60.0], false)]
        );
    }

    #[test]
    fn outlines_get_fresh_ids() {
        let document = Document::new(1);
        let path = make(&document, 1, &SQUARE, false);
        let take = take_node_copy(std::slice::from_ref(&path), &pick(&path, &[1, 2]));
        let mut next = 100;
        let outlines = take.copy.outlines(|| {
            next += 1;
            AnchorId::new(9, next)
        });
        assert_eq!(outlines.len(), 1);
        assert_eq!(outlines[0].0[0].id, AnchorId::new(9, 101));
        assert_eq!(outlines[0].0[1].point, pt(20.0, 0.0));
    }

    /// Compares the copy with the golden `tests/fixtures/editing_basics/node_copy_<name>.json`;
    /// `CURVYO_UPDATE_GOLDEN=1` rewrites it.
    fn golden(name: &str, take: &NodeCopyTake) {
        let path = format!(
            "{}/../tests/fixtures/editing_basics/node_copy_{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = serde_json::to_string_pretty(&take.copy).unwrap() + "\n";
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(&path, &text).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, want, "golden {name}");
        let back: NodeCopy = serde_json::from_str(&want).unwrap();
        assert_eq!(back, take.copy, "golden {name} reads back");
    }

    fn rounded_rectangle(document: &Document) -> PathSnapshot {
        let corner = |tag: u64, x: f64, y: f64, hin: (f64, f64), hout: (f64, f64)| NewAnchor {
            id: AnchorId::new(1, tag),
            point: pt(x, y),
            handle_in: Vec2::new(hin.0, hin.1),
            handle_out: Vec2::new(hout.0, hout.1),
            kind: AnchorKind::Corner,
        };
        let id = document.create_path(
            &[
                corner(0, 10.0, 20.0, (0.0, 0.0), (0.0, 0.0)),
                corner(1, 50.0, 20.0, (0.0, 0.0), (0.0, 0.0)),
                corner(2, 50.0, 40.0, (0.0, 0.0), (0.0, 0.0)),
                corner(3, 10.0, 40.0, (0.0, 0.0), (0.0, 0.0)),
            ],
            true,
        );
        document.path(id).unwrap()
    }

    #[test]
    fn golden_copy_of_a_closed_rectangle_path() {
        let document = Document::new(1);
        let path = rounded_rectangle(&document);
        golden(
            "closed_rectangle",
            &take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2, 3])),
        );
    }

    #[test]
    fn golden_copy_of_an_open_run() {
        let document = Document::new(1);
        let path = make(&document, 1, &SQUARE, false);
        golden(
            "open_run",
            &take_node_copy(std::slice::from_ref(&path), &pick(&path, &[1, 2, 3])),
        );
    }

    #[test]
    fn golden_copy_of_a_compound_with_two_subpaths() {
        let document = Document::new(1);
        let id = document
            .create_outlines(
                &[
                    (
                        vec![
                            NewAnchor::corner(AnchorId::new(1, 0), pt(0.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 1), pt(10.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 2), pt(10.0, 10.0)),
                        ],
                        true,
                    ),
                    (
                        vec![
                            NewAnchor::corner(AnchorId::new(1, 3), pt(50.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 4), pt(60.0, 0.0)),
                            NewAnchor::corner(AnchorId::new(1, 5), pt(60.0, 10.0)),
                        ],
                        false,
                    ),
                ],
                &curvyo_document_core::Style::default(),
            )
            .unwrap();
        let path = document.path(id).unwrap();
        golden(
            "compound",
            &take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2, 3, 4])),
        );
    }

    #[test]
    fn golden_copy_of_a_path_with_a_retracted_handle() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor {
                    id: AnchorId::new(1, 0),
                    point: pt(100.0, 50.0),
                    handle_in: Vec2::ZERO,
                    handle_out: Vec2::new(5.0, -3.0),
                    kind: AnchorKind::Corner,
                },
                NewAnchor {
                    id: AnchorId::new(1, 1),
                    point: pt(120.0, 50.0),
                    handle_in: Vec2::new(-5.0, 3.0),
                    handle_out: Vec2::ZERO,
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor::corner(AnchorId::new(1, 2), pt(140.0, 60.0)),
            ],
            false,
        );
        let path = document.path(id).unwrap();
        golden(
            "retracted_handle",
            &take_node_copy(std::slice::from_ref(&path), &pick(&path, &[0, 1, 2])),
        );
    }
}
