//! The Import button's session side (`specs/0058-bitmap-import` criteria 1 to 5, 13 to 15, 26;
//! `specs/0024-svg-import-export` UX notes, "Import button in the tool rail"): files are added
//! one by one (each read and decoded at once, so the host can show progress between them), each
//! routed by its content to the SVG import or the image import (an embroidery file and a
//! `LightBurn` project by their extension), and the batch is committed as one step and selected
//! (`super::import_commit`).

use std::sync::Arc;

use curvyo_embroidery_core::OutputFormat;

use curvyo_document_core::{AssetError, ImageInsertError, Point};
use curvyo_ui_core::SvgDrawing;
use curvyo_ui_core::{
    FileKind, ImageTarget, PlannedImage, SvgImport, SvgPlacement, UNSUPPORTED_FILE_NOTICE,
    batch_failures_notice, failure_notice, file_kind, import_layer_name, plan_image_import,
    project_full_reason, read_svg_drawing, skipped_notice,
};

use super::Session;
use super::embroidery::import::EmbroideryPlan;
use super::lbrn2_import::{Lbrn2Plan, is_lbrn2_name};

/// The most files one import takes (criterion 5).
pub const MAX_IMPORT_FILES: usize = 20;

/// One file read for the import.
pub(super) enum Planned {
    Image(PlannedImage),
    /// An embroidery file read and laid out (`specs/0160-embroidery` criteria 134 to 139).
    Embroidery(Box<EmbroideryPlan>),
    /// A `LightBurn` project read, converted once the faces of its texts are loaded
    /// (`specs/0179-lbrn2-import`).
    Lbrn2(Box<Lbrn2Plan>),
    Svg {
        layer_name: String,
        /// The drawing read, converted once the faces of its texts are loaded.
        drawing: Box<SvgDrawing>,
        /// The point its box is centred on.
        centre: Point,
        /// The content, once converted.
        import: Option<SvgImport>,
    },
}

/// The way bytes came into an import (`specs/0087-image-clipboard-and-drop` `adrs.md` decision
/// 3): it picks only the History name and the name of a file that has none; decoder, limits,
/// notices and the one step are the same for all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImportOrigin {
    /// The Import button or Ctrl+I.
    #[default]
    Picker,
    /// Files dropped on the canvas.
    Drop,
    /// Ctrl+V: one image from the clipboard; a drawing is not pasted (criterion 5).
    Paste,
    /// Ctrl+V of files the clipboard named as local paths, read by the host (criterion 6, lead
    /// decision 2026-10-29): placed as a paste, an SVG comes in as Import SVG brings it.
    PastedFiles,
}

impl ImportOrigin {
    /// The name of a file the origin gives without one: "Pasted image" for a paste (criterion 2),
    /// "Dropped image" for dropped image data (criterion 20).
    fn file_name(self, given: &str) -> &str {
        if !given.trim().is_empty() {
            return given;
        }
        match self {
            Self::Paste | Self::PastedFiles => PASTED_IMAGE_NAME,
            Self::Drop => DROPPED_IMAGE_NAME,
            Self::Picker => given,
        }
    }
}

/// The name of a pasted image whose clipboard data has no file name (criterion 2).
pub const PASTED_IMAGE_NAME: &str = "Pasted image";

/// The name of dropped image data that has no file name (criterion 20).
pub const DROPPED_IMAGE_NAME: &str = "Dropped image";

/// The notice of an import refused in a read-only entered group (`specs/0111` criterion 11).
pub(super) const READ_ONLY_IMPORT_NOTICE: &str = "Read-only: press Esc to leave the group first.";

/// The files of an import being added.
#[derive(Default)]
pub(super) struct ImportBatch {
    origin: ImportOrigin,
    target: Option<ImageTarget>,
    planned: Vec<(String, Planned)>,
    /// The file name and reason of each file that cannot be imported, in order.
    failed: Vec<(String, String)>,
    /// The error dialog's sentence of each `LightBurn` project refused (`specs/0179` criteria 1,
    /// 13): not a notice, a dialog.
    refused: Vec<String>,
    /// How many files were offered, the skipped ones included.
    chosen: usize,
    /// The page's memo of the last Ctrl+C (`specs/0114` criterion 14, ADR 0061 §8): the copied
    /// picture's fingerprint and its trace mask, for a paste of one image.
    paste_mask: Option<(String, curvyo_document_core::TraceMask)>,
}

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    /// How many objects came in, selected.
    pub imported: usize,
    /// The notice, lines separated by `\n`; empty for none.
    pub notice: String,
    /// Whether the notice reports a failure (an alert, 5 s).
    pub alert: bool,
    /// The faces of an SVG's texts are loading: nothing changed, call again
    /// (`specs/0024-svg-import-export` criterion 106).
    pub waiting: bool,
    /// The error dialog's sentence of a `LightBurn` project that gives no project; empty for
    /// none (`specs/0179` `ux-notes.md` section 2).
    pub error: String,
    /// The report of a `LightBurn` import with something to act on, lines separated by `\n`;
    /// empty after a clean import (`ux-notes.md` section 3).
    pub report: String,
}

impl Session {
    /// Starts an import aimed at `drop` (a point on the canvas, in screen pixels), or at the view
    /// centre without one (criteria 4 and 12). Discards an unfinished one.
    pub fn import_begin(&mut self, drop: Option<(f64, f64)>) {
        let origin = if drop.is_some() {
            ImportOrigin::Drop
        } else {
            ImportOrigin::Picker
        };
        self.import_begin_from(origin, drop);
    }

    /// Starts an import from `origin` centred on `at` (a point on the canvas in screen pixels, with
    /// the clamp of a drop) or, without one, on the view centre. A paste takes the pointer's last
    /// point over the canvas (`specs/0087-image-clipboard-and-drop` criterion 2). Discards an
    /// unfinished one.
    pub fn import_begin_from(&mut self, origin: ImportOrigin, at: Option<(f64, f64)>) {
        let target = match at {
            Some((x, y)) => ImageTarget::Drop(self.screen_to_document(x, y)),
            None => ImageTarget::ViewCentre(self.import_view_centre()),
        };
        self.import = Some(ImportBatch {
            origin,
            target: Some(target),
            ..ImportBatch::default()
        });
    }

    /// The page's memo of the last Ctrl+C for this paste (`specs/0114` criterion 14, ADR 0061 §8):
    /// when the import's one picture decodes to `fingerprint`, the image gets `mask` (the copied
    /// image's trace mask as JSON) in the paste's step. Anything that is not a mask is ignored.
    pub fn set_import_trace_mask(&mut self, fingerprint: &str, mask: &str) {
        let Some(batch) = self.import.as_mut() else {
            return;
        };
        batch.paste_mask = serde_json::from_str(mask)
            .ok()
            .and_then(|value| curvyo_document_core::TraceMask::from_json(&value))
            .map(|mask| (fingerprint.to_owned(), mask));
    }

    /// Remembers a file of the import that the host did not read because it is `bytes` long, over
    /// the import's file limit: it is refused with the limit's notice (criterion 16). Files past
    /// the 20th are skipped.
    pub fn import_add_too_large(&mut self, file_name: &str, bytes: u64) {
        let Some(batch) = self.import.as_mut() else {
            return;
        };
        let file_name = batch.origin.file_name(file_name).to_owned();
        batch.chosen += 1;
        if batch.planned.len() + batch.failed.len() >= MAX_IMPORT_FILES {
            return;
        }
        let reason =
            curvyo_ui_core::failure_reason(curvyo_image_core::ImageError::FileTooLarge { bytes });
        batch.failed.push((file_name, reason));
    }

    /// Reads one file of the import begun by [`Session::import_begin`]: an embroidery file (by
    /// its extension, `specs/0160-embroidery` criterion 134) read and laid out, an image decoded,
    /// an SVG parsed, anything else remembered as refused. Files past the 20th are skipped.
    pub fn import_add(&mut self, bytes: &[u8], file_name: &str) {
        if is_lbrn2_name(file_name) {
            self.import_add_lbrn2(bytes, file_name);
            return;
        }
        if let Some(format) = OutputFormat::of_file_name(file_name) {
            self.import_add_embroidery(format, bytes, file_name);
            return;
        }
        let page = self.active_page().size;
        let Some(batch) = self.import.as_mut() else {
            return;
        };
        let file_name = batch.origin.file_name(file_name);
        batch.chosen += 1;
        if batch.planned.len() + batch.failed.len() >= MAX_IMPORT_FILES {
            return;
        }
        let target = batch
            .target
            .unwrap_or(ImageTarget::ViewCentre(Point::new(0.0, 0.0)));
        let index = batch.planned.len();
        let kind = match (batch.origin, file_kind(bytes)) {
            (ImportOrigin::Paste, FileKind::Svg) => FileKind::Other,
            (_, kind) => kind,
        };
        let planned = match kind {
            FileKind::Image => plan_image_import(Arc::from(bytes), file_name, page, target, index)
                .map(Planned::Image),
            FileKind::Svg => {
                let (ImageTarget::ViewCentre(centre) | ImageTarget::Drop(centre)) = target;
                #[allow(clippy::cast_precision_loss)]
                let step = curvyo_ui_core::STAGGER_MM * index as f64;
                read_svg_drawing(bytes).map(|drawing| Planned::Svg {
                    layer_name: import_layer_name(file_name),
                    drawing: Box::new(drawing),
                    centre: Point::new(centre.x + step, centre.y + step),
                    import: None,
                })
            }
            FileKind::Project | FileKind::Other => Err(UNSUPPORTED_FILE_NOTICE.to_owned()),
        };
        match planned {
            Ok(planned) => batch.planned.push((file_name.to_owned(), planned)),
            Err(reason) => batch.failed.push((file_name.to_owned(), reason)),
        }
    }

    /// [`Session::import_add`] of a `LightBurn` project (`specs/0179` criterion 1): read now, a
    /// refusal kept for the error dialog.
    fn import_add_lbrn2(&mut self, bytes: &[u8], file_name: &str) {
        let Some(batch) = self.import.as_ref() else {
            return;
        };
        if batch.planned.len() + batch.failed.len() + batch.refused.len() >= MAX_IMPORT_FILES {
            if let Some(batch) = self.import.as_mut() {
                batch.chosen += 1;
            }
            return;
        }
        let read = curvyo_laser_core::lbrn2::read_lbrn2(bytes);
        let plan = read
            .as_ref()
            .ok()
            .map(|project| self.plan_lbrn2(project.clone(), file_name));
        let Some(batch) = self.import.as_mut() else {
            return;
        };
        batch.chosen += 1;
        match (plan, read) {
            (Some(plan), _) => batch
                .planned
                .push((file_name.to_owned(), Planned::Lbrn2(Box::new(plan)))),
            (None, Err(error)) => batch
                .refused
                .push(curvyo_ui_core::lbrn2_refusal_text(file_name, &error)),
            (None, Ok(_)) => {}
        }
    }

    /// [`Session::import_add`] of an embroidery file: laid out on the embroidery page, or centred
    /// on the drop point or the view centre on another (`ux-notes.md` 25.1).
    fn import_add_embroidery(&mut self, format: OutputFormat, bytes: &[u8], file_name: &str) {
        let Some(batch) = self.import.as_ref() else {
            return;
        };
        let full = batch.planned.len() + batch.failed.len() >= MAX_IMPORT_FILES;
        let (ImageTarget::ViewCentre(centre) | ImageTarget::Drop(centre)) = batch
            .target
            .unwrap_or(ImageTarget::ViewCentre(Point::new(0.0, 0.0)));
        let plan = (!full).then(|| self.plan_embroidery(format, bytes, file_name, centre));
        let Some(batch) = self.import.as_mut() else {
            return;
        };
        batch.chosen += 1;
        match plan {
            Some(Ok(plan)) => batch
                .planned
                .push((file_name.to_owned(), Planned::Embroidery(Box::new(plan)))),
            Some(Err(notice)) => batch.failed.push((file_name.to_owned(), notice)),
            None => {}
        }
    }

    /// Commits the import begun by [`Session::import_begin`] as one step ("Import image",
    /// "Import images", "Import SVG" or, mixed, "Import"), selects everything new with the Select
    /// tool, and returns its notice. Nothing is written when nothing could be read. While the
    /// faces of an SVG's texts load, it changes nothing and says it waits (unless `force`d, when
    /// a text without any face is left out); the host calls again.
    pub fn import_finish(&mut self, force: bool) -> ImportOutcome {
        let Some(mut batch) = self.import.take() else {
            return ImportOutcome {
                imported: 0,
                notice: String::new(),
                alert: false,
                waiting: false,
                error: String::new(),
                report: String::new(),
            };
        };
        if self.in_read_only_group() {
            return ImportOutcome {
                imported: 0,
                notice: READ_ONLY_IMPORT_NOTICE.to_owned(),
                alert: true,
                waiting: false,
                error: String::new(),
                report: String::new(),
            };
        }
        let ready = batch.planned.iter().all(|(_, planned)| match planned {
            Planned::Svg { drawing, .. } => self.svg_faces_ready(drawing),
            Planned::Lbrn2(plan) => self.lbrn2_faces_ready(&plan.project),
            Planned::Image(_) | Planned::Embroidery(_) => true,
        });
        if !ready && !force {
            self.import = Some(batch);
            return ImportOutcome {
                imported: 0,
                notice: String::new(),
                alert: false,
                waiting: true,
                error: String::new(),
                report: String::new(),
            };
        }
        self.convert_planned(&mut batch);
        let images: Vec<_> = batch
            .planned
            .iter()
            .filter_map(|(_, planned)| match planned {
                Planned::Image(image) => Some(image.image.clone()),
                Planned::Svg { .. } | Planned::Embroidery(_) | Planned::Lbrn2(_) => None,
            })
            .collect();
        if let Err(ImageInsertError::Assets(AssetError::ProjectFull { adds })) =
            self.document.check_images(&images)
        {
            let reason = project_full_reason(adds);
            batch.planned.retain(|(name, planned)| match planned {
                Planned::Image(_) => {
                    batch.failed.push((name.clone(), reason.clone()));
                    false
                }
                Planned::Svg { .. } | Planned::Embroidery(_) | Planned::Lbrn2(_) => true,
            });
        }
        let ids = self.commit_import(&batch.planned, batch.origin, batch.paste_mask.as_ref());
        let notice = batch_notice(&batch, ids.len());
        let report = if ids.is_empty() {
            Vec::new()
        } else {
            lbrn2_report(&batch.planned)
        };
        ImportOutcome {
            imported: ids.len(),
            alert: !batch.failed.is_empty(),
            notice,
            waiting: false,
            error: batch.refused.first().cloned().unwrap_or_default(),
            report: report.join("\n"),
        }
    }

    /// Converts every SVG of `batch` with the loaded faces; one that brings in nothing becomes a
    /// failure with the notice of criterion 8.
    fn convert_planned(&mut self, batch: &mut ImportBatch) {
        let mut failed = Vec::new();
        for (name, planned) in &mut batch.planned {
            if let Planned::Lbrn2(plan) = planned {
                self.convert_lbrn2(plan);
                if plan.import.as_ref().is_none_or(|i| i.leaves == 0) {
                    failed.push((name.clone(), curvyo_ui_core::nothing_imported_notice(name)));
                }
            }
            if let Planned::Svg {
                drawing,
                centre,
                import,
                ..
            } = planned
            {
                let converted = self.convert_svg(drawing, SvgPlacement::CentredOn(*centre));
                if converted.leaves == 0 {
                    failed.push((name.clone(), curvyo_ui_core::nothing_imported_notice(name)));
                }
                *import = Some(converted);
            }
        }
        batch.planned.retain(|(_, planned)| match planned {
            Planned::Svg { import, .. } => import.as_ref().is_some_and(|i| i.leaves > 0),
            Planned::Lbrn2(plan) => plan.import.as_ref().is_some_and(|i| i.leaves > 0),
            Planned::Image(_) | Planned::Embroidery(_) => true,
        });
        batch.failed.extend(failed);
    }

    /// The centre of the visible canvas in document millimetres, or the page's centre when the
    /// canvas has no size yet.
    fn import_view_centre(&self) -> Point {
        let (width, height) = self.viewport.canvas_size();
        if width > 0.0 && height > 0.0 {
            return self.viewport_centre();
        }
        let page = self.active_page();
        Point::new(
            page.origin.x + page.size.width.as_mm() / 2.0,
            page.origin.y + page.size.height.as_mm() / 2.0,
        )
    }
}

/// The report lines of the `LightBurn` projects of an import (`specs/0179` `ux-notes.md`
/// section 3).
fn lbrn2_report(planned: &[(String, Planned)]) -> Vec<String> {
    planned
        .iter()
        .filter_map(|(_, p)| match p {
            Planned::Lbrn2(plan) => plan.import.as_ref().map(|i| i.report.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The one notice of a finished import (criteria 5, 10, 18, 24, 26; UX notes "Notices").
fn batch_notice(batch: &ImportBatch, imported: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    match (batch.chosen, batch.failed.as_slice()) {
        (1, [(name, reason)]) => lines.push(failure_notice(name, reason)),
        (_, [(_, reason), ..]) => lines.push(batch_failures_notice(batch.failed.len(), reason)),
        _ => {}
    }
    if batch.chosen > MAX_IMPORT_FILES {
        lines.push(skipped_notice(batch.planned.len(), batch.chosen));
    }
    if imported > 0
        && batch.chosen == 1
        && let Some((_, Planned::Image(image))) = batch.planned.first()
    {
        lines.extend(image.lines.iter().cloned());
    }
    lines.join("\n")
}
