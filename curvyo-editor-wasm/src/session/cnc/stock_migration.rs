//! The open-time conversion of the old CNC stock record (`specs/5mrn-cnc-stock-on-canvas`
//! criterion 10, `adrs.md` ST4): a page that holds `x.curvyo.cnc.stock` and no stock object gets
//! a rectangle at the old place, named by the stock register, in one `migrate_format` commit
//! outside the undo history; beside a stock object the old record is only dropped.

use curvyo_cnc_core::{
    LEGACY_STOCK_FIELD, LegacyStock, PROCESS_ID, STOCK_OBJECT_FIELD, StockRegister,
};
use curvyo_document_core::{Document, MovePlan, MoveTarget, OperationError, Point, RectBounds};

use super::super::Session;

/// One old record to convert: its page and the board as it read; `None` on a page that already
/// has a stock object, whose old record is only dropped.
struct OldStock {
    manufacturing: curvyo_document_core::NodeId,
    board: Option<((Point, Point), LegacyStock)>,
}

/// The old records of `document`'s CNC pages.
fn old_stocks(document: &Document) -> Vec<OldStock> {
    let old_key = format!("x.{PROCESS_ID}.{LEGACY_STOCK_FIELD}");
    let new_key = format!("x.{PROCESS_ID}.{STOCK_OBJECT_FIELD}");
    document
        .manufacturings()
        .iter()
        .filter_map(|m| {
            let value = m.process_values.get(&old_key)?;
            let page = super::cnc_page(m)?;
            if m.process_values.contains_key(&new_key) {
                return Some(OldStock {
                    manufacturing: m.id,
                    board: None,
                });
            }
            let v = &page.copy.values;
            let stock = LegacyStock::read(value, v.work_area, v.z_travel);
            // Work mm through the page's front-left corner, as the board was drawn (Y up).
            let (o, h) = (page.page.origin, page.page.size.height.as_mm());
            let (x0, y0) = (stock.x.as_mm(), stock.y.as_mm());
            let (x1, y1) = (x0 + stock.width.as_mm(), y0 + stock.length.as_mm());
            Some(OldStock {
                manufacturing: m.id,
                board: Some((
                    (
                        Point::new(o.x + x0, o.y + h - y1),
                        Point::new(o.x + x1, o.y + h - y0),
                    ),
                    stock,
                )),
            })
        })
        .collect()
}

/// Converts `old` in `doc`: its rectangle at the back of the bottom layer named by the stock
/// register, then the old record removed, only once the register is written.
fn migrate_one(doc: &Document, old: &OldStock) -> Result<(), OperationError> {
    if let Some((corners, stock)) = &old.board {
        doc.manufacturing(old.manufacturing)
            .ok_or(OperationError::NoSuchManufacturing)?;
        let bottom = doc.children(None).into_iter().find(|&id| doc.is_layer(id));
        let rect = doc.create_rect(RectBounds::from_corners(corners.0, corners.1));
        // A refused move leaves the rectangle on top of its layer: still the stock, drawn first.
        let moved = doc.move_nodes(&MovePlan {
            nodes: vec![rect],
            target: MoveTarget::BackOf(bottom),
        });
        debug_assert!(
            moved.is_ok(),
            "a new rectangle moves to the back: {moved:?}"
        );
        let register = StockRegister {
            node: rect.to_text(),
            thickness: stock.thickness,
            into_bed: stock.into_bed,
        };
        doc.set_process_register(
            old.manufacturing,
            STOCK_OBJECT_FIELD,
            Some(&register.write()),
            "migrate_format",
        )?;
    }
    doc.set_process_register(
        old.manufacturing,
        LEGACY_STOCK_FIELD,
        None,
        "migrate_format",
    )?;
    Ok(())
}

impl Session {
    /// Converts every old stock record of the opened document (ST4), and drops one beside a stock
    /// object; a document without one gets no commit. On success the project opens clean.
    ///
    /// # Errors
    /// The first register write that failed; the records after it stay as they were and the
    /// project is not marked clean.
    pub(in crate::session) fn migrate_cnc_stock(&mut self) -> Result<(), OperationError> {
        let olds = old_stocks(&self.document);
        if olds.is_empty() {
            return Ok(());
        }
        let mut result = Ok(());
        self.document.migrate_format(|doc| {
            result = olds.iter().try_for_each(|old| migrate_one(doc, old));
        });
        result?;
        // The file opens clean, as after the format migrations of the open itself.
        self.saved = self.document.version();
        Ok(())
    }
}
