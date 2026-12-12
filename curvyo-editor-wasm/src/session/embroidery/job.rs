//! The stitch plan of the active embroidery page (`specs/0160-embroidery` criteria 4, 5, 9, 10,
//! `adrs.md` EM6, EM7, EM11): each operation's items by the nearest rule in page mm with their
//! stroke widths, the plan assembled from the stitch cache (built from scratch for Export), and the
//! items outside the page's work area.

use std::sync::Arc;

use curvyo_document_core::{FontRef, NodeId};
use curvyo_embroidery_core::{
    ItemOutline, ItemStitches, Mm, OpKind, OperationStitches, PlanItem, PlanOperation, StitchPlan,
    TenthMm, ThreadColour, assemble_plan, build_plan,
};
use curvyo_laser_core::job::LeafGeometry;
use kurbo::Affine;

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::EmbroideryPage;

/// The plan of an embroidery page and what its checks read.
pub(in crate::session) struct EmbroideryJob {
    /// How many stored numbers of its operations read as their default (criterion 20).
    pub(in crate::session) damaged: usize,
    /// The stitch plan (held between views while its stitches hold, `held_job.rs`).
    pub(in crate::session) plan: Arc<StitchPlan>,
    /// For each operation of the plan, its index in the page's list.
    pub(in crate::session) list_index: Vec<usize>,
    /// How many items each operation of the list holds.
    pub(in crate::session) counts: Vec<usize>,
    /// Per list operation: the nodes of its items with a stitch outside the work area (criterion 4).
    pub(in crate::session) outside: Vec<Vec<NodeId>>,
    /// Per list operation: how many items ran as running stitch for a too narrow satin.
    pub(in crate::session) narrow: Vec<usize>,
    /// Per list operation: how many items had no closed area to fill.
    pub(in crate::session) no_area: Vec<usize>,
    /// Per list operation: the nodes of a Satin column's items without two rails (criterion 56).
    pub(in crate::session) no_rails: Vec<Vec<NodeId>>,
    /// Per list operation: a Guided operation's areas whose group holds several guide lines and
    /// those without one (criterion 82).
    pub(in crate::session) guide_checks: Vec<(Vec<NodeId>, Vec<NodeId>)>,
    /// Per list operation: the nodes of a Satin column's texts with letters wider than its Max
    /// width, and that width in mm (criterion 159).
    pub(in crate::session) too_wide: Vec<(Vec<NodeId>, f64)>,
    /// Per list operation: whether it holds a text in an outline font, which shows Max width
    /// (`ux-notes.md` 27.1, E60).
    pub(in crate::session) outline_text: Vec<bool>,
    /// Per list operation: whether every item is a text in an Ink/Stitch font, so its row's third
    /// line reads "Font's own stitches" (criterion 163, `ux-notes.md` 27.2, E61).
    pub(in crate::session) own_stitches: Vec<bool>,
    /// Per list operation: its texts in an Ink/Stitch font scaled outside the font's sizes, and
    /// that range in percent (criterion 163's warn check).
    pub(in crate::session) off_size: Vec<(Vec<NodeId>, (f64, f64))>,
    /// Per list operation: how many of a Lettering's items are no text (criterion 187).
    pub(in crate::session) not_text: Vec<usize>,
    /// Per list operation: the characters a Lettering's texts lack and the family of the first
    /// text that lacks one (criterion 191).
    pub(in crate::session) missing: Vec<(Vec<char>, String)>,
    /// Per list operation: how a Lettering sews its texts, line 3's first part (`ux-notes.md`
    /// 30.2): "Font's own stitches", "Fill and satin", "Running" or "Mixed".
    pub(in crate::session) lettering_look: Vec<&'static str>,
    /// The texts in an Ink/Stitch font that no operation holds (criterion 189).
    pub(in crate::session) unsewn_texts: Vec<NodeId>,
    /// Per plan operation: each item's node, as `Block::item` counts them.
    pub(in crate::session) nodes: Vec<Vec<Option<NodeId>>>,
}

impl EmbroideryJob {
    /// The job of a page of `n` operations before anything is planned.
    fn empty(n: usize) -> Self {
        Self {
            damaged: 0,
            plan: Arc::default(),
            list_index: Vec::new(),
            counts: vec![0; n],
            outside: vec![Vec::new(); n],
            narrow: vec![0; n],
            no_area: vec![0; n],
            no_rails: vec![Vec::new(); n],
            guide_checks: vec![(Vec::new(), Vec::new()); n],
            too_wide: vec![(Vec::new(), 0.0); n],
            outline_text: vec![false; n],
            own_stitches: vec![false; n],
            off_size: vec![(Vec::new(), (0.0, 0.0)); n],
            not_text: vec![0; n],
            missing: vec![(Vec::new(), String::new()); n],
            lettering_look: vec![""; n],
            unsewn_texts: Vec::new(),
            nodes: Vec::new(),
        }
    }

    /// Whether nothing is sewn.
    pub(in crate::session) fn is_empty(&self) -> bool {
        self.plan.blocks.is_empty()
    }
}

/// A leaf's outlines as embroidery reads them: a path's own outlines, nothing of an image.
pub(super) fn outlines_of(geometry: &LeafGeometry) -> Vec<ItemOutline> {
    match geometry {
        LeafGeometry::Outlines(outlines) | LeafGeometry::Gradient { outlines, .. } => outlines
            .iter()
            .map(|o| ItemOutline {
                anchors: o.anchors.clone(),
                closed: o.closed,
            })
            .collect(),
        LeafGeometry::Image { .. } => Vec::new(),
    }
}

/// The letters' outline counts `drawn` (spaces draw none, so they have no entry) with a 0 at
/// each run of white space of `string`, so a Lettering finds its word gaps (`0160` criterion
/// 188, EM73: from the text, never from distances); unchanged when the drawn glyphs are not one
/// per other character (a ligature).
fn with_word_gaps(string: &str, drawn: &[usize]) -> Vec<usize> {
    if string.chars().filter(|c| !c.is_whitespace()).count() != drawn.len() {
        return drawn.to_vec();
    }
    let mut out = Vec::with_capacity(drawn.len() + 4);
    let mut next = drawn.iter();
    let mut space = false;
    for c in string.chars() {
        if c.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(0);
            }
            space = true;
        } else if let Some(&n) = next.next() {
            out.push(n);
            space = false;
        }
    }
    out
}

/// Where an embroidery plan's stitches come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum PlanBuild {
    /// From the stitch cache: the Toolpath view, the summary and the checks (`adrs.md` OV6).
    Cached,
    /// From scratch, for the file.
    Export,
}

impl Session {
    /// The face a text in `font` sews with: its own when it is an Ink/Stitch font, else the stitch
    /// zip of the installed catalogue font whose `.ttf` it is drawn in (EM67); any other face is
    /// returned as the text engine draws it, and sews by the operation's kind.
    pub(super) fn stitch_face_of(&self, font: &FontRef) -> Option<&curvyo_text_core::Face> {
        let face = self.face_of(font)?;
        if face.kind() == curvyo_text_core::FaceKind::Outline
            && let Some(stitch) = self.fonts.catalogue_stitch_face(font, face)
        {
            return Some(stitch);
        }
        Some(face)
    }

    /// The letters of a text `object` whose geometry has `outlines` outlines (criteria 158 to
    /// 160): its laid-out glyphs' outline counts in drawing order, which is the text engine's
    /// reading order; with an Ink/Stitch face present, its glyphs' own elements (criterion 163;
    /// a missing one sews its substitute by the operation's kind, EM60 (c)). `None` for any other
    /// object, or when the counts do not add up to the geometry.
    pub(super) fn lettering_of(
        &self,
        object: Option<&curvyo_document_core::ObjectSnapshot>,
        outlines: usize,
    ) -> Option<curvyo_embroidery_core::Lettering> {
        let curvyo_document_core::ObjectSnapshot::Text(text) = object? else {
            return None;
        };
        let laid = text.outline.as_deref()?;
        if laid.glyph_outlines.iter().sum::<usize>() != outlines {
            return None;
        }
        let to_page = self.active_embroidery().map_or(Affine::IDENTITY, |page| {
            Affine::translate((-page.page.origin.x, -page.page.origin.y))
        });
        let stitch = self
            .stitch_face_of(&text.font)
            .filter(|_| !laid.substitute)
            .and_then(|face| super::stitch_text::stitch_text(text, face, to_page));
        Some(curvyo_embroidery_core::Lettering {
            letters: with_word_gaps(&text.string, &laid.glyph_outlines),
            single_line: text.font.kind.is_single_line(),
            stitch,
        })
    }

    /// Notes of list operation `list` of `kind` whether it holds outline text (Max width), whether
    /// all its items are Ink/Stitch font texts (line 3), which of those are off the font's sizes,
    /// and a Lettering's missing letters (criterion 191).
    fn note_lettering(
        &self,
        job: &mut EmbroideryJob,
        (list, kind): (usize, OpKind),
        items: &[PlanItem],
        item_nodes: &[Option<NodeId>],
    ) {
        if kind == OpKind::Lettering {
            job.missing[list] = self.missing_letters(item_nodes);
            job.lettering_look[list] = super::lettering_job::lettering_look(items);
        }
        let stitch = |i: &PlanItem| i.lettering.as_ref().is_some_and(|l| l.stitch.is_some());
        job.outline_text[list] = items
            .iter()
            .any(|i| !stitch(i) && i.lettering.as_ref().is_some_and(|l| !l.single_line));
        job.own_stitches[list] = !items.is_empty() && items.iter().all(stitch);
        for (item, node) in items.iter().zip(item_nodes) {
            if let (true, Some(node)) = (stitch(item), node)
                && let Some((outside, range)) = self.stitch_size_of(*node)
            {
                job.off_size[list].1 = range;
                if outside {
                    job.off_size[list].0.push(*node);
                }
            }
        }
    }

    /// Whether the text `node` in an Ink/Stitch font is scaled outside the font's sizes, with
    /// that range in percent (criterion 163); `None` for any other object.
    fn stitch_size_of(&self, node: NodeId) -> Option<(bool, (f64, f64))> {
        let read = self.document_read();
        let curvyo_document_core::ObjectSnapshot::Text(text) = read.clones.get(node)? else {
            return None;
        };
        let face = self.stitch_face_of(&text.font)?;
        let (scale, (min, max)) = face.stitch_scale(text.size.as_mm())?;
        // A hundredth of a percent of slack: a size typed at the edge is inside.
        let outside = scale < min - 1e-4 || scale > max + 1e-4;
        Some((outside, ((min * 100.0).round(), (max * 100.0).round())))
    }

    /// The items of `op` (the leaves at `members`) with their nodes: each with its outlines and
    /// stroke width.
    pub(super) fn embroidery_items(
        &self,
        members: &[usize],
        leaves: &[super::super::operations::index::IndexedLeaf],
        geometry: &[Option<LeafGeometry>],
    ) -> (Vec<PlanItem>, Vec<Option<NodeId>>) {
        let mut items = Vec::new();
        let mut nodes = Vec::new();
        // The held read, not the document: reading a path out of the document is its every
        // anchor again (`0160` criterion 45).
        let read = self.document_read();
        for &stacking in members {
            let leaf = &leaves[stacking];
            let Some(outlines) = geometry[stacking].as_ref().map(outlines_of) else {
                continue;
            };
            if outlines.is_empty() {
                continue;
            }
            let node = super::super::output::select_id(leaf);
            let object = node.and_then(|id| read.clones.get(id));
            let width = object.map_or(0.0, |o| {
                let stroke = &o.style().stroke;
                if stroke.enabled {
                    stroke.width.as_mm()
                } else {
                    0.0
                }
            });
            let lettering = self.lettering_of(object, outlines.len());
            items.push(PlanItem {
                outlines,
                stroke_width: Mm::saturating(width),
                width_points: object.map_or_else(Vec::new, super::effect::width_points_of),
                stacking: u32::try_from(stacking).unwrap_or(u32::MAX),
                guide: None,
                centre: None,
                sewing: curvyo_embroidery_core::ItemSewing::default(),
                lettering,
            });
            nodes.push(node);
        }
        (items, nodes)
    }

    /// The plan of `page`: its operations with Output on in list order, each with the leaves it
    /// holds by the nearest rule (`adrs.md` OV2).
    pub(in crate::session) fn embroidery_job(
        &self,
        page: &EmbroideryPage,
        build: PlanBuild,
    ) -> EmbroideryJob {
        let mut job = EmbroideryJob::empty(page.operations.len());
        let guides = self.embroidery_guides(page);
        let centres = self.centre_records(page);
        let records = self.sewing_records(page);
        job.damaged += page.trim_damaged;
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return job;
        };
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let members = family_members(&page.operations, &leaves);
        let patterns = self.embroidery_patterns(page, &manufacturing);
        let mut operations = Vec::new();
        let mut nodes: Vec<Vec<Option<NodeId>>> = Vec::new();
        job.unsewn_texts = self.unsewn_stitch_texts(&leaves, &members);
        for (list, (op, members)) in page.operations.iter().zip(&members).enumerate() {
            let Some(kind) = EmbroideryPage::kind_of(op) else {
                continue;
            };
            let pattern = &patterns[list];
            let members = without_motif(members, &leaves, pattern.motif);
            let (mut items, item_nodes) = self.embroidery_items(&members, &leaves, &geometry);
            for (item, node) in items.iter_mut().zip(&item_nodes) {
                if let Some(area) = node {
                    item.guide = guides.by_area.get(&(op.id, *area)).cloned();
                }
                // Criterion 92: a damaged own centre sews from the centroid, with the notice.
                let leaf = &leaves[item.stacking as usize];
                let (centre, damaged) = self.own_centre_of(&centres, op, leaf, item);
                item.centre = centre;
                job.damaged += usize::from(damaged);
                // Criteria 106 to 108, 116: a damaged record sews Automatic, with the notice.
                let (mut sewing, bad) = super::sewing::item_sewing(&records, op, leaf, item);
                if let Some(key) = super::centres::target_key(op, leaf) {
                    self.live_marker_sewing(op.id, &key, page.page.origin, &mut sewing);
                }
                item.sewing = sewing;
                job.damaged += bad;
            }
            job.guide_checks[list] = (
                guides.several.get(&op.id).cloned().unwrap_or_default(),
                guides.none.get(&op.id).cloned().unwrap_or_default(),
            );
            job.counts[list] = items.len();
            self.note_lettering(&mut job, (list, kind), &items, &item_nodes);
            if !op.output {
                continue;
            }
            let (settings, thread, bad) = page.effective(kind, op);
            job.too_wide[list].1 = settings.max_width().get();
            let (sewing, bad_sewing) = EmbroideryPage::sewing_of(op);
            job.damaged += bad + bad_sewing + pattern.damaged;
            operations.push(PlanOperation {
                kind,
                settings,
                thread,
                items,
                sewing,
                pattern: pattern.input.clone(),
            });
            nodes.push(item_nodes);
            job.list_index.push(list);
        }
        job.plan = match build {
            PlanBuild::Export => Arc::new(build_plan(
                &operations,
                page.page_centre(),
                page.copy.values.max_stitch,
                page.trim_over,
            )),
            PlanBuild::Cached => self.plan_from_cache(page, &operations, &job.list_index),
        };
        for (plan_op, &list) in job.list_index.iter().enumerate() {
            job.narrow[list] = job.plan.narrow[plan_op];
            job.no_area[list] = job.plan.no_area[plan_op];
            job.not_text[list] = job.plan.not_text[plan_op];
            job.no_rails[list] = job.plan.no_rails[plan_op]
                .iter()
                .filter_map(|&item| nodes[plan_op].get(item).copied().flatten())
                .collect();
            job.too_wide[list].0 = job.plan.too_wide[plan_op]
                .iter()
                .filter_map(|&item| nodes[plan_op].get(item).copied().flatten())
                .collect();
        }
        for block in &job.plan.blocks {
            let outside = !curvyo_embroidery_core::outside_field(
                &job.plan.stitches[block.stitches.clone()],
                page.page.size,
            )
            .is_empty();
            let list = job.list_index[block.operation];
            if let Some(node) = nodes[block.operation][block.item]
                && outside
                && !job.outside[list].contains(&node)
            {
                job.outside[list].push(node);
            }
        }
        job.nodes = nodes;
        job
    }

    /// The plan of `operations` (at `list_index` in the page's list) from the stitch cache: the
    /// held one while every item's stitches and thread hold (`0159` criterion 55).
    fn plan_from_cache(
        &self,
        page: &EmbroideryPage,
        operations: &[PlanOperation],
        list_index: &[usize],
    ) -> Arc<StitchPlan> {
        let Some(checked) = self.embroidery_effects(page, None) else {
            return Arc::default();
        };
        let params: PlanParams = (
            page.id,
            page.trim_over,
            operations
                .iter()
                .zip(list_index)
                .map(|(op, &list)| {
                    let leaves = checked.ops[list].iter().map(|p| p.leaf).collect();
                    (list, op.thread, op.sewing, leaves)
                })
                .collect(),
        );
        let effects = list_index
            .iter()
            .flat_map(|&list| checked.ops[list].iter().map(|p| Arc::clone(&p.effect)))
            .collect();
        self.manufacturing
            .effects
            .embroidery_plan
            .job(params, effects, || {
                let items: Vec<Vec<(u32, &ItemStitches)>> = list_index
                    .iter()
                    .map(|&list| {
                        checked.ops[list]
                            .iter()
                            .map(|p| (u32::try_from(p.leaf).unwrap_or(u32::MAX), &*p.effect))
                            .collect()
                    })
                    .collect();
                let ops: Vec<OperationStitches<'_>> = operations
                    .iter()
                    .zip(&items)
                    .map(|(op, items)| OperationStitches {
                        thread: op.thread,
                        items,
                        sewing: op.sewing,
                    })
                    .collect();
                assemble_plan(&ops, page.trim_over)
            })
    }
}

/// `members` without the leaf of `motif`: the motif item is never sewn by its own operation
/// (`adrs.md` EM52).
fn without_motif(
    members: &[usize],
    leaves: &[super::super::operations::index::IndexedLeaf],
    motif: Option<NodeId>,
) -> Vec<usize> {
    members
        .iter()
        .copied()
        .filter(|&m| motif.is_none() || super::super::output::select_id(&leaves[m]) != motif)
        .collect()
}

/// What a stitch plan is assembled from beside its stitches: the page and its Trim over, and per
/// running operation its list index, thread, order settings and items' leaves.
pub(in crate::session) type PlanParams = (
    NodeId,
    TenthMm,
    Vec<(
        usize,
        ThreadColour,
        curvyo_embroidery_core::SewingOrder,
        Vec<usize>,
    )>,
);
