//! The Style tab's read-only pointer to where a picture burns, and its jump (`specs/cb8k-image-sharpen`
//! criterion 37, `ux-notes.md` §8.6): the summary, the Image operations that hold the picture on
//! every laser page, and the one press that opens its row there.

use curvyo_document_core::NodeId;
use serde::Serialize;

use super::picture_rows::PictureRow;
use crate::session::operations::index::page_leaves_uncached;
use crate::session::sketch::Workbench;
use crate::session::{Session, Tool};

/// The line of a picture in no Image operation.
pub(super) const NOT_IN_OPERATION: &str = "Not in an Image operation";

/// The jump button under the pointer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PointerButtonView {
    /// "Show on laser page" on another page, "Show in Operations" on the target's laser page.
    pub text: &'static str,
    /// "Show in Image 1 on Laser 1".
    pub name: String,
}

/// The read-only Adjustments group of the Style tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PointerView {
    /// The summary (criterion 32).
    pub summary: String,
    /// An Out of date AI result: the warning glyph before the summary.
    pub stale: bool,
    /// Where it burns: "Image 1 on Laser 1", "Image 1" on that page, " and 2 more", or "Not in an
    /// Image operation".
    pub line: String,
    /// The jump; `None` while the picture is in no Image operation.
    pub button: Option<PointerButtonView>,
}

/// One Image operation that holds the picture.
#[derive(Debug, Clone)]
struct Place {
    page: String,
    page_name: String,
    active: bool,
    op: NodeId,
    op_name: String,
    row: PictureRow,
}

impl Session {
    /// Whether a row of `row` shows picture `id`: directly, or through a clone of it.
    fn row_shows(&self, row: &PictureRow, id: NodeId) -> bool {
        row.node == id
            || self
                .document
                .clone_links()
                .get(&row.node)
                .is_some_and(|(origin, _)| *origin == id)
    }

    /// Every Image operation that holds picture `id`, in page order then Operations-list order.
    fn picture_places(&self, id: NodeId) -> Vec<Place> {
        let active = self.active_manufacturing().map(|m| m.id);
        let mut places = Vec::new();
        for page in self.document.pages() {
            let Some(manufacturing) = page
                .kind
                .manufacturing()
                .and_then(|m| self.document.manufacturing(m))
                .filter(|m| m.process == curvyo_laser_core::PROCESS_ID)
                .filter(|m| self.process_enabled(&m.process))
            else {
                continue;
            };
            let here = active == Some(manufacturing.id);
            let leaves = if here {
                self.output_leaves(&manufacturing).to_vec()
            } else {
                page_leaves_uncached(self, &manufacturing)
            };
            let operations = self
                .document
                .operations(manufacturing.id)
                .unwrap_or_default();
            for (op, rows) in self.page_pictures(&manufacturing, &leaves) {
                let Some(row) = rows.into_iter().find(|r| self.row_shows(r, id)) else {
                    continue;
                };
                places.push(Place {
                    page: page.id.clone(),
                    page_name: page.name.clone(),
                    active: here,
                    op,
                    op_name: operations
                        .iter()
                        .find(|o| o.id == op)
                        .map(|o| o.name.clone())
                        .unwrap_or_default(),
                    row,
                });
            }
        }
        places
    }

    /// Whether the document has a laser page.
    fn has_laser_page(&self) -> bool {
        self.document
            .manufacturings()
            .iter()
            .any(|m| m.process == curvyo_laser_core::PROCESS_ID && m.page.is_some())
    }

    /// The pointer of the Style tab (criterion 37): exactly one image or image clone selected with
    /// the Select tool on a drawing, sketch or laser page, while the document has a laser page or
    /// the picture has adjustments; `None` otherwise.
    pub fn adjust_pointer_view(&self) -> Option<PointerView> {
        if self.tool != Tool::Select {
            return None;
        }
        let page_fits = match self.workbench() {
            Workbench::Vector | Workbench::Sketch => true,
            Workbench::Manufacturing(_) => self.active_manufacturing().is_some(),
        };
        let id = self.selected_adjust_picture().filter(|_| page_fits)?;
        let shown = self.document.shown_adjustments(id).ok()?;
        if !self.has_laser_page() && curvyo_ui_core::is_default_adjustments(&shown.adjustments) {
            return None;
        }
        let (summary, stale) = self.picture_summary(id)?;
        let places = self.picture_places(id);
        let Some(first) = places.first() else {
            return Some(PointerView {
                summary,
                stale,
                line: NOT_IN_OPERATION.to_owned(),
                button: None,
            });
        };
        let mut line = if first.active {
            first.op_name.clone()
        } else {
            format!("{} on {}", first.op_name, first.page_name)
        };
        if places.len() > 1 {
            line = format!("{line} and {} more", places.len() - 1);
        }
        Some(PointerView {
            summary,
            stale,
            line,
            button: Some(PointerButtonView {
                text: if first.active {
                    "Show in Operations"
                } else {
                    "Show on laser page"
                },
                name: format!("Show in {} on {}", first.op_name, first.page_name),
            }),
        })
    }

    /// A press on the pointer's button (criterion 37), no history step: activates the first Image
    /// operation's laser page without moving the view, shows the Operations tab, unfolds the row,
    /// opens the picture's row and selects its placement there. The operation, for the host to
    /// bring its row into view and focus the picture row; `None` when it went nowhere.
    pub fn show_picture_in_operations(&mut self) -> Option<NodeId> {
        let id = self.selected_adjust_picture()?;
        let place = self.picture_places(id).into_iter().next()?;
        if !place.active && !self.activate_page_in_place(&place.page) {
            return None;
        }
        let _ = self.press_panel_tab("operations");
        if !self.reveal_operation_row(place.op) {
            return None;
        }
        self.selection.set(&[place.row.place]);
        self.open_row(place.op, Some(place.row));
        Some(place.op)
    }
}
