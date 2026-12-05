//! What is drawn over the looked artwork of the output page (`specs/0101` ux-notes 13.3, 13.4):
//! the hatch of the Engrave kinds and the symbol chips, ink for a kind that runs an item, muted
//! for one that holds it without running it.

use std::collections::HashMap;

use curvyo_document_core::{NodeId, ObjectSnapshot, Point, ViewTransform};
use curvyo_render_core::{
    CONTEXT_DIM, ChipItem, DrawList, Glyph, chips_list, chips_list_marked, hatch_list,
    object_polygons, pill_cells, stroke_hatch_list,
};

use super::super::Session;
use super::grid_look::GridLooks;
use super::look::{Dimming, KindLook, LeafLook, LookTable, hatched};
use super::look_burn::{StrokeShapes, burn_parts, centre};

/// What the chip overlay of a frame needs: the items, the looks, the chips in drawing order of the
/// items inside and the ones outside an entered group.
pub(super) struct ChipRows<'a> {
    objects: &'a [ObjectSnapshot],
    grids: &'a GridLooks,
    pub(super) table: &'a LookTable,
    chips: Vec<(bool, NodeId, ChipItem)>,
    outside: Vec<(bool, ChipItem)>,
    pub(super) operations_view: bool,
}

impl<'a> ChipRows<'a> {
    /// No chips yet for the frame of `objects`.
    pub(super) const fn new(
        objects: &'a [ObjectSnapshot],
        grids: &'a GridLooks,
        table: &'a LookTable,
        operations_view: bool,
    ) -> Self {
        Self {
            objects,
            grids,
            table,
            chips: Vec::new(),
            outside: Vec::new(),
            operations_view,
        }
    }

    /// Adds the pill of item `id`: drawing order is selected items first, then the rest top first
    /// (ux-notes 13.4); an item outside an entered group goes to the dimmed ones.
    pub(super) fn add(&mut self, id: NodeId, chip: ChipItem, selected: bool, dimming: &Dimming) {
        if dimming.outside(id) {
            self.outside.push((false, chip));
        } else {
            self.chips.push((selected, id, chip));
        }
    }
}

/// `list` with every colour at [`CONTEXT_DIM`] of its alpha: what lies outside an entered group.
fn dimmed_list(mut list: DrawList) -> DrawList {
    for vertex in &mut list.triangles {
        // invariant: the product of a byte and a fraction in 0..=1 is a byte.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha = (f64::from(vertex.color.a) * CONTEXT_DIM).round() as u8;
        vertex.color.a = alpha;
    }
    list
}

/// The hatch of `object` (of the item `id`) when one of its looks is hatched, dimmed when the
/// item is outside the entered group: the areas it burns there (`specs/0166` criterion 17), its
/// path's at 45 degrees and its stroke's at 135 degrees, each once (UX notes 4, B8).
pub(super) fn hatch_overlay(
    object: &ObjectSnapshot,
    id: NodeId,
    looks: &[KindLook],
    (view, strokes): (ViewTransform, &StrokeShapes<'_>),
    dimming: &Dimming,
) -> Option<DrawList> {
    let mut path = None;
    let mut stroke = None;
    for look in looks.iter().filter(|l| hatched(l.look)) {
        let (p, s) = match look.burn {
            Some(pick) => burn_parts(object, pick, strokes),
            None => (Some(centre(object)), None),
        };
        path = path.or(p);
        stroke = stroke.or(s);
    }
    if path.is_none() && stroke.is_none() {
        return None;
    }
    let mut hatch = DrawList::default();
    if let Some(polygons) = path.as_ref().and_then(object_polygons) {
        hatch.extend(hatch_list(&polygons, view));
    }
    if let Some(polygons) = stroke.as_ref().and_then(object_polygons) {
        hatch.extend(stroke_hatch_list(&polygons, view));
    }
    Some(if dimming.outside(id) {
        dimmed_list(hatch)
    } else {
        hatch
    })
}

/// The symbol chip of `object`, `None` when none of its looks has a symbol; a kind that holds it
/// without running it is muted unless another operation of that kind runs it.
pub(super) fn chip_of(object: &ObjectSnapshot, looks: &[KindLook]) -> Option<ChipItem> {
    let running: Vec<Glyph> = looks
        .iter()
        .filter_map(|l| l.symbol.filter(|(_, muted)| !muted).map(|(g, _)| g))
        .collect();
    let mut muted: Vec<Glyph> = looks
        .iter()
        .filter_map(|l| l.symbol.filter(|(_, muted)| *muted).map(|(g, _)| g))
        .filter(|g| !running.contains(g))
        .collect();
    let mut glyphs: Vec<Glyph> = running.iter().chain(&muted).copied().collect();
    glyphs.sort_by_key(|g| *g as u8);
    glyphs.dedup();
    muted.sort_by_key(|g| *g as u8);
    muted.dedup();
    (!glyphs.is_empty()).then(|| ChipItem {
        bounds: curvyo_ui_core::object_bounds(object),
        glyphs,
        muted,
        handles: false,
    })
}

/// The hatch of the page's own item `object` into `overlay` and its symbol chip into `rows`; a
/// grid's items share one chip row over the grid (UX notes §11).
pub(super) fn own_overlay(
    object: &ObjectSnapshot,
    looks: &[KindLook],
    rows: &mut ChipRows<'_>,
    overlay: &mut DrawList,
    look: (ViewTransform, &StrokeShapes<'_>),
    dimming: &Dimming,
    selected: &[NodeId],
) {
    let id = object.id();
    if let Some(hatch) = hatch_overlay(object, id, looks, look, dimming) {
        overlay.extend(hatch);
    }
    if !rows.grids.parts.contains_key(&id)
        && let Some(chip) = chip_of(object, looks)
    {
        let selected_here = selected.contains(&id);
        // The one selected object shows its own handles: its pill takes the corner anchor
        // (`specs/0164` Frage 459 A); the members of a multi-selection keep theirs centred.
        let chip = ChipItem {
            handles: selected_here && selected.len() == 1,
            ..chip
        };
        rows.add(id, chip, selected_here, dimming);
    }
}

impl Session {
    /// Keeps the cells of the pills drawn now whose operation holds their object by its own key:
    /// what the pointer can remove (`specs/0165` criterion 6).
    fn keep_pill_cells(
        &self,
        items: &[ChipItem],
        owners: &[Option<NodeId>],
        canvas: (f64, f64),
        view: ViewTransform,
        handles: &[curvyo_render_core::TransformHandleGlyph],
    ) {
        let Some(active) = self.pill_operations() else {
            self.operations.pill.clear_cells();
            return;
        };
        let removable = super::pill_remove::removable(&active);
        let cells = pill_cells(items, canvas, view, handles);
        self.operations
            .pill
            .set_cells(cells.into_iter().filter_map(|cell| {
                let item = owners.get(cell.item).copied().flatten()?;
                removable
                    .get(&item)?
                    .iter()
                    .any(|(glyph, _)| *glyph == cell.glyph)
                    .then_some((item, cell.glyph, cell.item, cell.rect))
            }));
    }

    /// The pills of `items` (`owners[i]` the object of `items[i]`, `None` for a grid's) for the
    /// Operations view of any output page kind: placed clear of the selection's handles, their
    /// removable cells kept for the pointer, the hovered or armed cell marked
    /// (`specs/0171` criterion 13: the one pill path of every kind).
    pub(super) fn pill_overlay(
        &self,
        objects: &[ObjectSnapshot],
        items: &[ChipItem],
        owners: &[Option<NodeId>],
        view: ViewTransform,
    ) -> DrawList {
        // No pill lies over a transform handle of the selection or the group box
        // (`specs/0164` S3).
        let handles = if self.selection.ids().is_empty() {
            Vec::new()
        } else {
            self.select_transform_decoration_input_in(objects).handles
        };
        let canvas = self.viewport.canvas_size();
        self.keep_pill_cells(items, owners, canvas, view, &handles);
        let marked = (0..items.len()).find_map(|pill| self.operations.pill.mark(pill));
        chips_list_marked(items, canvas, view, &handles, marked)
    }

    /// The symbol chips of the looked items, the dimmed ones of the items outside an entered
    /// group, and the grids' chips, drawn into `overlay`.
    pub(super) fn chips_overlay(
        &self,
        overlay: &mut DrawList,
        rows: ChipRows<'_>,
        view: ViewTransform,
    ) {
        let ChipRows {
            objects,
            grids,
            table,
            mut chips,
            outside: mut outside_chips,
            operations_view,
        } = rows;
        let drawn: HashMap<NodeId, (Point, Point)> = objects
            .iter()
            .filter(|object| grids.parts.contains_key(&object.id()))
            .filter(|object| {
                table
                    .own
                    .get(&object.id())
                    .is_none_or(|look| !matches!(look, LeafLook::Hidden))
            })
            .map(|object| (object.id(), curvyo_ui_core::object_bounds(object)))
            .collect();
        let bounds = |id: NodeId| drawn.get(&id).copied();
        if operations_view {
            chips.reverse();
            chips.sort_by_key(|(is_selected, _, _)| !is_selected);
            let mut items: Vec<ChipItem> = grids.chips(&bounds);
            // The grids' pills come first and remove nothing (their rows are the grid's).
            let mut owners: Vec<Option<NodeId>> = vec![None; items.len()];
            for (_, id, chip) in chips {
                owners.push(Some(id));
                items.push(chip);
            }
            overlay.extend(self.pill_overlay(objects, &items, &owners, view));
            if !outside_chips.is_empty() {
                outside_chips.reverse();
                let items: Vec<ChipItem> =
                    outside_chips.into_iter().map(|(_, chip)| chip).collect();
                overlay.extend(dimmed_list(chips_list(
                    &items,
                    self.viewport.canvas_size(),
                    view,
                )));
            }
        }
    }
}
