//! The Pictures part of an unfolded Image row as the host reads it (`specs/cb8k-image-sharpen`
//! criteria 31, 32, 36; `ux-notes.md` §8.1, §8.4): one row per picture with its name and summary,
//! the open one marked, and the document's Stored results line once.

use curvyo_document_core::{AdjustOwner, NodeId};
use curvyo_laser_core::adjust::AdjustRegisters;
use curvyo_ui_core::{SummaryFacts, SummaryOwner, background_toggle_pressed, picture_summary};
use serde::Serialize;

use super::ai_view::BudgetView;
use super::picture_rows::PictureRow;

/// One picture row (`ux-notes.md` §8.1).
#[allow(clippy::struct_excessive_bools)] // independent row states, read by name
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PictureRowView {
    /// Line 1: the Layers name of the picture.
    pub name: String,
    /// Line 2: the summary (criterion 32); "Cannot be read" for an unreadable picture.
    pub summary: String,
    /// An Out of date AI result: the warning glyph before the summary.
    pub stale: bool,
    /// Whether the row can open (no chevron otherwise; a press only selects it).
    pub readable: bool,
    /// Whether it is the open row, whose block shows under it.
    pub open: bool,
    /// Reached through a placed page: Crop on the canvas is absent (criterion 34).
    pub placed: bool,
}

/// The Pictures part (criterion 31).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PicturesPartView {
    /// The list's accessible name, "Pictures in Image 1".
    pub name: String,
    /// The rows in Layers order.
    pub rows: Vec<PictureRowView>,
    /// "Stored results 120 MB of 512 MB" once, as the part's last line (criterion 32).
    pub stored_results: Option<BudgetView>,
}

/// The summary's owner of a picture shown by `owner`.
const fn summary_owner(owner: AdjustOwner) -> SummaryOwner {
    match owner {
        AdjustOwner::Image => SummaryOwner::Image,
        AdjustOwner::CloneFollowing => SummaryOwner::CloneFollowing,
        AdjustOwner::CloneOwn => SummaryOwner::CloneOwn,
    }
}

impl crate::session::Session {
    /// The summary of picture `id` and whether an AI result of it is out of date (criterion 32);
    /// `None` when it has no adjustments to show.
    pub(in crate::session) fn picture_summary(&self, id: NodeId) -> Option<(String, bool)> {
        let shown = self.document.shown_adjustments(id).ok()?;
        let registers = AdjustRegisters::read(&shown.adjustments);
        let text = picture_summary(SummaryFacts {
            preset: registers.preset,
            dither: registers.dither.mode,
            manual_steps: shown.adjustments.steps.len(),
            owner: summary_owner(shown.owner),
            no_background: background_toggle_pressed(&shown.adjustments.steps),
        });
        Some((text, !self.stale_rows_of(id, &registers).is_empty()))
    }

    /// The name a picture row shows, as its Layers row: the given or file name, else "Image" or
    /// "Clone" and the short id.
    fn picture_row_name(&self, row: &PictureRow) -> String {
        self.document
            .node_registers(row.node)
            .and_then(|r| r.name)
            .unwrap_or_else(|| {
                let clone = self.document.clone_links().contains_key(&row.node);
                let kind = if clone { "Clone" } else { "Image" };
                format!("{kind} {}", row.node.short_id())
            })
    }

    /// The Pictures part of Image operation `op` named `name` on the active laser page; `None`
    /// without a picture in it (the part is absent, criterion 31).
    pub(in crate::session) fn pictures_part_view(
        &self,
        op: NodeId,
        name: &str,
    ) -> Option<PicturesPartView> {
        let rows = self.picture_rows(op)?;
        let open = self
            .open_picture_row()
            .filter(|(at, _)| *at == op)
            .map(|(_, row)| row);
        let rows = rows
            .iter()
            .map(|row| {
                let readable = self.picture_readable(row.node);
                let (summary, stale) = if readable {
                    self.picture_summary(row.node).unwrap_or_default()
                } else {
                    ("Cannot be read".to_owned(), false)
                };
                PictureRowView {
                    name: self.picture_row_name(row),
                    summary,
                    stale,
                    readable,
                    open: open == Some(*row),
                    placed: row.placed,
                }
            })
            .collect();
        Some(PicturesPartView {
            name: format!("Pictures in {name}"),
            rows,
            stored_results: self.budget_view(),
        })
    }
}
