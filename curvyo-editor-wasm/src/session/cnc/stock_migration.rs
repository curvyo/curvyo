//! The open-time conversion of the old CNC stock record (`specs/5mrn-cnc-stock-on-canvas`
//! criterion 10, `adrs.md` ST4): a page that holds `x.curvyo.cnc.stock` and no stock object gets
//! a rectangle at the old place, named by the stock register, in one `migrate_format` commit
//! outside the undo history.

use curvyo_cnc_core::{
    LEGACY_STOCK_FIELD, LegacyStock, PROCESS_ID, STOCK_OBJECT_FIELD, StockRegister,
};
use curvyo_document_core::{Document, MovePlan, MoveTarget, Point, RectBounds};

use super::super::Session;

/// One old record to convert: its page and the board as it read.
struct OldStock {
    manufacturing: curvyo_document_core::NodeId,
    corners: (Point, Point),
    stock: LegacyStock,
}

/// The old records of `document`'s CNC pages that hold no stock object.
fn old_stocks(document: &Document) -> Vec<OldStock> {
    let old_key = format!("x.{PROCESS_ID}.{LEGACY_STOCK_FIELD}");
    let new_key = format!("x.{PROCESS_ID}.{STOCK_OBJECT_FIELD}");
    document
        .manufacturings()
        .iter()
        .filter(|m| !m.process_values.contains_key(&new_key))
        .filter_map(|m| {
            let value = m.process_values.get(&old_key)?;
            let page = super::cnc_page(m)?;
            let v = &page.copy.values;
            let stock = LegacyStock::read(value, v.work_area, v.z_travel);
            // Work mm through the page's front-left corner, as the board was drawn (Y up).
            let (o, h) = (page.page.origin, page.page.size.height.as_mm());
            let (x0, y0) = (stock.x.as_mm(), stock.y.as_mm());
            let (x1, y1) = (x0 + stock.width.as_mm(), y0 + stock.length.as_mm());
            Some(OldStock {
                manufacturing: m.id,
                corners: (
                    Point::new(o.x + x0, o.y + h - y1),
                    Point::new(o.x + x1, o.y + h - y0),
                ),
                stock,
            })
        })
        .collect()
}

impl Session {
    /// Converts every old stock record of the opened document (ST4). A document without one gets
    /// no commit.
    pub(in crate::session) fn migrate_cnc_stock(&mut self) {
        let olds = old_stocks(&self.document);
        if olds.is_empty() {
            return;
        }
        self.document.migrate_format(|doc| {
            let bottom = doc.children(None).into_iter().find(|&id| doc.is_layer(id));
            for old in &olds {
                let rect = doc.create_rect(RectBounds::from_corners(old.corners.0, old.corners.1));
                let _ = doc.move_nodes(&MovePlan {
                    nodes: vec![rect],
                    target: MoveTarget::BackOf(bottom),
                });
                let register = StockRegister {
                    node: rect.to_text(),
                    thickness: old.stock.thickness,
                    into_bed: old.stock.into_bed,
                };
                let _ = doc.set_process_register(
                    old.manufacturing,
                    STOCK_OBJECT_FIELD,
                    Some(&register.write()),
                    "migrate_format",
                );
                let _ = doc.set_process_register(
                    old.manufacturing,
                    LEGACY_STOCK_FIELD,
                    None,
                    "migrate_format",
                );
            }
        });
        // The file opens clean, as after the format migrations of the open itself.
        self.saved = self.document.version();
    }
}
