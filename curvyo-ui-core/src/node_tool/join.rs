//! The Node tool's Join rules: which pairs of end nodes can be joined, the reason line when they
//! cannot, and the join itself (`0053` decision 7, `0055` criterion 5).

use curvyo_document_core::{Document, NodeId, PathSnapshot};

use super::NodeTool;

/// Why Join refuses the current node selection (`specs/0053-node-marquee-selection/adrs.md`
/// decision 7). The host turns the first two into the reason line of Join's tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinBlock {
    /// Not exactly two nodes are selected; the count.
    Count(usize),
    /// Two nodes are selected and `not_end` of them are not an end node of an open path (the
    /// first or last anchor of an open path).
    NotEndNodes {
        /// How many selected nodes are not an end node.
        not_end: usize,
        /// How many nodes are selected.
        of: usize,
    },
    /// Two end nodes, but the document refuses them for another reason (the two ends of a
    /// two-node path). No reason line.
    Other,
}

impl NodeTool {
    /// Whether Join would act on the current selection, and if not, why
    /// (`specs/0053-node-marquee-selection/adrs.md` decision 7): one function for the enabled
    /// state and the tooltip text. The end-node test reads `paths`; the final word is
    /// `document.check_join`, the rule `Document::join_endpoints` runs.
    ///
    /// # Errors
    /// The [`JoinBlock`] that names why Join is disabled.
    pub fn join_check(&self, document: &Document, paths: &[PathSnapshot]) -> Result<(), JoinBlock> {
        let pairs = self.selection.node_pairs();
        let Some((a, b)) = self.selection.join_pairs() else {
            return Err(JoinBlock::Count(pairs.len()));
        };
        let not_end = pairs
            .iter()
            .filter(|&&(path, anchor)| !is_open_end(paths, path, anchor))
            .count();
        if not_end > 0 {
            return Err(JoinBlock::NotEndNodes {
                not_end,
                of: pairs.len(),
            });
        }
        if document.check_join(a.0, a.1, b.0, b.1) {
            Ok(())
        } else {
            Err(JoinBlock::Other)
        }
    }

    /// Acceptance criteria 8-11: Join. A no-op (no commit) when the
    /// current selection does not qualify — [`NodeTool::join_check`]'s own
    /// condition, which `Document::join_endpoints` independently refuses
    /// on too. On success, selects only the merged node (criterion 11),
    /// so the maker can immediately continue working at the junction.
    ///
    /// Returns how many outlines moved into the surviving object besides the joined one (ends in
    /// two objects, `specs/0055-compound-path-node-editing` criterion 5 c: the notice counts
    /// them), or `None` when nothing was joined.
    pub fn join_selected(&mut self, document: &Document) -> Option<usize> {
        let (a, b) = self.selection.join_pairs()?;
        let moved_outlines = if a.0 == b.0 {
            0
        } else {
            document
                .path(b.0)
                .map_or(0, |other| other.subpaths().count() - 1)
        };
        let (path, anchor) = document.join_endpoints(a.0, a.1, b.0, b.1).ok()?;
        self.selection.select_single_node(path, anchor);
        Some(moved_outlines)
    }
}

/// Whether `anchor` is the first or last anchor of `path`'s outline in `paths`, and that
/// outline is open.
fn is_open_end(
    paths: &[PathSnapshot],
    path: NodeId,
    anchor: curvyo_document_core::AnchorId,
) -> bool {
    paths.iter().find(|p| p.id == path).is_some_and(|p| {
        p.subpaths().any(|outline| {
            !outline.closed
                && (outline.anchors.first().is_some_and(|a| a.id == anchor)
                    || outline.anchors.last().is_some_and(|a| a.id == anchor))
        })
    })
}
