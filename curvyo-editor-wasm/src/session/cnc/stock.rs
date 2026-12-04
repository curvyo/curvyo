//! The stock of the active CNC page in the session (`specs/0161-cnc-output` criteria 124 to 126,
//! `adrs.md` CN48, `ux-notes.md` 26): the Stock switch and its fields, the values kept while it
//! is off, the board under the page and its label.

use std::cell::RefCell;
use std::collections::HashMap;

use curvyo_cnc_core::{PROCESS_ID, STOCK_FIELD, Stock};
use curvyo_document_core::{DocumentVersion, ManufacturingSnapshot, NodeId, PageKind, Point};
use serde_json::{Value, json};

use super::super::Session;
use super::CncPage;

const STOCK_STEP: &str = "Stock";
const STOCK_LABEL: &str = "cnc_stock";
const EDIT_STOCK_STEP: &str = "Edit stock";
const EDIT_STOCK_LABEL: &str = "edit_cnc_stock";
/// The narrowest board, in device px, that carries its label (criterion 125).
const LABEL_MIN_DEVICE_PX: f64 = 80.0;

/// The fields of the Stock block in panel order (UX 26.1): key, label, width.
const FIELDS: [(&str, &str, u32); 6] = [
    ("width", "Width", 112),
    ("length", "Length", 112),
    ("x", "X", 112),
    ("y", "Y", 112),
    ("thickness", "Thickness", 228),
    ("into_bed", "Into the bed", 228),
];

/// The stock values of each CNC page while its Stock is off (UX N53): session state.
#[derive(Debug, Default)]
pub(in crate::session) struct KeptStock(HashMap<NodeId, Stock>);

/// One CNC page's board as drawn: its corners in document space, its label and its width.
#[derive(Debug, Clone, PartialEq)]
struct Board {
    corners: [Point; 4],
    label: String,
    width_mm: f64,
}

/// The boards of the CNC pages with Stock on by manufacturing, read once per document version
/// (a frame and the labels' poll read no manufacturing).
#[derive(Debug, Default)]
pub(in crate::session) struct StockBoards(
    RefCell<Option<(DocumentVersion, HashMap<NodeId, Board>)>>,
);

/// The page's stored stock and whether it was damaged (criterion 130).
pub(in crate::session) fn page_stock(
    manufacturing: &ManufacturingSnapshot,
    copy: &curvyo_cnc_core::CncCopy,
) -> (Option<Stock>, usize) {
    let value = manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{STOCK_FIELD}"));
    let (stock, damaged) = Stock::read(value, copy.values.work_area, copy.values.z_travel);
    (stock, usize::from(damaged))
}

fn value_of(stock: &Stock, key: &str) -> f64 {
    match key {
        "width" => stock.width.as_mm(),
        "length" => stock.length.as_mm(),
        "x" => stock.x.as_mm(),
        "y" => stock.y.as_mm(),
        "thickness" => stock.thickness.as_mm(),
        _ => stock.into_bed.as_mm(),
    }
}

impl CncPage {
    /// The deepest Depth a typed value may take: the Z travel, with Stock on at most Thickness
    /// plus Into the bed (criterion 126).
    pub(in crate::session) fn depth_limit_mm(&self) -> f64 {
        let z = self.max_depth_mm();
        self.stock.map_or(z, |s| s.depth_limit().as_mm().min(z))
    }

    /// The stock the switch turns on: the kept values, else the default (criterion 124).
    fn stock_or_default(&self, kept: &KeptStock) -> Stock {
        let v = &self.copy.values;
        self.stock
            .or_else(|| kept.0.get(&self.id).copied())
            .filter(|s| s.fits(v.work_area, v.z_travel))
            .unwrap_or_else(|| Stock::default_for(v.work_area, v.z_travel))
    }
}

impl Session {
    /// The Stock block of the active CNC page's Machine group (UX 26.1), `None` off one: the
    /// switch and, while it is on, each field's value and the range a typed value must meet.
    pub(in crate::session) fn cnc_stock_view(&self) -> Option<Value> {
        let page = self.active_cnc()?;
        let Some(stock) = page.stock else {
            return Some(json!({ "on": false, "fields": [] }));
        };
        let v = &page.copy.values;
        let fields: Vec<Value> = FIELDS
            .iter()
            .map(|&(key, label, width)| {
                // The bar's ends: what a typed value may take with the other values as they are.
                let max = match key {
                    "width" => v.work_area.width.as_mm() - stock.x.as_mm(),
                    "length" => v.work_area.height.as_mm() - stock.y.as_mm(),
                    "x" => v.work_area.width.as_mm() - stock.width.as_mm(),
                    "y" => v.work_area.height.as_mm() - stock.length.as_mm(),
                    "thickness" => v.z_travel.as_mm(),
                    _ => curvyo_cnc_core::MAX_INTO_BED_MM,
                };
                let min = match key {
                    "width" | "length" => 1.0,
                    "thickness" => 0.1,
                    _ => 0.0,
                };
                json!({ "key": key, "label": label, "width": width, "value": value_of(&stock, key), "min": min, "max": max })
            })
            .collect();
        Some(json!({ "on": true, "fields": fields }))
    }

    /// The Stock switch of the active CNC page (criterion 124): on writes the kept values or
    /// the default, off keeps them for the session (UX N53); one step "Stock". Whether it
    /// changed.
    pub fn set_cnc_stock(&mut self, on: bool) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if page.stock.is_some() == on {
            return false;
        }
        let value = if on {
            Some(
                page.stock_or_default(&self.manufacturing.cnc.kept_stock)
                    .write(),
            )
        } else {
            if let Some(stock) = page.stock {
                self.manufacturing.cnc.kept_stock.0.insert(page.id, stock);
            }
            None
        };
        self.write_stock(&page, value.as_ref(), STOCK_STEP, STOCK_LABEL)
    }

    /// Sets the stock field `field` (`width`, `length`, `x`, `y`, `thickness`, `into_bed`) of
    /// the active CNC page to the typed `text` (criterion 124), one step "Edit stock".
    ///
    /// # Errors
    /// The field message with its range ("X is 0 to 100 mm.") for a value that does not read or
    /// would put the stock outside the work area.
    pub fn edit_cnc_stock(&mut self, field: &str, text: &str) -> Result<bool, String> {
        let page = self.active_cnc().ok_or_else(String::new)?;
        let stock = page.stock.ok_or_else(String::new)?;
        let v = &page.copy.values;
        let edited = stock.edit(field, text, v.work_area, v.z_travel)?;
        if edited == stock {
            return Ok(false);
        }
        Ok(self.write_stock(
            &page,
            Some(&edited.write()),
            EDIT_STOCK_STEP,
            EDIT_STOCK_LABEL,
        ))
    }

    /// Writes the stock register of `page`: a register touches no node, so the drawing read is
    /// kept (criterion 131).
    fn write_stock(
        &mut self,
        page: &CncPage,
        value: Option<&Value>,
        step: &str,
        label: &str,
    ) -> bool {
        let id = page.id;
        self.recording_named(step.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(id, STOCK_FIELD, value, label)
                    .unwrap_or(false)
            })
        })
    }

    /// Calls `f` with the boards of every CNC page whose Stock is on, built on a new document
    /// version.
    fn with_stock_boards<R>(&self, f: impl FnOnce(&HashMap<NodeId, Board>) -> R) -> R {
        let cache = &self.manufacturing.cnc.stock_boards.0;
        let version = self.document.version();
        if cache.borrow().as_ref().is_none_or(|(v, _)| *v != version) {
            let boards = self
                .document
                .manufacturings()
                .iter()
                .filter(|m| m.process == PROCESS_ID)
                .filter_map(|m| {
                    let page = super::cnc_page(m)?;
                    let stock = page.stock?;
                    let board = Board {
                        corners: stock_corners(&page, &stock),
                        label: stock.label(page.material.as_deref()),
                        width_mm: stock.width.as_mm(),
                    };
                    Some((m.id, board))
                })
                .collect();
            *cache.borrow_mut() = Some((version, boards));
        }
        let held = cache.borrow();
        let empty = HashMap::new();
        f(held.as_ref().map_or(&empty, |(_, boards)| boards))
    }

    /// The boards of the CNC pages among `pages` whose Stock is on (criterion 125: in every
    /// view of the page), by the index of their page.
    pub(in crate::session) fn cnc_stock_boards(
        &self,
        pages: &[curvyo_document_core::Page],
    ) -> Vec<(usize, [Point; 4])> {
        let cnc: Vec<(usize, NodeId)> = pages
            .iter()
            .enumerate()
            .filter_map(|(index, p)| match &p.kind {
                PageKind::Output {
                    manufacturing,
                    process,
                } if process == PROCESS_ID => Some((index, *manufacturing)),
                _ => None,
            })
            .collect();
        if cnc.is_empty() || !self.process_enabled(PROCESS_ID) {
            return Vec::new();
        }
        self.with_stock_boards(|boards| {
            cnc.iter()
                .filter_map(|(index, id)| boards.get(id).map(|b| (*index, b.corners)))
                .collect()
        })
    }

    /// The active CNC page's stock as a board in page document space (criterion 125): its four
    /// corners from the front-left, `None` while Stock is off.
    pub(in crate::session) fn cnc_stock_corners(&self) -> Option<[Point; 4]> {
        let page = self.active_cnc()?;
        let stock = page.stock?;
        Some(stock_corners(&page, &stock))
    }

    /// The label of the active CNC page's board at its front-left corner, in canvas CSS px,
    /// while the board is at least 80 device px wide (criterion 125).
    pub(in crate::session) fn cnc_stock_label(&self) -> Option<(String, f64, f64)> {
        let super::super::Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        if !self.process_enabled(PROCESS_ID) {
            return None;
        }
        let board = self.with_stock_boards(|boards| boards.get(&id).cloned())?;
        let view = self.view();
        let device = view.scale() * self.device_pixel_ratio.max(f64::MIN_POSITIVE);
        if board.width_mm * device < LABEL_MIN_DEVICE_PX {
            return None;
        }
        let (x, y) = view.document_to_screen(board.corners[0]);
        Some((board.label, x, y))
    }

    /// The corners and centre of the active CNC page's board as snap points (UX N54).
    pub(in crate::session) fn cnc_stock_snap_points(&self) -> Vec<Point> {
        let Some(c) = self.cnc_stock_corners() else {
            return Vec::new();
        };
        let centre = Point::new(f64::midpoint(c[0].x, c[2].x), f64::midpoint(c[0].y, c[2].y));
        vec![c[0], c[1], c[2], c[3], centre]
    }
}

/// The board's corners in page document space: front-left, front-right, back-right, back-left.
fn stock_corners(page: &CncPage, stock: &Stock) -> [Point; 4] {
    let (o, h) = (page.page.origin, page.page.size.height.as_mm());
    let (x0, x1) = (stock.x.as_mm(), stock.x.as_mm() + stock.width.as_mm());
    let (y0, y1) = (stock.y.as_mm(), stock.y.as_mm() + stock.length.as_mm());
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point::new(o.x + x, o.y + h - y))
}
