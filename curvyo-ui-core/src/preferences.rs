//! The per-user preferences file `preferences.toml` (`specs/0175-editing-basics` criterion 19,
//! ADR note E8): format 1, one key `show_drag_ghost`. It is never part of a document.

use toml::{Table, Value};

/// The version of the file this build writes.
pub const PREFERENCES_FORMAT: i64 = 1;

const KEY_FORMAT: &str = "format";
const KEY_SHOW_DRAG_GHOST: &str = "show_drag_ghost";

/// The preferences of one maker.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preferences {
    /// Draw the outline of the original objects while a move, scale, rotate or skew runs
    /// (`0009`'s ghost). Off by default.
    pub show_drag_ghost: bool,
    /// Every key this build does not know, kept so a newer build's keys survive a write.
    rest: Table,
}

impl Preferences {
    /// The preferences in `text`; unreadable or damaged text, a missing key and a key of the
    /// wrong type give the defaults (nothing here is worth a refusal).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let Ok(mut table) = text.parse::<Table>() else {
            return Self::default();
        };
        table.remove(KEY_FORMAT);
        let show_drag_ghost = match table.remove(KEY_SHOW_DRAG_GHOST) {
            Some(Value::Boolean(on)) => on,
            _ => false,
        };
        Self {
            show_drag_ghost,
            rest: table,
        }
    }

    /// The text of the file: the format number, the known keys, then the unknown ones.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut table = Table::new();
        table.insert(KEY_FORMAT.to_owned(), Value::Integer(PREFERENCES_FORMAT));
        table.insert(
            KEY_SHOW_DRAG_GHOST.to_owned(),
            Value::Boolean(self.show_drag_ghost),
        );
        for (key, value) in &self.rest {
            table.entry(key.clone()).or_insert_with(|| value.clone());
        }
        toml::to_string(&table).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The golden of format 1: written and read back byte for byte.
    #[test]
    fn the_golden_file_is_read_and_written_back_unchanged() {
        let golden = include_str!("../tests/fixtures/preferences_v1.toml");
        let preferences = Preferences::parse(golden);
        assert!(preferences.show_drag_ghost);
        assert_eq!(preferences.to_toml(), golden);
    }

    #[test]
    fn a_fresh_profile_has_the_ghost_off() {
        assert!(!Preferences::default().show_drag_ghost);
        assert_eq!(
            Preferences::default().to_toml(),
            "format = 1\nshow_drag_ghost = false\n"
        );
    }

    #[test]
    fn damaged_text_and_wrong_types_give_the_defaults() {
        for text in [
            "",
            "{{{ not toml",
            "show_drag_ghost = \"yes\"",
            "show_drag_ghost = 1",
            "[show_drag_ghost]\nx = 1",
        ] {
            assert!(!Preferences::parse(text).show_drag_ghost, "{text:?}");
        }
    }

    /// A newer build's keys survive a write of this one.
    #[test]
    fn unknown_keys_are_kept_on_write() {
        let text =
            "format = 2\nshow_drag_ghost = true\nfuture_key = \"kept\"\n\n[future_table]\nn = 3\n";
        let mut preferences = Preferences::parse(text);
        preferences.show_drag_ghost = false;
        let written = preferences.to_toml();
        assert!(written.contains("future_key = \"kept\""), "{written}");
        assert!(written.contains("[future_table]"), "{written}");
        assert!(written.contains("show_drag_ghost = false"), "{written}");
        assert_eq!(Preferences::parse(&written), preferences);
    }
}
