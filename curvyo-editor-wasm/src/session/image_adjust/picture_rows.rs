//! The picture rows of an Image operation and which one is open (`specs/cb8k-image-sharpen`
//! criteria 31, 33 to 35): the rows in Layers order, read from a laser page's leaves, and the open
//! row as session state, never saved and no history step.

use std::collections::HashMap;

use curvyo_document_core::{ManufacturingSnapshot, NodeId, ObjectSnapshot};
use curvyo_laser_core::operations::{
    KindRead, Leaf, LeafShape, LeafStatus, OperationKind, OperationList, cuts_last, leaf_status,
};

use crate::session::Session;
use crate::session::operations::index::{IndexedLeaf, LeafSource};
use crate::session::output::select_id;

/// One picture row: the picture whose registers it edits and the placement an opening selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::session) struct PictureRow {
    /// The picture: an image, an image clone, or the image a clone member or placed page draws.
    pub node: NodeId,
    /// What opening the row selects: the image, the clone, or the placed page that holds it.
    pub place: NodeId,
    /// Whether it is reached through a placed page (no Crop on the canvas, criterion 34).
    pub placed: bool,
}

/// The open picture row and the memory of the last one per operation.
#[derive(Debug, Default)]
pub(in crate::session) struct PictureRowsState {
    /// The open row and its operation.
    open: Option<(NodeId, PictureRow)>,
    /// The picture open last in each operation in this session (criterion 34, rule 2).
    last: HashMap<NodeId, PictureRow>,
    /// The selection's change count when a row last opened or folded by a press, so a later
    /// selection on the canvas is told from the row's own (Proposal P19).
    seen: u64,
}

/// The pictures of each Image operation of a laser page, in Operations-list order.
pub(in crate::session) type PagePictures = Vec<(NodeId, Vec<PictureRow>)>;

/// `rows` in Layers order: the page's own pictures top first, then each placed page's, top first
/// (the leaves come lower first).
fn layers_order(rows: Vec<PictureRow>) -> Vec<PictureRow> {
    let (placed, own): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| r.placed);
    let mut out: Vec<PictureRow> = own.into_iter().rev().collect();
    let mut groups: Vec<Vec<PictureRow>> = Vec::new();
    for row in placed {
        match groups.last_mut() {
            Some(group) if group[0].place == row.place => group.push(row),
            _ => groups.push(vec![row]),
        }
    }
    for group in groups {
        out.extend(group.into_iter().rev());
    }
    out
}

impl Session {
    /// The picture row of raster `leaf`, `None` for any other leaf or one whose picture has no
    /// adjustments to show.
    fn picture_row_of(&self, leaves: &[ObjectSnapshot], leaf: &IndexedLeaf) -> Option<PictureRow> {
        if leaf.shape != LeafShape::Image {
            return None;
        }
        let member = |clone: usize, at: usize| Some(leaves.get(clone)?.picture()?.get(at)?.id());
        let (place, placed, drawn) = match leaf.source {
            LeafSource::Own(at) => (leaves.get(at)?.id(), false, None),
            LeafSource::CloneMember { clone, member: at } => {
                (leaves.get(clone)?.id(), false, member(clone, at))
            }
            LeafSource::PlacedMember { placement, .. } => (placement, true, None),
            LeafSource::PlacedCloneMember {
                clone,
                member: at,
                placement,
            } => (placement, true, member(clone, at)),
            _ => return None,
        };
        // The leaf's own node edits (an image, an image clone); a member of a cloned group draws
        // its original's image, whose registers it shows.
        let node = [select_id(leaf), drawn]
            .into_iter()
            .flatten()
            .find(|&id| self.document.shown_adjustments(id).is_ok())?;
        Some(PictureRow {
            node,
            place,
            placed,
        })
    }

    /// The pictures of each Image operation of laser page `manufacturing` with its `leaves`, in
    /// Operations-list order; operations without a picture are left out.
    pub(in crate::session) fn page_pictures(
        &self,
        manufacturing: &ManufacturingSnapshot,
        leaves: &[IndexedLeaf],
    ) -> PagePictures {
        let operations = self
            .document
            .operations(manufacturing.id)
            .unwrap_or_default();
        let list = OperationList::new(&operations, cuts_last(manufacturing));
        let read = self.document_read();
        let mut rows: Vec<Vec<PictureRow>> = vec![Vec::new(); operations.len()];
        for leaf in leaves {
            let Some(row) = self.picture_row_of(&read.leaves, leaf) else {
                continue;
            };
            let status = leaf_status(
                &list,
                &Leaf {
                    chain: &leaf.chain,
                    hidden: leaf.hidden,
                    shape: leaf.shape,
                },
            );
            let LeafStatus::Assigned { assignment, .. } = status else {
                continue;
            };
            for at in assignment.operations {
                if let Some(op_rows) = rows.get_mut(at)
                    && !op_rows.contains(&row)
                {
                    op_rows.push(row);
                }
            }
        }
        operations
            .iter()
            .zip(rows)
            .filter(|(op, rows)| {
                !rows.is_empty()
                    && KindRead::of(op.kind.as_deref()).known() == Some(OperationKind::Image)
            })
            .map(|(op, rows)| (op.id, layers_order(rows)))
            .collect()
    }

    /// The picture rows of Image operation `op` of the active laser page; `None` for another
    /// operation or one without a picture (the Pictures part is absent, criterion 31).
    pub(in crate::session) fn picture_rows(&self, op: NodeId) -> Option<Vec<PictureRow>> {
        let manufacturing = self.active_manufacturing()?;
        self.active_operations()?;
        let leaves = self.output_leaves(&manufacturing);
        self.page_pictures(&manufacturing, &leaves)
            .into_iter()
            .find(|(id, _)| *id == op)
            .map(|(_, rows)| rows)
    }

    /// The row a selection opens: exactly one selected placement that holds one of `rows` (an
    /// image or a clone, or a placed page with that one picture).
    fn selected_row(&self, rows: &[PictureRow]) -> Option<PictureRow> {
        let [id] = self.selection.ids() else {
            return None;
        };
        let mut hits = rows.iter().filter(|r| r.place == *id);
        let first = *hits.next()?;
        hits.next().is_none().then_some(first)
    }

    /// The open picture row of the unfolded Image operation and that operation: the one a press
    /// opened, or the one a later selection on the canvas opened (criterion 34; the state is
    /// brought up to that selection on read, as no selection path tells the rows).
    pub(in crate::session) fn open_picture_row(&self) -> Option<(NodeId, PictureRow)> {
        let op = self.operations.unfolded()?;
        let rows = self.picture_rows(op)?;
        let mut state = self.image_adjust.rows.borrow_mut();
        let changes = self.selection.changes();
        if state.seen != changes {
            state.seen = changes;
            if let Some(row) = self
                .selected_row(&rows)
                .filter(|r| self.picture_readable(r.node))
            {
                state.open = Some((op, row));
                state.last.insert(op, row);
            }
        }
        state
            .open
            .filter(|(at, row)| *at == op && rows.contains(row))
    }

    /// Whether picture `id`'s bytes can be read: an unreadable picture's row does not open.
    pub(in crate::session) fn picture_readable(&self, id: NodeId) -> bool {
        self.picture_pixels(id).is_some()
    }

    /// Opens `row` of `op`: the session state, the memory, the pane's operation (criterion 35).
    pub(super) fn open_row(&mut self, op: NodeId, row: Option<PictureRow>) {
        let state = self.image_adjust.rows.get_mut();
        state.open = row.map(|r| (op, r));
        state.seen = self.selection.changes();
        if let Some(row) = row {
            state.last.insert(op, row);
            self.image_adjust.pane.operation = Some(op);
        }
    }

    /// The row that opens when Image row `op` unfolds (criterion 34): the selected picture of the
    /// operation, else the one open there last, else its only picture, else none.
    pub(in crate::session) fn open_picture_on_unfold(&mut self) {
        let Some(op) = self.operations.unfolded() else {
            self.image_adjust.rows.get_mut().open = None;
            return;
        };
        let rows = self.picture_rows(op).unwrap_or_default();
        let last = self.image_adjust.rows.get_mut().last.get(&op).copied();
        let row = self
            .selected_row(&rows)
            .or_else(|| last.filter(|r| rows.contains(r)))
            .or_else(|| (rows.len() == 1).then(|| rows[0]))
            .filter(|r| self.picture_readable(r.node));
        self.open_row(op, row);
    }

    /// A press on picture row `index` of the unfolded Image row `op` (criteria 33, 34): `open`
    /// opens it, selects its placement and folds the other; `!open` folds it when it is the open
    /// one, the selection kept. An unreadable picture's row only selects it. Session state, no
    /// step; whether anything changed.
    pub fn set_picture_row_open(&mut self, op: NodeId, index: usize, open: bool) -> bool {
        if self.operations.unfolded() != Some(op) {
            return false;
        }
        let Some(row) = self
            .picture_rows(op)
            .and_then(|rows| rows.get(index).copied())
        else {
            return false;
        };
        let is_open = self.open_picture_row() == Some((op, row));
        if !open {
            if is_open {
                self.open_row(op, None);
            }
            return is_open;
        }
        if self.selection.ids() != [row.place] {
            self.selection.set(&[row.place]);
        }
        if self.picture_readable(row.node) {
            self.open_row(op, Some(row));
        } else {
            self.image_adjust.rows.get_mut().seen = self.selection.changes();
        }
        true
    }
}
