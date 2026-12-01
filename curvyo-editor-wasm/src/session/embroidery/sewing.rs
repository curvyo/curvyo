//! The sewing records of an embroidery page (`specs/0160-embroidery` criteria 106 to 111, 116,
//! `adrs.md` EM28, EM29, EM32): each item's start points, directions and fill markers, read from
//! its operation's registers into the plan; a damaged record reads as Automatic and is counted.

use std::collections::{BTreeMap, HashMap};

use curvyo_document_core::own_entries::read_entry_register;
use curvyo_document_core::own_fill_ends::read_fill_ends;
use curvyo_document_core::{ItemRecord, NodeId, OperationSnapshot};
use curvyo_embroidery_core::{ItemSewing, PlanItem, SewingOrder, TenthMm, area_bounds};
use serde_json::Value;

use super::super::Session;
use super::super::operations::index::IndexedLeaf;
use super::EmbroideryPage;
use super::centres::{in_box, target_key};

/// The page register of Trim over (criterion 111).
pub(in crate::session) const TRIM_OVER_FIELD: &str = "trim_over_mm";
/// Trim over's range in mm (criterion 111).
const TRIM_OVER_MM: (f64, f64) = (1.0, 50.0);

/// The `entry.<key>` and `fill_ends.<key>` registers of a page's operations, by operation and
/// item key text.
#[derive(Debug, Default)]
pub(in crate::session) struct SewingRecords {
    entries: HashMap<NodeId, BTreeMap<String, Value>>,
    fill_ends: HashMap<NodeId, BTreeMap<String, Value>>,
}

impl EmbroideryPage {
    /// The order settings of operation `op` (criteria 109 to 111) and how many were damaged.
    pub(in crate::session) fn sewing_of(op: &OperationSnapshot) -> (SewingOrder, usize) {
        op.settings
            .as_ref()
            .and_then(Value::as_object)
            .map_or_else(|| (SewingOrder::default(), 0), SewingOrder::read)
    }
}

/// The page's Trim over read from its register value (criterion 111): 5 mm without one, the
/// default and one damaged value for a value that is no number in 1 to 50 mm.
pub(in crate::session) fn read_trim_over(value: Option<&Value>) -> (TenthMm, usize) {
    let Some(value) = value else {
        return (curvyo_embroidery_core::TRIM_ABOVE, 0);
    };
    match value.as_f64() {
        Some(mm) if (TRIM_OVER_MM.0..=TRIM_OVER_MM.1).contains(&mm) => {
            // invariant: 1 to 50 mm is 10 to 500 tenths
            #[allow(clippy::cast_possible_truncation)]
            let tenths = (mm * 10.0).round() as i32;
            (TenthMm::new(tenths), 0)
        }
        _ => (curvyo_embroidery_core::TRIM_ABOVE, 1),
    }
}

impl Session {
    /// The sewing registers of `page`'s operations.
    pub(in crate::session) fn sewing_records(&self, page: &EmbroideryPage) -> SewingRecords {
        let mut out = SewingRecords::default();
        for op in &page.operations {
            for (kind, slot) in [
                (ItemRecord::Entry, &mut out.entries),
                (ItemRecord::FillEnds, &mut out.fill_ends),
            ] {
                if let Ok(records) = self.document.operation_records(op.id, kind)
                    && !records.is_empty()
                {
                    slot.insert(op.id, records);
                }
            }
        }
        out
    }
}

/// The sewing of `item` (the leaf `leaf` in `op`) from `records`, and how many of its records
/// were damaged: each outline's entry by its index, the fill markers in the item's box.
pub(in crate::session) fn item_sewing(
    records: &SewingRecords,
    op: &OperationSnapshot,
    leaf: &IndexedLeaf,
    item: &PlanItem,
) -> (ItemSewing, usize) {
    let mut sewing = ItemSewing::default();
    let mut damaged = 0;
    let Some(key) = target_key(op, leaf) else {
        return (sewing, 0);
    };
    if let Some(value) = records.entries.get(&op.id).and_then(|r| r.get(&key)) {
        match read_entry_register(value) {
            Ok(register) => {
                sewing.entries = (0..item.outlines.len())
                    .map(|i| register.get(&i.to_string()))
                    .collect();
            }
            Err(_) => damaged += 1,
        }
    }
    if let Some(value) = records.fill_ends.get(&op.id).and_then(|r| r.get(&key)) {
        match (read_fill_ends(value), area_bounds(item)) {
            (Ok(ends), Some(bounds)) => {
                sewing.fill_start = ends.start.map(|c| in_box(c, bounds));
                sewing.fill_end = ends.end.map(|c| in_box(c, bounds));
            }
            (Ok(_), None) => {}
            (Err(_), _) => damaged += 1,
        }
    }
    (sewing, damaged)
}
