//! Reads and writes `material-order.json`, the maker's order of the Materials tab (ADR 0055 §5).

use serde::{Deserialize, Serialize};

use crate::record_envelope::pretty;

/// The most machines `test-grid-choice.json` remembers a recipe for (ADR 0055 §6).
pub const MAX_GRID_CHOICE_MACHINES: usize = 100;
/// The format of `material-order.json`.
const PREFERENCE_FORMAT_VERSION: u64 = 1;
/// The longest preference file that is read.
const MAX_PREFERENCE_BYTES: usize = 256 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderJson {
    format_version: u64,
    order: Vec<String>,
}

/// The ids `material-order.json` lists, in order; empty for a damaged or newer file (ADR 0055
/// §5). Ids no record has are kept, so they survive until the next order write.
#[must_use]
pub fn read_order(text: &str) -> Vec<String> {
    if text.len() > MAX_PREFERENCE_BYTES {
        return Vec::new();
    }
    serde_json::from_str::<OrderJson>(text)
        .ok()
        .filter(|order| order.format_version == PREFERENCE_FORMAT_VERSION)
        .map(|order| order.order)
        .unwrap_or_default()
}

/// The text of `material-order.json` listing `ids`.
#[must_use]
pub fn write_order(ids: &[String]) -> String {
    pretty(&OrderJson {
        format_version: PREFERENCE_FORMAT_VERSION,
        order: ids.to_vec(),
    })
}

/// `order` after one machine family moved its row `id` to `index` of its own rows (`specs/0159`
/// `adrs.md` L3): `rows` are that family's ids as its tab lists them. Every other id keeps its
/// position, an id `on_file` does not know (no file in `materials/` has it) goes, and the family's
/// rows fill its own positions in their new order, rows not listed before at the end. `None`
/// when `id` is no row.
#[must_use]
pub fn reorder_family(
    order: &[String],
    rows: &[String],
    id: &str,
    index: usize,
    on_file: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let mut moved: Vec<String> = rows.to_vec();
    let from = moved.iter().position(|row| row == id)?;
    let row = moved.remove(from);
    moved.insert(index.min(moved.len()), row);
    let mut fill = moved.into_iter();
    let mut out: Vec<String> = Vec::with_capacity(order.len() + rows.len());
    for listed in order {
        if rows.contains(listed) {
            out.extend(fill.next());
        } else if on_file(listed) && !out.contains(listed) {
            out.push(listed.clone());
        }
    }
    out.extend(fill);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_reads_back_and_a_damaged_or_newer_file_reads_as_empty() {
        let ids = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(read_order(&write_order(&ids)), ids);
        assert_eq!(read_order("{"), Vec::<String>::new());
        assert_eq!(
            read_order(r#"{"format_version": 2, "order": ["a"]}"#),
            Vec::<String>::new()
        );
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|&id| id.to_owned()).collect()
    }

    /// L3: a family's move keeps every other family's id at its position and prunes ids no file
    /// has.
    #[test]
    fn a_family_move_keeps_the_others_at_their_positions() {
        let order = ids(&["l1", "f1", "gone", "l2", "f2", "l3"]);
        let laser = ids(&["l1", "l2", "l3", "l4"]);
        let on_file = |id: &str| id != "gone";
        let moved = reorder_family(&order, &laser, "l3", 0, on_file).unwrap();
        assert_eq!(moved, ids(&["l3", "f1", "l1", "f2", "l2", "l4"]));
        let fabrics = ids(&["f1", "f2"]);
        let moved = reorder_family(&order, &fabrics, "f2", 0, on_file).unwrap();
        assert_eq!(moved, ids(&["l1", "f2", "l2", "f1", "l3"]));
        assert!(reorder_family(&order, &fabrics, "l1", 0, on_file).is_none());
    }
}
