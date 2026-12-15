//! The write of a planned import (`specs/0058-bitmap-import` criteria 13 to 15,
//! `specs/0179-lbrn2-import` criterion 2): every file of the batch in one step, selected.

use curvyo_document_core::{
    AdjustmentsWrite, AnchorId, Document, DrawingNode, IMPORT_COMMIT_LABEL,
    IMPORT_IMAGE_COMMIT_LABEL, IMPORT_IMAGES_COMMIT_LABEL, IMPORT_SVG_COMMIT_LABEL, NodeId,
    PASTE_IMAGE_COMMIT_LABEL, PageKind, Point,
};

use super::embroidery::import::IMPORT_EMBROIDERY_COMMIT_LABEL;
use super::image_import::{ImportOrigin, Planned};
use super::layers::ActiveLayer;
use super::lbrn2_import::IMPORT_LBRN2_COMMIT_LABEL;
use super::{Session, Tool};
use curvyo_laser_core::adjust::{DitherSettings, Preset};
use curvyo_ui_core::{PICK_INTERVAL_UM, pick_preset_for};

impl Session {
    /// Writes the planned files in one step and selects them; a pasted picture that decodes to the
    /// copied one gets its trace mask in that step (`paste_mask`). Returns the new top-level ids.
    pub(super) fn commit_import(
        &mut self,
        planned: &[(String, Planned)],
        origin: ImportOrigin,
        paste_mask: Option<&(String, curvyo_document_core::TraceMask)>,
    ) -> Vec<NodeId> {
        if planned.is_empty() {
            return Vec::new();
        }
        let image_count = planned
            .iter()
            .filter(|(_, p)| matches!(p, Planned::Image(_)))
            .count();
        let label = commit_label(planned, origin);
        let anchor_ids = self.mint_import_anchors(planned);
        // The Trace tool stays for images only: it traces what came in
        // (`specs/0087-image-clipboard-and-drop` criterion 9).
        let keep_trace = self.tool == Tool::Trace && image_count == planned.len();
        if self.tool != Tool::Select && !keep_trace {
            self.set_tool(Tool::Select);
        }
        self.select.cancel_entry();
        for (_, p) in planned {
            match p {
                Planned::Image(image) => self.images.insert(
                    curvyo_document_core::AssetHash::of(&image.image.bytes),
                    image.working.clone(),
                ),
                Planned::Svg {
                    import: Some(import),
                    ..
                } => self.cache_pictures(import),
                Planned::Svg { import: None, .. } | Planned::Embroidery(_) | Planned::Lbrn2(_) => {}
            }
        }
        let starts = self.laser_auto_starts(planned, paste_mask);
        let (ids, layer, page) = self.recording_unguarded(|this| {
            let written = this.document.batch(label, |document| {
                write_planned(document, planned, &anchor_ids, paste_mask, &starts)
            });
            this.selection.set(&written.0);
            written
        });
        // The new laser page of a `LightBurn` import is shown (`specs/0179` criterion 2).
        if let Some(page) = page {
            self.activate_page(&page);
        }
        if layer.is_some() {
            self.layers.active = ActiveLayer::Chosen(layer);
        }
        self.drop_inert_selection();
        ids
    }

    /// The adjustments each planned file starts with (`specs/cb8k` criterion 27): a picture
    /// imported or pasted from outside onto a laser page starts on Laser (auto), Strength 50,
    /// with the dither of its detected kind written as by a pick; on any other page, a drawing or
    /// a paste of the picture copied last (`paste_mask`, which is an existing picture) nothing.
    /// The page is the one under the picture's centre, else the active page (Proposal).
    fn laser_auto_starts(
        &self,
        planned: &[(String, Planned)],
        paste_mask: Option<&(String, curvyo_document_core::TraceMask)>,
    ) -> Vec<Option<AdjustmentsWrite>> {
        let pages = self.document.pages();
        let on_laser = |centre: Point| match pages.iter().rev().find(|p| p.contains(centre)) {
            Some(page) => match &page.kind {
                PageKind::Output { process, .. } => {
                    process == curvyo_laser_core::PROCESS_ID && self.process_enabled(process)
                }
                _ => false,
            },
            None => self.active_manufacturing().is_some(),
        };
        planned
            .iter()
            .map(|(_, p)| {
                let Planned::Image(image) = p else {
                    return None;
                };
                let copied = paste_mask.is_some_and(|(fingerprint, _)| {
                    *fingerprint
                        == super::image_clipboard::picture_fingerprint(
                            image.working.width,
                            image.working.height,
                            &image.working.pixels,
                        )
                });
                let centre = image.image.placement.apply_point(Point::new(0.5, 0.5));
                if copied || !on_laser(centre) {
                    return None;
                }
                let asset = curvyo_document_core::AssetHash::of(&image.image.bytes);
                let analysis = self.adjust_pictures().analysis(&asset, &image.working, &[]);
                Some(pick_preset_for(
                    Preset::LaserAuto,
                    &analysis,
                    DitherSettings::DEFAULT,
                    PICK_INTERVAL_UM,
                ))
            })
            .collect()
    }

    /// The anchor ids of each planned file, minted in order.
    fn mint_import_anchors(&mut self, planned: &[(String, Planned)]) -> Vec<Vec<AnchorId>> {
        planned
            .iter()
            .map(|(_, p)| {
                let count = match p {
                    Planned::Svg {
                        import: Some(import),
                        ..
                    } => DrawingNode::anchor_count(&import.nodes),
                    Planned::Embroidery(plan) => DrawingNode::anchor_count(&plan.nodes),
                    Planned::Lbrn2(plan) => plan.anchor_count(),
                    Planned::Svg { import: None, .. } | Planned::Image(_) => 0,
                };
                (0..count).map(|_| self.minter.mint()).collect()
            })
            .collect()
    }
}

/// Writes every file of `planned` with its anchor ids inside the caller's batch: the new
/// top-level ids, the last new layer and the page of a `LightBurn` import.
fn write_planned(
    document: &Document,
    planned: &[(String, Planned)],
    anchor_ids: &[Vec<AnchorId>],
    paste_mask: Option<&(String, curvyo_document_core::TraceMask)>,
    starts: &[Option<AdjustmentsWrite>],
) -> (Vec<NodeId>, Option<NodeId>, Option<String>) {
    let mut ids = Vec::new();
    let mut layer = None;
    let mut page = None;
    for (((_, p), anchors), start) in planned.iter().zip(anchor_ids).zip(starts) {
        match p {
            Planned::Image(image) => {
                let written = document.write_images(std::slice::from_ref(&image.image));
                if let (Some(start), [id]) = (start, written.as_slice()) {
                    // Inside the import's batch: the registers join its one step.
                    let _ = document.edit_image_adjustments(*id, start);
                }
                let same = paste_mask.filter(|(fingerprint, _)| {
                    planned.len() == 1
                        && *fingerprint
                            == super::image_clipboard::picture_fingerprint(
                                image.working.width,
                                image.working.height,
                                &image.working.pixels,
                            )
                });
                if let (Some((_, mask)), [id]) = (same, written.as_slice()) {
                    // A mask that does not fit is left out; the picture comes in.
                    let _ = document.write_trace_mask(*id, mask);
                }
                ids.extend(written);
            }
            Planned::Svg {
                layer_name,
                import: Some(import),
                ..
            } => {
                if let Ok((new_layer, children)) =
                    document.insert_drawing(layer_name, &import.nodes, anchors, &import.assets)
                {
                    ids.extend(children);
                    layer = Some(new_layer);
                }
            }
            Planned::Svg { import: None, .. } => {}
            Planned::Embroidery(plan) => {
                if let Some((new_layer, groups)) = plan.write(document, anchors) {
                    ids.extend(groups);
                    layer = Some(new_layer);
                }
            }
            Planned::Lbrn2(plan) => {
                if let Some(written) = plan.write(document, anchors) {
                    ids.extend(written.children);
                    layer = Some(written.layer);
                    page = Some(written.page.id);
                }
            }
        }
    }
    (ids, layer, page)
}

/// The commit label of an import of `planned` from `origin`: one kind names its step ("Paste
/// image", "Import image", "Import images", "Import SVG", "Import embroidery"), a mix "Import".
fn commit_label(planned: &[(String, Planned)], origin: ImportOrigin) -> &'static str {
    let count = |f: fn(&Planned) -> bool| planned.iter().filter(|(_, p)| f(p)).count();
    let images = count(|p| matches!(p, Planned::Image(_)));
    let embroidery = count(|p| matches!(p, Planned::Embroidery(_)));
    if planned.len() == 1 && count(|p| matches!(p, Planned::Lbrn2(_))) == 1 {
        return IMPORT_LBRN2_COMMIT_LABEL;
    }
    match (images, planned.len() - images - embroidery, embroidery) {
        (1, 0, 0) if matches!(origin, ImportOrigin::Paste | ImportOrigin::PastedFiles) => {
            PASTE_IMAGE_COMMIT_LABEL
        }
        (1, 0, 0) => IMPORT_IMAGE_COMMIT_LABEL,
        (_, 0, 0) => IMPORT_IMAGES_COMMIT_LABEL,
        (0, 1, 0) => IMPORT_SVG_COMMIT_LABEL,
        (0, 0, 1) => IMPORT_EMBROIDERY_COMMIT_LABEL,
        _ => IMPORT_COMMIT_LABEL,
    }
}
