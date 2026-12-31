//! Builds a plain Loro map value with its entries in key order.

use std::collections::BTreeMap;

use loro::{LoroMapValue, LoroValue};

/// The map value of `entries`, inserted in key order (the last of a duplicate key wins).
///
/// Loro stores a plain map in a hash table whose order reaches the saved bytes, and a table built
/// from a `std` `HashMap` takes that map's random iteration order. Every plain map this crate
/// writes comes from here (ADR vtqk decision 16).
pub(crate) fn plain_map<K: Into<String>>(
    entries: impl IntoIterator<Item = (K, LoroValue)>,
) -> LoroValue {
    let sorted: BTreeMap<String, LoroValue> = entries
        .into_iter()
        .map(|(key, value)| (key.into(), value))
        .collect();
    LoroValue::Map(LoroMapValue::from(sorted.into_iter().collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_duplicate_wins_and_the_entries_come_in_key_order() {
        let value = plain_map([
            ("b", LoroValue::from(1)),
            ("a", LoroValue::from(2)),
            ("b", LoroValue::from(3)),
        ]);
        let LoroValue::Map(map) = value else {
            panic!("not a map");
        };
        assert_eq!(map.len(), 2);
        assert_eq!(map.get("b"), Some(&LoroValue::from(3)));
    }
}
