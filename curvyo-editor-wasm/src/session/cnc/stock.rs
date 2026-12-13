//! The stock of the CNC pages in the session (`specs/5mrn-cnc-stock-on-canvas` criteria 2, 4, 6
//! and 7, `adrs.md` ST1, ST6): each page's stock register resolved to its object's outline once
//! per document version, the board drawn from it and its label.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_cnc_core::{PROCESS_ID, STOCK_OBJECT_FIELD, Stock, StockRegion, StockRegister};
use curvyo_document_core::{
    Affine, DocumentVersion, ManufacturingSnapshot, NodeId, ObjectSnapshot, PageKind, Point, Vec2,
};
use curvyo_ui_core::{Reach, object_bounds};

use super::super::Session;
use super::CncPage;

/// The narrowest board, in device px, that carries its label (`0161` criterion 125).
const LABEL_MIN_DEVICE_PX: f64 = 80.0;
/// The notice of a stored thickness out of range (criterion 10, UX section 6).
pub(in crate::session) const THICKNESS_NOTICE: &str =
    "Stock thickness was out of range. It is now 10 mm.";
/// The warn check of a stock object that is no closed shape any more (ST1).
pub(in crate::session) const NOT_CLOSED_TEXT: &str = "The stock is not a closed shape.";

/// One CNC page's stock as read: its object and, when the object is a live closed own item of
/// the page, the stock and its board.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct PageStock {
    /// The object the register names.
    pub(in crate::session) node: NodeId,
    /// The stock, `None` while the object is gone, off the page or not closed.
    pub(in crate::session) stock: Option<Stock>,
    /// The board's rings in document space.
    rings: Vec<Vec<Point>>,
    /// The label's anchor in document space (criterion 7).
    anchor: Point,
    /// The board's width along X, in mm.
    width_mm: f64,
    /// The label, "Plywood · 18 mm".
    label: String,
    /// What the read found beside the stock.
    pub(in crate::session) facts: StockFacts,
    /// How many stored values read as their defaults (criterion 10).
    pub(in crate::session) damaged: usize,
}

/// What a stock's read found beside the stock itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::session) struct StockFacts {
    /// The object is live on the page but no closed shape (the warn check of ST1).
    pub(in crate::session) not_closed: bool,
    /// The stored thickness was out of range (criterion 10's notice).
    pub(in crate::session) thickness_damaged: bool,
}

/// The cached stocks and the document version they were read at.
type Cached = Option<(DocumentVersion, Arc<HashMap<NodeId, PageStock>>)>;

/// The CNC pages' stocks by manufacturing, read once per document version.
#[derive(Debug, Default)]
pub(in crate::session) struct StockBoards(RefCell<Cached>);

/// The node the stock register of `manufacturing` names, read or not (ST2's guard: that node is
/// never an item of an operation).
pub(in crate::session) fn register_node(manufacturing: &ManufacturingSnapshot) -> Option<NodeId> {
    if manufacturing.process != PROCESS_ID {
        return None;
    }
    manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{STOCK_OBJECT_FIELD}"))?
        .get("node")?
        .as_str()
        .and_then(NodeId::from_text)
}

/// The stored register of `page`'s manufacturing as read on its machine.
pub(in crate::session) fn page_register(
    manufacturing: &ManufacturingSnapshot,
    page: &CncPage,
) -> Option<curvyo_cnc_core::StockRead> {
    let value = manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{STOCK_OBJECT_FIELD}"))?;
    StockRegister::read(value, page.copy.values.z_travel)
}

impl CncPage {
    /// The deepest Depth a typed value may take: the Z travel, with a stock at most Thickness
    /// plus Into the bed (`0161` criterion 126).
    pub(in crate::session) fn depth_limit_mm(&self) -> f64 {
        let z = self.max_depth_mm();
        self.stock
            .as_ref()
            .map_or(z, |s| s.depth_limit().as_mm().min(z))
    }
}

impl Session {
    /// Every CNC page's stock by manufacturing, built on a new document version.
    pub(in crate::session) fn page_stocks(&self) -> Arc<HashMap<NodeId, PageStock>> {
        let cache = &self.manufacturing.cnc.stock_boards.0;
        let version = self.document.version();
        if let Some((v, stocks)) = cache.borrow().as_ref()
            && *v == version
        {
            return Arc::clone(stocks);
        }
        let stocks: Arc<HashMap<NodeId, PageStock>> = Arc::new(
            self.document
                .manufacturings()
                .iter()
                .filter_map(|m| Some((m.id, self.read_page_stock(m)?)))
                .collect(),
        );
        *cache.borrow_mut() = Some((version, Arc::clone(&stocks)));
        stocks
    }

    /// The stock of `manufacturing`, `None` without a register.
    fn read_page_stock(&self, manufacturing: &ManufacturingSnapshot) -> Option<PageStock> {
        let page = super::cnc_page(manufacturing)?;
        let read = page_register(manufacturing, &page)?;
        let node = NodeId::from_text(&read.register.node)?;
        let damaged = usize::from(read.thickness_damaged) + usize::from(read.into_bed_damaged);
        let mut out = PageStock {
            node,
            stock: None,
            rings: Vec::new(),
            anchor: Point::new(0.0, 0.0),
            width_mm: 0.0,
            label: String::new(),
            facts: StockFacts {
                not_closed: false,
                thickness_damaged: read.thickness_damaged,
            },
            damaged,
        };
        let drawing = self.document_read();
        let Some(object) = drawing.leaves.iter().find(|o| o.id() == node) else {
            return Some(out);
        };
        if !self.page_membership().is_member(
            &page.page,
            node,
            object_bounds(object),
            Reach::Touches,
        ) {
            return Some(out);
        }
        let (o, h) = (page.page.origin, page.page.size.height.as_mm());
        let map = Affine::translation(Vec2::new(-o.x, -o.y));
        let outlines = match object {
            ObjectSnapshot::Path(_) | ObjectSnapshot::Primitive(_) => {
                super::super::output::leaf_geometry(object, map)
                    .map(|g| super::job::outlines_of(&g))
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let Some(region) = StockRegion::from_outlines(&outlines, h) else {
            out.facts.not_closed = true;
            return Some(out);
        };
        let to_doc = |p: Point| Point::new(o.x + p.x, o.y + h - p.y);
        out.rings = region
            .rings()
            .iter()
            .map(|r| r.iter().copied().map(to_doc).collect())
            .collect();
        out.anchor = to_doc(region.label_anchor());
        let (lo, hi) = region.bounds();
        out.width_mm = hi.x - lo.x;
        let stock = Stock {
            region,
            thickness: read.register.thickness,
            into_bed: read.register.into_bed,
        };
        out.label = stock.label(page.material.as_deref());
        out.stock = Some(stock);
        Some(out)
    }

    /// The objects that are a CNC page's stock now (live, closed and on their page).
    pub(in crate::session) fn stock_nodes(&self) -> HashSet<NodeId> {
        if !self.process_enabled(PROCESS_ID) {
            return HashSet::new();
        }
        self.page_stocks()
            .values()
            .filter(|s| s.stock.is_some())
            .map(|s| s.node)
            .collect()
    }

    /// The objects that are a CNC page's stock now, for the Layers rows (criterion 2).
    #[must_use]
    pub fn stock_object_ids(&self) -> Vec<NodeId> {
        let mut ids: Vec<NodeId> = self.stock_nodes().into_iter().collect();
        ids.sort_by_key(|id| id.full_id());
        ids
    }

    /// The stock of the CNC page `manufacturing`.
    pub(in crate::session) fn cnc_page_stock(&self, manufacturing: NodeId) -> Option<PageStock> {
        self.page_stocks().get(&manufacturing).cloned()
    }

    /// The boards of the CNC pages among `pages` with a stock (`0161` criterion 125: in every
    /// view of the page), by the index of their page: the rings in document space.
    pub(in crate::session) fn cnc_stock_boards(
        &self,
        pages: &[curvyo_document_core::Page],
    ) -> Vec<(usize, Vec<Vec<Point>>)> {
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
        let stocks = self.page_stocks();
        let hidden = &self.document_read().visible;
        cnc.iter()
            .filter_map(|(index, id)| {
                let s = stocks.get(id).filter(|s| s.stock.is_some())?;
                // A hidden layer hides the board too (ST2).
                hidden
                    .iter()
                    .any(|o| o.id() == s.node)
                    .then(|| (*index, s.rings.clone()))
            })
            .collect()
    }

    /// The label of the active CNC page's board at its anchor, in canvas CSS px, while the board
    /// is at least 80 device px wide (criterion 7).
    pub(in crate::session) fn cnc_stock_label(&self) -> Option<(String, f64, f64)> {
        let super::super::Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        if !self.process_enabled(PROCESS_ID) {
            return None;
        }
        let board = self.cnc_page_stock(id).filter(|s| s.stock.is_some())?;
        let view = self.view();
        let device = view.scale() * self.device_pixel_ratio.max(f64::MIN_POSITIVE);
        if board.width_mm * device < LABEL_MIN_DEVICE_PX {
            return None;
        }
        let (x, y) = view.document_to_screen(board.anchor);
        Some((board.label, x, y))
    }
}
