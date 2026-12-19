//! The controller's raw settings table (ADR fv64): keys, the controller's own text of each value,
//! the one written value shape, and the tolerance two numbers are the same value within.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::axis_values::{Acceleration, AxisValues};
use crate::jog::Feed;
use crate::message::ControllerSettings;
use crate::millimetres::Millimetres;
use crate::settings_source::{
    DUET_PREFIX, INI_PREFIX, KeyKind, SMOOTHIE_PREFIX, is_duet_code, is_ini_word, is_smoothie_key,
};

/// Half of GRBL's last printed digit (three decimals): two numbers closer than this are one value,
/// so `0.010` and `0.01` do not differ.
pub const SETTING_TOLERANCE: f64 = 0.0005;

/// The longest text of a read value, in bytes.
pub const MAX_TEXT_BYTES: usize = 255;
/// The longest written value, in bytes.
pub const MAX_VALUE_BYTES: usize = 32;
/// The most rows one `WriteSettings` carries.
pub const MAX_WRITE_ROWS: usize = 200;

/// Why a key, a text or a value is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    /// Not `$<n>`, `<n>` with `n` from 0 to 65535, a point or `ini:SECTION.NAME`.
    #[error("{0:?} is not a setting number")]
    Key(String),
    /// A value text with a control character, or over 255 bytes.
    #[error("not a printable setting value")]
    Text,
    /// A written value that is not a plain decimal number of at most 32 bytes.
    #[error("{0:?} is not a number")]
    Value(String),
    /// A request over the row limit, or with a key twice.
    #[error("{0}")]
    Request(String),
}

mod key;
mod value;

pub use key::SettingKey;
pub use value::{SettingText, WriteValue, same};

/// The settings a controller answered, ordered by number.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SettingsTable(BTreeMap<SettingKey, SettingText>);

impl SettingsTable {
    /// The text of `key`.
    #[must_use]
    pub fn get(&self, key: &SettingKey) -> Option<&SettingText> {
        self.0.get(key)
    }

    /// Sets `key`.
    pub fn insert(&mut self, key: SettingKey, text: SettingText) {
        self.0.insert(key, text);
    }

    /// Every row, by number.
    pub fn iter(&self) -> impl Iterator<Item = (&SettingKey, &SettingText)> {
        self.0.iter()
    }

    /// How many rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no row was answered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn number(&self, n: u16) -> Option<f64> {
        self.get(&SettingKey::of(n))?.number()
    }

    fn positive(&self, n: u16) -> Option<f64> {
        self.number(n).filter(|v| *v > 0.0)
    }
}

/// One row of a write: the new value and, optionally, the value the sender read (ADR fv64).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingWrite {
    /// The setting.
    pub key: SettingKey,
    /// The new value.
    pub value: WriteValue,
    /// The value the sender read; the row is skipped as `changed` when the controller's value
    /// differs from it now. Left out by `curvyoctl settings set`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<SettingText>,
}

/// What became of one row of a write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum WriteOutcome {
    /// The controller answered `ok`.
    Written,
    /// The controller already held this value; nothing was sent.
    Unchanged,
    /// The controller refused, in its words (`error:3`), and nothing after this row was sent; or
    /// the connector refused a value outside the key's range, in words ("Between 0 and 65,535"),
    /// before any byte, and the other rows were still written.
    Refused {
        /// The controller's words.
        text: String,
    },
    /// The controller's value differs from the sender's `base`; nothing was sent.
    Changed,
    /// An earlier row was refused; nothing was sent.
    NotSent,
    /// The connector holds a lock on this key (ADR xw54); nothing was sent.
    Locked,
}

/// The result of one row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingResult {
    /// The setting.
    pub key: SettingKey,
    /// What became of it.
    #[serde(flatten)]
    pub outcome: WriteOutcome,
}

impl WriteOutcome {
    /// Whether the row is as the sender wants it: written or already so.
    #[must_use]
    pub fn is_done(&self) -> bool {
        matches!(self, Self::Written | Self::Unchanged)
    }
}

/// Checks a request: at most 200 rows, every key once.
///
/// # Errors
/// [`SettingError::Request`] naming the fault.
pub fn check_rows(rows: &[SettingWrite]) -> Result<(), SettingError> {
    if rows.len() > MAX_WRITE_ROWS {
        return Err(SettingError::Request(format!(
            "at most {MAX_WRITE_ROWS} settings in one write"
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        if row.key.is_point() {
            return Err(SettingError::Request(format!(
                "{} is a point, not a setting",
                row.key
            )));
        }
        if !seen.insert(&row.key) {
            return Err(SettingError::Request(format!(
                "{} is in the write twice",
                row.key
            )));
        }
    }
    Ok(())
}

impl ControllerSettings {
    /// What the typed subset of the table holds: laser mode, `$30`, travel, rates, accelerations
    /// (the one parse the profile's fill rule and the table share, `specs/0174` J13).
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped just before
    pub fn from_table(table: &SettingsTable) -> Self {
        let axis = |base: u16| [0, 1, 2].map(|i| table.positive(base + i));
        let rapid = axis(110);
        let acceleration = axis(120);
        let size = |n| table.positive(n);
        Self {
            laser_mode: table.number(32).map(|v| v != 0.0),
            homing: None,
            s_max: table
                .number(30)
                .filter(|v| *v >= 0.0)
                // invariant: a finite, non-negative value below 2^32 after the clamp.
                .map(|v| v.round().min(f64::from(u32::MAX)) as u32),
            travel: size(130)
                .zip(size(131))
                .map(|(x, y)| [Millimetres(x), Millimetres(y)]),
            rapid: AxisValues::of(rapid[0].map(Feed), rapid[1].map(Feed), rapid[2].map(Feed)),
            acceleration: AxisValues::of(
                acceleration[0].map(Acceleration),
                acceleration[1].map(Acceleration),
                acceleration[2].map(Acceleration),
            ),
            travel_z: size(132).map(Millimetres),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> SettingText {
        SettingText::new(t).unwrap()
    }

    #[test]
    fn keys_sort_by_number_and_parse_with_or_without_dollar() {
        let mut keys: Vec<SettingKey> = ["$100", "11", "$2", "$0"]
            .map(|k| k.parse().unwrap())
            .into();
        keys.sort();
        let names: Vec<&str> = keys.iter().map(SettingKey::as_str).collect();
        assert_eq!(names, ["$0", "$2", "$11", "$100"]);
        for bad in ["", "$", "$x", "$-1", "70000", "$1 2"] {
            assert!(bad.parse::<SettingKey>().is_err(), "{bad}");
        }
    }

    #[test]
    fn the_same_value_is_compared_within_the_tolerance() {
        assert!(same(&text("0.010"), &text("0.01")));
        assert!(same(&text("1000"), &text("1000.000")));
        assert!(!same(&text("0.010"), &text("0.011")));
        assert!(
            same(&text("0.0100"), &text("0.01040")),
            "closer than half a digit"
        );
        assert!(!same(&text("0.010"), &text("0.0106")));
        assert!(same(&text("Ortur Wi-Fi"), &text("Ortur Wi-Fi")));
        assert!(!same(&text("Ortur Wi-Fi"), &text("0")));
    }

    #[test]
    fn a_written_value_is_a_plain_decimal_number() {
        for good in ["0", "9000", "-1.5", "0.010", "1000.000"] {
            assert!(WriteValue::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "-",
            "1.",
            ".5",
            "1e3",
            "1 2",
            "$X",
            "1\n$X",
            "1=2",
            "\u{18}",
            "nan",
            &"9".repeat(33),
        ] {
            assert!(WriteValue::new(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_read_text_is_printable_and_short() {
        assert!(SettingText::new("Ortur Wi-Fi").is_ok());
        assert!(SettingText::new("a\nb").is_err());
        assert!(SettingText::new(&"x".repeat(256)).is_err());
        assert!(SettingText::new(&"x".repeat(255)).is_ok());
    }

    #[test]
    fn the_table_is_json_with_dollar_keys_in_number_order() {
        let mut table = SettingsTable::default();
        table.insert(SettingKey::of(110), text("500"));
        table.insert(SettingKey::of(11), text("0.010"));
        let json = serde_json::to_string(&table).unwrap();
        assert_eq!(json, r#"{"$11":"0.010","$110":"500"}"#);
        assert_eq!(serde_json::from_str::<SettingsTable>(&json).unwrap(), table);
        assert!(serde_json::from_str::<SettingsTable>(r#"{"X":"1"}"#).is_err());
    }

    #[test]
    fn a_request_has_at_most_200_rows_and_every_key_once() {
        let row = |n| SettingWrite {
            key: SettingKey::of(n),
            value: WriteValue::new("1").unwrap(),
            base: None,
        };
        assert!(check_rows(&[row(1), row(2)]).is_ok());
        assert!(check_rows(&[row(1), row(1)]).is_err());
        let many: Vec<_> = (0..201).map(row).collect();
        assert!(check_rows(&many).is_err());
    }

    #[test]
    fn a_result_is_one_flat_json_object() {
        let r = SettingResult {
            key: SettingKey::of(110),
            outcome: WriteOutcome::Refused {
                text: "error:3".into(),
            },
        };
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(
            json,
            r#"{"key":"$110","result":"refused","text":"error:3"}"#
        );
        assert_eq!(serde_json::from_str::<SettingResult>(&json).unwrap(), r);
    }
}
