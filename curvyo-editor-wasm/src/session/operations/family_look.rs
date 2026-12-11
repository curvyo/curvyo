//! A plotter, embroidery or CNC page's items under "View: Operations" (Frage 437 A, `0159`
//! `adrs.md` OV5): a family page draws each assigned item as its operations' effect
//! (`plotter/effect.rs`, `embroidery/effect.rs`, `cnc/effect.rs`) instead of its own drawing,
//! with the laser's chips in the family's kind symbols.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use curvyo_document_core::{
    DocumentVersion, NodeId, ObjectSnapshot, OperationSnapshot, ViewTransform,
};
use curvyo_laser_core::operations::{ChainScope, Hidden, OperationList};
use curvyo_render_core::{ChipItem, DrawList, Glyph, OperationLook, restyled};

use super::family_effects::{Checked, family_members};
use super::family_kinds::family_glyph;
use super::held_ops::FamilyOps;
use super::held_overlay::{HeldEffects, LookedOverlay, Patches};
use super::index::LeafSource;

use super::super::Session;
use super::super::cnc::CncPage;
use super::super::output::held_job::HeldJob;
use super::super::output_page::FamilyPage;

/// The Operations view caches of the family pages.
#[derive(Debug, Default)]
pub(in crate::session) struct FamilyEffects {
    /// The plotter's paths per operation and item.
    pub(in crate::session) plotter: super::super::plotter::effect::PlotterCache,
    /// The embroidery page's stitches per operation and item.
    pub(in crate::session) embroidery: super::super::embroidery::effect::StitchCache,
    /// The CNC page's cuts per Profile and item.
    pub(in crate::session) cnc: super::super::cnc::effect::CutCache,
    /// The plotter job its views last assembled from `plotter`.
    pub(in crate::session) plotter_job: HeldJob<
        super::super::plotter::job::PlotterJobParams,
        Vec<curvyo_cutter_core::ItemPath>,
        curvyo_cutter_core::CutterJob,
    >,
    /// The stitch plan its views last assembled from `embroidery`.
    pub(in crate::session) embroidery_plan: HeldJob<
        super::super::embroidery::job::PlanParams,
        curvyo_embroidery_core::ItemStitches,
        curvyo_embroidery_core::StitchPlan,
    >,
    /// The CNC run its views last assembled from `cnc`.
    pub(in crate::session) cnc_run: HeldJob<
        super::super::cnc::job::CncRunParams,
        super::super::cnc::effect::CutEffect,
        super::super::cnc::job::CncRun,
    >,
    /// The planner's time of the CNC job per operation as its views last read it.
    pub(in crate::session) cnc_plans: super::super::cnc::plan::HeldPlans,
    /// The CNC job's arc fits per run as its views last built it (`adrs.md` CN34).
    pub(in crate::session) cnc_fits: RefCell<curvyo_cnc_core::ArcFits>,
    /// The CNC job view the Toolpath view's frames last read.
    pub(in crate::session) cnc_view: super::super::cnc::held_view::HeldView,
    /// The last look drawn without a live edit, while the document, page and zoom hold.
    held: RefCell<Option<HeldLook>>,
}

/// What a frame's look was built for: the document, the page, the zoom and the device pixels.
type LookKey = (DocumentVersion, NodeId, u64, u64);

/// A look kept between frames: how each own item is drawn and the effects' draw lists.
#[derive(Debug)]
struct HeldLook {
    key: LookKey,
    states: Arc<HashMap<NodeId, ItemState>>,
    lists: Vec<Arc<DrawList>>,
    /// The lists per running operation with where each item lies (none on an embroidery page).
    ops: FamilyOps,
}

/// A family's look as built: the item states, the effects' lists, the ranges of them a live
/// edit patches and the lists per running operation.
#[derive(Debug, Default)]
pub(in crate::session) struct Built {
    states: HashMap<NodeId, ItemState>,
    lists: Vec<Arc<DrawList>>,
    patches: Patches,
    ops: FamilyOps,
}

impl Built {
    /// The look of a family page drawn per running operation, `patches` of its lists applied.
    fn of(states: HashMap<NodeId, ItemState>, ops: FamilyOps, patches: Patches) -> Self {
        Self {
            states,
            lists: ops.lists(),
            patches,
            ops,
        }
    }

    /// The look of a family page whose effects are one list.
    fn one(states: HashMap<NodeId, ItemState>, list: DrawList) -> Self {
        Self {
            states,
            lists: vec![Arc::new(list)],
            ..Self::default()
        }
    }
}

/// How an own item of a family page is drawn under its effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum ItemState {
    /// Only Show-off operations hold it: not drawn.
    Hidden,
    /// Not assigned, or an operation holding it does not run it (Output off, nothing it can make
    /// of it): the Not assigned look.
    Muted,
    /// Its effects only; its own drawing is not drawn.
    Effect,
}

/// How each own item of `checked` is drawn (`0159` criterion 25, `0160` criterion 27): its
/// operations with Show on decide; `empty` tells an effect that makes nothing.
fn item_states<E>(
    operations: &[OperationSnapshot],
    checked: &Checked<E>,
    empty: &dyn Fn(&E) -> bool,
) -> HashMap<NodeId, ItemState> {
    let members = family_members(operations, &checked.leaves);
    let mut held: Vec<Vec<usize>> = vec![Vec::new(); checked.leaves.len()];
    for (op, leaves) in members.iter().enumerate() {
        for &leaf in leaves {
            held[leaf].push(op);
        }
    }
    let mut states = HashMap::new();
    for (index, leaf) in checked.leaves.iter().enumerate() {
        let (LeafSource::Own(_), Some([id])) = (leaf.source, leaf.chain.first().map(Vec::as_slice))
        else {
            continue;
        };
        let shown: Vec<usize> = held[index]
            .iter()
            .copied()
            .filter(|&op| operations[op].show)
            .collect();
        let state = if held[index].is_empty() {
            ItemState::Muted
        } else if shown.is_empty() {
            ItemState::Hidden
        } else if shown.iter().any(|&op| {
            !operations[op].output
                || !checked.ops[op]
                    .iter()
                    .any(|p| p.leaf == index && !empty(&p.effect))
        }) {
            ItemState::Muted
        } else {
            ItemState::Effect
        };
        states.insert(*id, state);
    }
    states
}

/// The operations of `family` in list order.
pub(super) fn operations_of(family: &FamilyPage) -> &[OperationSnapshot] {
    match family {
        FamilyPage::Plotter(p) => &p.operations,
        FamilyPage::Embroidery(p) => &p.operations,
        FamilyPage::Cnc(p) => &p.operations,
    }
}

impl Session {
    /// The chips of the active family page's own items among `objects`, selected items first,
    /// then top first (UX notes 13.4); `None` on a laser page, another page, or while the page's
    /// Operations view is off.
    pub(in crate::session) fn family_chips(
        &self,
        objects: &[ObjectSnapshot],
    ) -> Option<(Vec<NodeId>, Vec<ChipItem>)> {
        let family = self.active_family()?;
        if !self.operations_view_on() {
            return None;
        }
        let manufacturing = self.active_output_page()?;
        let operations = operations_of(&family);
        let list = OperationList::new(operations, false);
        let placements: Vec<NodeId> = manufacturing.placements.iter().map(|p| p.id).collect();
        // Own items only: placed-page members and clone members show their chips in Layers.
        let mut symbols: HashMap<NodeId, (Vec<Glyph>, Vec<Glyph>)> = HashMap::new();
        for leaf in self.output_leaves(&manufacturing).iter() {
            let (Some(first), Some(tail)) = (leaf.chain.first(), leaf.chain.last()) else {
                continue;
            };
            let placed = leaf.chain.len() >= 2 && tail.len() == 1 && placements.contains(&tail[0]);
            if first.len() != 1 || placed || leaf.hidden != Hidden::No {
                continue;
            }
            let Some(assignment) = list.nearest(&leaf.chain, ChainScope::Whole) else {
                continue;
            };
            let (mut running, mut muted) = (Vec::new(), Vec::new());
            for at in assignment.operations {
                let op = &operations[at];
                let Some(glyph) = family_glyph(&family, op).filter(|_| op.show) else {
                    continue;
                };
                if op.output {
                    running.push(glyph);
                } else {
                    muted.push(glyph);
                }
            }
            symbols.insert(first[0], (running, muted));
        }
        let selected = self.selection.ids();
        let mut chips: Vec<(bool, NodeId, ChipItem)> = objects
            .iter()
            .filter_map(|object| {
                let (running, muted) = symbols.get(&object.id())?;
                let mut muted: Vec<Glyph> = muted
                    .iter()
                    .filter(|g| !running.contains(g))
                    .copied()
                    .collect();
                let mut glyphs: Vec<Glyph> = running.iter().chain(&muted).copied().collect();
                glyphs.sort_by_key(|g| *g as u8);
                glyphs.dedup();
                muted.sort_by_key(|g| *g as u8);
                muted.dedup();
                (!glyphs.is_empty()).then(|| {
                    let is_selected = selected.contains(&object.id());
                    let chip = ChipItem {
                        bounds: curvyo_ui_core::object_bounds(object),
                        glyphs,
                        muted,
                        // The one selected object shows its own handles: the pill takes the
                        // corner anchor, as on a laser page (`specs/0164` Frage 459 A).
                        handles: is_selected && selected.len() == 1,
                    };
                    (is_selected, object.id(), chip)
                })
            })
            .collect();
        chips.reverse();
        chips.sort_by_key(|(is_selected, _, _)| !is_selected);
        Some(chips.into_iter().map(|(_, id, chip)| (id, chip)).unzip())
    }

    /// The active family page's artwork as drawn and its overlay of effects and chips, `None`
    /// when it has neither.
    #[cfg(test)]
    pub(in crate::session) fn family_looked_artwork(
        &self,
        objects: &[ObjectSnapshot],
        view: ViewTransform,
    ) -> Option<(Vec<ObjectSnapshot>, DrawList)> {
        let (artwork, overlay) = self.family_look(objects, view)?;
        Some((artwork, overlay.into_list()))
    }

    /// [`Session::family_looked_artwork`] with the effects held by reference.
    pub(in crate::session) fn family_look(
        &self,
        objects: &[ObjectSnapshot],
        view: ViewTransform,
    ) -> Option<(Vec<ObjectSnapshot>, LookedOverlay)> {
        let family = self.active_family()?;
        if !self.operations_view_on() {
            return None;
        }
        let (owners, chips) = self.family_chips(objects).unwrap_or_default();
        let owners: Vec<Option<NodeId>> = owners.into_iter().map(Some).collect();
        let dpr = self.device_pixel_ratio;
        let (states, effects) = match &family {
            FamilyPage::Cnc(page) => self.held_or_built(page.id, objects, view, |live, held| {
                self.cnc_built(page, live, view, held)
            })?,
            FamilyPage::Plotter(page) => {
                self.held_or_built(page.id, objects, view, |live, held| {
                    let checked = self.plotter_effects(page, live)?;
                    let states =
                        item_states(&page.operations, &checked, &|e: &Vec<_>| e.is_empty());
                    let skip = |leaf: usize| {
                        checked
                            .leaves
                            .get(leaf)
                            .is_some_and(|l| l.hidden != Hidden::No)
                    };
                    let (ops, patches) = super::super::plotter::effect::effect_lists(
                        page,
                        &checked,
                        (view, dpr),
                        &skip,
                        (held.plotter(), live.is_some()),
                    );
                    Some(Built::of(states, FamilyOps::Plotter(ops), patches))
                })?
            }
            FamilyPage::Embroidery(page) => {
                self.held_or_built(page.id, objects, view, |live, _| {
                    let checked = self.embroidery_effects(page, live)?;
                    let states = item_states(
                        &page.operations,
                        &checked,
                        // A guide line draws as its dashes (`specs/0160` criterion 89).
                        &|e: &curvyo_embroidery_core::ItemStitches| {
                            e.runs.is_empty() && e.guide_line.is_empty()
                        },
                    );
                    let skip = |leaf: usize| checked.leaves[leaf].hidden != Hidden::No;
                    let list = super::super::embroidery::effect::effect_list(
                        page, &checked, view, dpr, &skip,
                    );
                    Some(Built::one(states, list))
                })?
            }
        };
        let artwork = objects
            .iter()
            .filter_map(|object| match states.get(&object.id()) {
                None => Some(object.clone()),
                Some(ItemState::Hidden | ItemState::Effect) => None,
                Some(ItemState::Muted) => Some(
                    restyled(object, OperationLook::MutedDashed, view)
                        .unwrap_or_else(|| object.clone()),
                ),
            })
            .collect();
        let overlay = LookedOverlay {
            effects: Some(effects),
            rest: self.pill_overlay(objects, &chips, &owners, view),
        };
        Some((artwork, overlay))
    }

    /// The look of CNC page `page` in `view`, the live artwork `live` if any, keeping the lists
    /// `held` drew of the same cuts.
    fn cnc_built(
        &self,
        page: &CncPage,
        live: Option<&[ObjectSnapshot]>,
        view: ViewTransform,
        held: &FamilyOps,
    ) -> Option<Built> {
        let checked = self.cnc_effects(page, live)?;
        // The work area's effect sits past the last leaf: it has no leaf to hide.
        let skip = |leaf: usize| {
            checked
                .leaves
                .get(leaf)
                .is_some_and(|l| l.hidden != Hidden::No)
        };
        let states = item_states(
            &page.operations,
            &checked,
            &|e: &super::super::cnc::effect::CutEffect| {
                // An open path and a skipped item take the Output-off look (UX BN14).
                matches!(
                    e.loops,
                    curvyo_cnc_core::ItemLoops::OpenPath | curvyo_cnc_core::ItemLoops::Skipped(_)
                )
            },
        );
        let (cuts, patches) = super::super::cnc::effect::effect_lists(
            page,
            &checked,
            (view, self.device_pixel_ratio),
            &skip,
            (held.cnc(), live.is_some()),
        );
        Some(Built::of(states, FamilyOps::Cnc(cuts), patches))
    }

    /// Drops the held look, so the next frame builds its effects' list afresh.
    #[cfg(test)]
    pub(in crate::session) fn forget_held_look(&self) {
        self.manufacturing.effects.held.replace(None);
    }

    /// The look of the active family page `page`: the held one while the document, the page and
    /// the zoom hold and the frame draws the drawing read as it is (no live edit, `adrs.md` OV3,
    /// OV5), else `build` with the live artwork, if any, and the held lists of the page.
    fn held_or_built(
        &self,
        page: NodeId,
        objects: &[ObjectSnapshot],
        view: ViewTransform,
        build: impl FnOnce(Option<&[ObjectSnapshot]>, &FamilyOps) -> Option<Built>,
    ) -> Option<(Arc<HashMap<NodeId, ItemState>>, HeldEffects)> {
        let render = self.render_objects();
        // A Circular centre drag redraws its item on every move without a document change.
        let as_read = std::ptr::eq(objects.as_ptr(), render.as_ptr())
            && objects.len() == render.len()
            && !self.centre_drag_live();
        let key: LookKey = (
            self.document.version(),
            page,
            view.scale().to_bits(),
            self.device_pixel_ratio.to_bits(),
        );
        let held = &self.manufacturing.effects.held;
        let fresh = {
            let look = held.borrow();
            if as_read && let Some(look) = look.as_ref().filter(|look| look.key == key) {
                let effects = HeldEffects {
                    lists: look.lists.clone(),
                    patches: Vec::new(),
                };
                return Some((Arc::clone(&look.states), effects));
            }
            let none = FamilyOps::None;
            let ops = look
                .as_ref()
                .filter(|look| look.key.1 == page)
                .map_or(&none, |look| &look.ops);
            build((!as_read).then_some(objects), ops)?
        };
        let states = Arc::new(fresh.states);
        if as_read {
            *held.borrow_mut() = Some(HeldLook {
                key,
                states: Arc::clone(&states),
                lists: fresh.lists.clone(),
                ops: fresh.ops,
            });
        }
        let effects = HeldEffects {
            lists: fresh.lists,
            patches: fresh.patches,
        };
        Some((states, effects))
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{NodeId, Point, RectBounds};
    use curvyo_render_core::Glyph;

    use super::super::super::Session;

    fn square(s: &mut Session, dx: f64) -> NodeId {
        let page = s.active_page();
        let (x, y) = (page.origin.x + 30.0 + dx, page.origin.y + 30.0);
        s.document.create_rect(RectBounds::from_corners(
            Point::new(x, y),
            Point::new(x + 10.0, y + 10.0),
        ))
    }

    fn glyphs(s: &Session) -> Vec<Vec<Glyph>> {
        let objects = s.render_objects();
        s.family_chips(&objects)
            .unwrap()
            .1
            .into_iter()
            .map(|c| c.glyphs)
            .collect()
    }

    #[test]
    fn every_family_puts_its_kind_symbol_on_its_assigned_items() {
        for (process, kinds, expected) in [
            ("curvyo.cutter", ["cut", "draw"], [Glyph::Cut, Glyph::Draw]),
            (
                "curvyo.embroidery",
                ["satin", "tatami_fill"],
                [Glyph::Satin, Glyph::TatamiFill],
            ),
            (
                "curvyo.cnc",
                ["profile_outside", "profile_inside"],
                [Glyph::ProfileOutside, Glyph::ProfileInside],
            ),
        ] {
            let mut s = Session::new(161_029);
            s.resize_viewport(1200.0, 800.0);
            s.add_page_of_kind(process, None).unwrap();
            let a = square(&mut s, 0.0);
            let b = square(&mut s, 40.0);
            let _unassigned = square(&mut s, 80.0);
            for (item, kind) in [a, b].into_iter().zip(kinds) {
                s.selection.set(&[item]);
                s.press_operation_kind(kind, true).unwrap();
            }
            s.selection.set(&[]);
            let mut got = glyphs(&s);
            got.sort_by_key(|g| g.first().map(|g| *g as u8));
            let mut want: Vec<Vec<Glyph>> = expected.iter().map(|g| vec![*g]).collect();
            want.sort_by_key(|g| g.first().map(|g| *g as u8));
            assert_eq!(got, want, "{process}");
            let page = s.active_page().id;
            s.toggle_operations_view(&page);
            assert!(
                s.family_chips(&s.render_objects()).is_none(),
                "{process}: Operations view off"
            );
        }
    }

    #[test]
    fn a_laser_page_keeps_its_own_chips() {
        let mut s = Session::new(161_030);
        s.add_page_of_kind("curvyo.laser", None).unwrap();
        assert!(s.family_chips(&s.render_objects()).is_none());
    }
}
