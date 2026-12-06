//! The node Tab and Shift+Tab select next (`specs/0172-node-edit-overhaul` criterion 83, ADR note
//! N12): the node the walk goes to, in the stored order of the path of the active node.

use curvyo_document_core::{AnchorId, NodeId, PathSnapshot};

/// Where one Tab press goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabStep {
    /// Select this node; `number` of `of` in its outline (1-based), `wrapped` when a closed
    /// outline went round.
    Selected {
        /// The path of the node.
        path: NodeId,
        /// The node.
        anchor: AnchorId,
        /// Its place in the outline, from 1.
        number: usize,
        /// The nodes of the outline.
        of: usize,
        /// The walk went from the last node to the first or the other way round.
        wrapped: bool,
    },
    /// An open outline ends here: nothing changes, the key is consumed.
    End {
        /// The place of the node the walk stopped at, from 1.
        number: usize,
        /// The nodes of the outline.
        of: usize,
    },
    /// Nothing to walk: no path in the editing set has a node.
    Nothing,
}

/// The step of Tab (`forward`) or Shift+Tab over the editing set `paths` (document order) with
/// `selected` nodes and the `active` one. With no selected node Tab goes to the first node of the
/// first path and Shift+Tab to the last node of the last path; otherwise the walk starts at the
/// active node, or at the selected node with the lowest stored index when none is active.
#[must_use]
pub fn tab_step(
    paths: &[PathSnapshot],
    selected: &[(NodeId, AnchorId)],
    active: Option<(NodeId, AnchorId)>,
    forward: bool,
) -> TabStep {
    let current = active
        .filter(|pair| selected.contains(pair))
        .and_then(|pair| locate(paths, pair))
        .or_else(|| lowest_selected(paths, selected));
    let Some(from) = current else {
        return first_or_last(paths, forward);
    };
    let (path, ring) = (&paths[from.path_index], from.outline);
    let nodes = path.subpaths().nth(ring).map_or(&[][..], |o| o.anchors);
    let closed = path.subpaths().nth(ring).is_some_and(|o| o.closed);
    let last = nodes.len() - 1;
    let (index, wrapped) = match (forward, from.index) {
        (true, i) if i < last => (i + 1, false),
        (true, _) if closed => (0, true),
        (false, i) if i > 0 => (i - 1, false),
        (false, _) if closed => (last, true),
        _ => {
            return TabStep::End {
                number: from.index + 1,
                of: nodes.len(),
            };
        }
    };
    TabStep::Selected {
        path: path.id,
        anchor: nodes[index].id,
        number: index + 1,
        of: nodes.len(),
        wrapped,
    }
}

/// Where a node sits in the editing set.
struct Place {
    path_index: usize,
    outline: usize,
    index: usize,
}

fn locate(paths: &[PathSnapshot], (path, anchor): (NodeId, AnchorId)) -> Option<Place> {
    let path_index = paths.iter().position(|p| p.id == path)?;
    paths[path_index]
        .subpaths()
        .enumerate()
        .find_map(|(outline, o)| {
            o.anchors
                .iter()
                .position(|a| a.id == anchor)
                .map(|index| Place {
                    path_index,
                    outline,
                    index,
                })
        })
}

/// The selected node that comes first in the stored order (paths in document order, outlines
/// and anchors as stored).
fn lowest_selected(paths: &[PathSnapshot], selected: &[(NodeId, AnchorId)]) -> Option<Place> {
    selected
        .iter()
        .filter_map(|&pair| locate(paths, pair))
        .min_by_key(|p| (p.path_index, p.outline, p.index))
}

fn first_or_last(paths: &[PathSnapshot], forward: bool) -> TabStep {
    let has_nodes = |path: &&PathSnapshot| path.subpaths().any(|o| !o.anchors.is_empty());
    let path = if forward {
        paths.iter().find(has_nodes)
    } else {
        paths.iter().rev().find(has_nodes)
    };
    let Some(path) = path else {
        return TabStep::Nothing;
    };
    let all: Vec<_> = path.subpaths().filter(|o| !o.anchors.is_empty()).collect();
    let outline = if forward { all.first() } else { all.last() };
    let Some(outline) = outline else {
        return TabStep::Nothing;
    };
    let (index, number) = if forward {
        (0, 1)
    } else {
        (outline.anchors.len() - 1, outline.anchors.len())
    };
    TabStep::Selected {
        path: path.id,
        anchor: outline.anchors[index].id,
        number,
        of: outline.anchors.len(),
        wrapped: false,
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::needless_range_loop)]
mod tests {
    use curvyo_document_core::{Document, NewAnchor, Point};

    use super::*;

    fn make(
        document: &Document,
        first: u64,
        count: u64,
        closed: bool,
    ) -> (PathSnapshot, Vec<AnchorId>) {
        let ids: Vec<AnchorId> = (0..count).map(|k| AnchorId::new(1, first + k)).collect();
        let anchors: Vec<NewAnchor> = ids
            .iter()
            .enumerate()
            .map(|(k, &id)| NewAnchor::corner(id, Point::new(k as f64, first as f64)))
            .collect();
        let path = document.create_path(&anchors, closed);
        (document.path(path).unwrap(), ids)
    }

    fn selected(step: TabStep) -> (AnchorId, usize, bool) {
        match step {
            TabStep::Selected {
                anchor,
                number,
                wrapped,
                ..
            } => (anchor, number, wrapped),
            other => panic!("selected expected, got {other:?}"),
        }
    }

    /// Criterion 83: stored order on a 20-node path, forward and back.
    #[test]
    fn tab_walks_the_stored_order_of_a_path_of_twenty() {
        let document = Document::new(1);
        let (path, ids) = make(&document, 100, 20, false);
        let paths = [path.clone()];
        let mut at = (path.id, ids[0]);
        for k in 1..20 {
            let step = tab_step(&paths, &[at], Some(at), true);
            let (anchor, number, wrapped) = selected(step);
            assert_eq!((anchor, number, wrapped), (ids[k], k + 1, false));
            at = (path.id, anchor);
        }
        for k in (0..19).rev() {
            let (anchor, number, _) = selected(tab_step(&paths, &[at], Some(at), false));
            assert_eq!((anchor, number), (ids[k], k + 1));
            at = (path.id, anchor);
        }
    }

    /// Criterion 83: a closed path wraps, an open one stops at both ends and says "end".
    #[test]
    fn closed_wraps_open_stops() {
        let document = Document::new(1);
        let (closed, cids) = make(&document, 100, 5, true);
        let last = (closed.id, cids[4]);
        let (anchor, number, wrapped) = selected(tab_step(
            std::slice::from_ref(&closed),
            &[last],
            Some(last),
            true,
        ));
        assert_eq!((anchor, number, wrapped), (cids[0], 1, true));
        let first = (closed.id, cids[0]);
        let (anchor, number, wrapped) = selected(tab_step(&[closed], &[first], Some(first), false));
        assert_eq!((anchor, number, wrapped), (cids[4], 5, true));

        let (open, oids) = make(&document, 200, 5, false);
        let end = (open.id, oids[4]);
        assert_eq!(
            tab_step(std::slice::from_ref(&open), &[end], Some(end), true),
            TabStep::End { number: 5, of: 5 }
        );
        let start = (open.id, oids[0]);
        assert_eq!(
            tab_step(&[open], &[start], Some(start), false),
            TabStep::End { number: 1, of: 5 }
        );
    }

    /// Criterion 83: never another path; nothing selected gives the first of the first path and
    /// the last of the last path; nothing editable gives nothing.
    #[test]
    fn it_stays_on_its_path_and_starts_at_the_ends_with_no_selection() {
        let document = Document::new(1);
        let (a, aids) = make(&document, 100, 3, false);
        let (b, bids) = make(&document, 200, 4, false);
        let paths = [a.clone(), b.clone()];
        let at = (a.id, aids[2]);
        assert!(matches!(
            tab_step(&paths, &[at], Some(at), true),
            TabStep::End { .. }
        ));
        let (anchor, number, _) = selected(tab_step(&paths, &[], None, true));
        assert_eq!((anchor, number), (aids[0], 1));
        let step = tab_step(&paths, &[], None, false);
        assert_eq!(selected(step), (bids[3], 4, false));
        assert_eq!(tab_step(&[], &[], None, true), TabStep::Nothing);
    }

    /// Criterion 83: after a marquee the walk starts at the lowest stored index, even when the
    /// active node is not set.
    #[test]
    fn a_marquee_starts_at_the_lowest_stored_index() {
        let document = Document::new(1);
        let (a, ids) = make(&document, 100, 10, false);
        let marquee = [(a.id, ids[7]), (a.id, ids[3]), (a.id, ids[5])];
        let (anchor, number, _) =
            selected(tab_step(std::slice::from_ref(&a), &marquee, None, true));
        assert_eq!((anchor, number), (ids[4], 5));
        let (anchor, _, _) = selected(tab_step(&[a], &marquee, None, false));
        assert_eq!(anchor, ids[2]);
    }
}
