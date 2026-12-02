//! The pattern input of each operation of an embroidery page (`specs/0160-embroidery` criteria
//! 147, 149 to 151, 156, `adrs.md` EM52): its stored motif read from the document in page mm, its
//! sett and the page's grid origin, as the stitch builder reads them.

use curvyo_document_core::{ManufacturingSnapshot, NodeId, OperationSnapshot};
use curvyo_embroidery_core::{OpKind, OpPatterns, PatternInput};

use super::super::Session;
use super::super::output::{leaf_geometry, page_maps};
use super::EmbroideryPage;

/// One operation's pattern input and its motif item.
#[derive(Debug, Clone, Default)]
pub(in crate::session) struct OpPattern {
    /// What the builder reads.
    pub(in crate::session) input: PatternInput,
    /// The motif item, which its own operation never sews (`adrs.md` EM52).
    pub(in crate::session) motif: Option<NodeId>,
    /// How many stored pattern values read as their default: a damaged sett or spacing, a motif
    /// id that names no item.
    pub(in crate::session) damaged: usize,
}

impl EmbroideryPage {
    /// The stored pattern state of operation `op` of `kind`, with how many values were damaged.
    pub(in crate::session) fn patterns_of(
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> (OpPatterns, usize) {
        let empty = serde_json::Map::new();
        let stored = op
            .settings
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .unwrap_or(&empty);
        OpPatterns::read(kind, stored)
    }
}

impl Session {
    /// The pattern input of each operation of `page`, in list order (`OpPattern::default` for an
    /// unknown kind).
    pub(in crate::session) fn embroidery_patterns(
        &self,
        page: &EmbroideryPage,
        manufacturing: &ManufacturingSnapshot,
    ) -> Vec<OpPattern> {
        page.operations
            .iter()
            .map(|op| {
                let Some(kind) = EmbroideryPage::kind_of(op) else {
                    return OpPattern::default();
                };
                let (patterns, mut damaged) = EmbroideryPage::patterns_of(kind, op);
                let motif = patterns.motif_of(kind);
                let outlines = motif.and_then(|id| self.motif_outlines(manufacturing, id));
                // Criterion 156: a motif id that names no item reads as no motif, with a notice.
                damaged += usize::from(motif.is_some() && outlines.is_none());
                OpPattern {
                    input: PatternInput::of(
                        kind,
                        &patterns,
                        outlines.as_deref(),
                        kurbo::Point::ORIGIN,
                    ),
                    motif: motif.filter(|_| outlines.is_some()),
                    damaged,
                }
            })
            .collect()
    }

    /// The outlines of item `id` in the page mm of `manufacturing`, `None` when it names no item.
    pub(in crate::session) fn motif_outlines(
        &self,
        manufacturing: &ManufacturingSnapshot,
        id: NodeId,
    ) -> Option<Vec<curvyo_embroidery_core::ItemOutline>> {
        let read = self.document_read();
        let object = read.clones.get(id)?;
        let map = page_maps(self, manufacturing).first().copied()?;
        let geometry = leaf_geometry(object, map)?;
        Some(super::job::outlines_of(&geometry))
    }

    /// Whether `id` names a path with one open outline, so it can be a Pattern stitch's motif, or
    /// any path for a fill pattern (`ux-notes.md` 26.3); the cause otherwise.
    pub(in crate::session) fn motif_cause(&self, kind: OpKind, id: NodeId) -> Option<&'static str> {
        let read = self.document_read();
        match read.clones.get(id) {
            Some(curvyo_document_core::ObjectSnapshot::Path(path)) => {
                (kind == OpKind::PatternStitch && path.closed).then_some("Not an open path")
            }
            _ => Some("Not one path selected"),
        }
    }
}

impl Session {
    /// The motif look (`ux-notes.md` 26.3, E56): while an embroidery operation's row with a motif
    /// is unfolded, outside the Toolpath view, its motif path in `--accent` round dots of 1.5 on 3
    /// screen px, 1.5 device px wide, over a 3 device px white casing.
    pub(in crate::session) fn motif_look(&self) -> curvyo_render_core::DrawList {
        let mut list = curvyo_render_core::DrawList::default();
        let scale = self.view().scale();
        let (Some(unfolded), Some(page)) = (self.operations.unfolded(), self.active_embroidery())
        else {
            return list;
        };
        if scale <= 0.0 || self.toolpath_view_on() {
            return list;
        }
        let Some(op) = page.operations.iter().find(|op| op.id == unfolded) else {
            return list;
        };
        let Some(kind) = EmbroideryPage::kind_of(op) else {
            return list;
        };
        let Some(motif) = EmbroideryPage::patterns_of(kind, op).0.motif_of(kind) else {
            return list;
        };
        let read = self.document_read();
        let Some(geometry) = read
            .clones
            .get(motif)
            .and_then(|o| leaf_geometry(o, curvyo_document_core::Affine::IDENTITY))
        else {
            return list;
        };
        let px = 1.0 / (scale * self.device_pixel_ratio.max(f64::MIN_POSITIVE));
        for outline in super::job::outlines_of(&geometry) {
            let points: Vec<curvyo_document_core::Point> =
                curvyo_embroidery_core::flattened(&outline)
                    .into_iter()
                    .map(|p| curvyo_document_core::Point::new(p.x, p.y))
                    .collect();
            for pair in points.windows(2) {
                curvyo_render_core::push_thick_line(
                    &mut list,
                    pair[0],
                    pair[1],
                    3.0 * px,
                    curvyo_render_core::RgbaColor::WHITE,
                );
            }
            for (a, b) in super::effect::dashes(&points, 1.5 / scale, 3.0 / scale) {
                curvyo_render_core::push_thick_line(
                    &mut list,
                    a,
                    b,
                    1.5 * px,
                    super::super::operations::path_marks::ACCENT,
                );
            }
        }
        list
    }
}
