//! An embroidery operation's order settings (`specs/0160-embroidery` criteria 109 to 111,
//! `adrs.md` EM30, EM32): Order, Travel, Trim after and Ties, read from and written to its
//! `op_settings` beside its numbers, a damaged value read as the default and counted.

use serde_json::{Map, Value};

/// How an operation's items follow each other (criterion 109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Order {
    /// The nearest-next order (the built one).
    #[default]
    Nearest,
    /// As the items stand in the layers, bottom first.
    Drawing,
    /// By the bounding box's right edge, descending; ties top first.
    RightToLeft,
    /// By the bounding box's left edge, ascending; ties top first.
    LeftToRight,
}

/// Whether a trim follows an operation's items (criterion 111, Ink/Stitch's per-object trim).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TrimAfter {
    /// The page's Trim over rule.
    #[default]
    Automatic,
    /// Always a trim.
    Always,
    /// Never a trim: a jump.
    Never,
}

/// The stored words of Order, in [`Order`]'s order.
const ORDERS: [&str; 4] = ["nearest", "drawing", "right_to_left", "left_to_right"];
/// The stored words of Trim after.
const TRIMS: [&str; 3] = ["automatic", "always", "never"];

/// The stored keys.
pub const KEY_ORDER: &str = "order";
/// The Travel switch's key.
pub const KEY_TRAVEL: &str = "travel";
/// The Trim after pick's key.
pub const KEY_TRIM_AFTER: &str = "trim_after";
/// The Ties switch's key.
pub const KEY_TIES: &str = "ties";

/// One operation's order settings. The default is the built behaviour (criterion 115): Nearest,
/// Travel off (a stored operation without the field), Trim after Automatic, Ties on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SewingOrder {
    /// The items' order.
    pub order: Order,
    /// A fill's sections joined by travel stitches inside the area (criterion 110).
    pub travel: bool,
    /// The trim after the operation's items.
    pub trim_after: TrimAfter,
    /// Tie-ins and tie-offs on each block.
    pub ties: bool,
}

impl Default for SewingOrder {
    fn default() -> Self {
        Self {
            order: Order::Nearest,
            travel: false,
            trim_after: TrimAfter::Automatic,
            ties: true,
        }
    }
}

/// The index of `value`'s word in `words`.
fn word(value: &Value, words: &[&str]) -> Option<usize> {
    let text = value.as_str()?;
    words.iter().position(|w| *w == text)
}

impl SewingOrder {
    /// The settings of a stored `op_settings` map and how many of its values were damaged.
    #[must_use]
    pub fn read(stored: &Map<String, Value>) -> (Self, usize) {
        let mut out = Self::default();
        let mut damaged = 0;
        if let Some(v) = stored.get(KEY_ORDER) {
            match word(v, &ORDERS) {
                Some(0) => out.order = Order::Nearest,
                Some(1) => out.order = Order::Drawing,
                Some(2) => out.order = Order::RightToLeft,
                Some(3) => out.order = Order::LeftToRight,
                _ => damaged += 1,
            }
        }
        if let Some(v) = stored.get(KEY_TRIM_AFTER) {
            match word(v, &TRIMS) {
                Some(0) => out.trim_after = TrimAfter::Automatic,
                Some(1) => out.trim_after = TrimAfter::Always,
                Some(2) => out.trim_after = TrimAfter::Never,
                _ => damaged += 1,
            }
        }
        for (key, slot) in [(KEY_TRAVEL, &mut out.travel), (KEY_TIES, &mut out.ties)] {
            if let Some(v) = stored.get(key) {
                match v.as_bool() {
                    Some(b) => *slot = b,
                    None => damaged += 1,
                }
            }
        }
        (out, damaged)
    }

    /// Writes the settings into an `op_settings` map.
    pub fn write_into(self, map: &mut Map<String, Value>) {
        let order = match self.order {
            Order::Nearest => 0,
            Order::Drawing => 1,
            Order::RightToLeft => 2,
            Order::LeftToRight => 3,
        };
        let trim = match self.trim_after {
            TrimAfter::Automatic => 0,
            TrimAfter::Always => 1,
            TrimAfter::Never => 2,
        };
        map.insert(KEY_ORDER.to_owned(), Value::from(ORDERS[order]));
        map.insert(KEY_TRAVEL.to_owned(), Value::from(self.travel));
        map.insert(KEY_TRIM_AFTER.to_owned(), Value::from(TRIMS[trim]));
        map.insert(KEY_TIES.to_owned(), Value::from(self.ties));
    }

    /// The settings with the stored `key` set to the typed `text` (a pick's word, `true` or
    /// `false`); `None` when `key` is not one of these or `text` does not read.
    #[must_use]
    pub fn edited(self, key: &str, text: &str) -> Option<Self> {
        let mut map = Map::new();
        let value = match key {
            KEY_TRAVEL | KEY_TIES => Value::from(text.trim().parse::<bool>().ok()?),
            KEY_ORDER | KEY_TRIM_AFTER => Value::from(text.trim()),
            _ => return None,
        };
        map.insert(key.to_owned(), value);
        let mut base = Map::new();
        self.write_into(&mut base);
        base.extend(map);
        let (out, damaged) = Self::read(&base);
        (damaged == 0).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_stored_operation_without_the_fields_sews_as_built() {
        let (read, damaged) = SewingOrder::read(&Map::new());
        assert_eq!((read, damaged), (SewingOrder::default(), 0));
        assert!(!read.travel && read.ties);
    }

    #[test]
    fn settings_read_back_and_a_damaged_value_reads_as_the_default() {
        let set = SewingOrder {
            order: Order::RightToLeft,
            travel: true,
            trim_after: TrimAfter::Never,
            ties: false,
        };
        let mut map = Map::new();
        set.write_into(&mut map);
        assert_eq!(map["order"], json!("right_to_left"));
        assert_eq!(SewingOrder::read(&map), (set, 0));
        let Value::Object(bad) = json!({ "order": "zigzag", "ties": 1, "trim_after": "always" })
        else {
            unreachable!()
        };
        let (read, damaged) = SewingOrder::read(&bad);
        assert_eq!(damaged, 2);
        assert_eq!(read.order, Order::Nearest);
        assert_eq!(read.trim_after, TrimAfter::Always);
        assert_eq!(
            SewingOrder::default()
                .edited("order", "drawing")
                .map(|s| s.order),
            Some(Order::Drawing)
        );
        assert_eq!(SewingOrder::default().edited("order", "up"), None);
        assert_eq!(SewingOrder::default().edited("angle", "3"), None);
    }
}
