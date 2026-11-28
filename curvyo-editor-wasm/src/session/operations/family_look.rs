//! The symbol chips of a plotter, embroidery or CNC page's items under "View: Operations"
//! (customer 2026-11-29, `0101` UX notes 13.4 for every family): the laser's chips with the
//! family's kind symbols; the items keep their own drawing.

use std::collections::HashMap;

use curvyo_document_core::{NodeId, ObjectSnapshot, OperationSnapshot, ViewTransform};
use curvyo_laser_core::operations::{ChainScope, Hidden, OperationList};
use curvyo_render_core::{ChipItem, DrawList, Glyph, chips_list};

use super::super::Session;
use super::super::cnc::CncPage;
use super::super::embroidery::EmbroideryPage;
use super::super::output_page::FamilyPage;
use super::super::plotter::PlotterPage;

/// The chip symbol of family operation `op`, `None` for a kind the family does not know.
fn family_glyph(family: &FamilyPage, op: &OperationSnapshot) -> Option<Glyph> {
    match family {
        FamilyPage::Plotter(_) => PlotterPage::kind_of(op).map(|kind| match kind {
            curvyo_cutter_core::OpKind::Cut => Glyph::Cut,
            curvyo_cutter_core::OpKind::Draw => Glyph::Draw,
        }),
        FamilyPage::Embroidery(_) => EmbroideryPage::kind_of(op).map(|kind| match kind {
            curvyo_embroidery_core::OpKind::Running => Glyph::RunningStitch,
            curvyo_embroidery_core::OpKind::Tatami => Glyph::TatamiFill,
            curvyo_embroidery_core::OpKind::Satin => Glyph::Satin,
        }),
        FamilyPage::Cnc(page) => {
            CncPage::is_profile(op).then(|| match page.settings_of(op).0.side {
                curvyo_cnc_core::Side::Outside => Glyph::ProfileOutside,
                curvyo_cnc_core::Side::Inside => Glyph::ProfileInside,
            })
        }
    }
}

/// The operations of `family` in list order.
fn operations_of(family: &FamilyPage) -> &[OperationSnapshot] {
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
    ) -> Option<Vec<ChipItem>> {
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
        let mut chips: Vec<(bool, ChipItem)> = objects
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
                    (is_selected, chip)
                })
            })
            .collect();
        chips.reverse();
        chips.sort_by_key(|(is_selected, _)| !is_selected);
        Some(chips.into_iter().map(|(_, chip)| chip).collect())
    }

    /// The active family page's artwork as drawn and its chip overlay, `None` when it has none.
    pub(in crate::session) fn family_looked_artwork(
        &self,
        objects: &[ObjectSnapshot],
        view: ViewTransform,
    ) -> Option<(Vec<ObjectSnapshot>, DrawList)> {
        let chips = self
            .family_chips(objects)
            .filter(|chips| !chips.is_empty())?;
        let overlay = chips_list(&chips, self.viewport.canvas_size(), view);
        Some((objects.to_vec(), overlay))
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
