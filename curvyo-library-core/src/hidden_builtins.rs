//! The set of built-in machine ids the maker deleted, as the text of `machines-hidden.json`
//! (ADR 0101 decisions 1 and 2).

use std::collections::BTreeSet;

/// The newest `format_version` of the file this build reads and writes.
pub const HIDDEN_FORMAT_VERSION: i64 = 1;

/// The longest id the file accepts.
const MAX_ID_CHARS: usize = 64;
/// The most ids the file holds.
const MAX_IDS: usize = 1_000;

/// Why the text of the file is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HiddenError {
    /// Not the file's shape: read as an empty set, rewritten by the next hide.
    #[error("the file of deleted built-in machines is damaged")]
    Damaged,
    /// A newer Curvyo wrote it: read as empty and never written (ADR 0004 §9).
    #[error("the file of deleted built-in machines was made by a newer Curvyo")]
    Newer,
}

/// Whether `id` has the shape of a built-in machine id: `[a-z0-9-]{1,64}`.
#[must_use]
pub fn is_builtin_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MAX_ID_CHARS
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The ids in `text`; ids that do not have the shape are dropped.
///
/// # Errors
/// [`HiddenError::Damaged`] when `text` is not the file, [`HiddenError::Newer`] for a newer
/// `format_version`.
pub fn read_hidden(text: &str) -> Result<BTreeSet<String>, HiddenError> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| HiddenError::Damaged)?;
    let version = value
        .get("format_version")
        .and_then(serde_json::Value::as_i64)
        .ok_or(HiddenError::Damaged)?;
    if version > HIDDEN_FORMAT_VERSION {
        return Err(HiddenError::Newer);
    }
    let ids = value
        .get("hidden")
        .and_then(serde_json::Value::as_array)
        .ok_or(HiddenError::Damaged)?;
    Ok(ids
        .iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|id| is_builtin_id(id))
        .take(MAX_IDS)
        .map(str::to_owned)
        .collect())
}

/// The text of the file for `ids`: sorted (the set's order), one id per line.
#[must_use]
pub fn write_hidden(ids: &BTreeSet<String>) -> String {
    let value = serde_json::json!({
        "format_version": HIDDEN_FORMAT_VERSION,
        "hidden": ids.iter().collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn a_written_set_reads_back() {
        let ids = set(&["generic-grbl-router", "cricut-maker-3"]);
        assert_eq!(read_hidden(&write_hidden(&ids)), Ok(ids));
        assert_eq!(read_hidden(&write_hidden(&set(&[]))), Ok(set(&[])));
    }

    #[test]
    fn ids_of_other_shapes_are_dropped_and_unknown_built_ins_kept() {
        let text = r#"{"format_version":1,"hidden":["w6-eu7","../x","Upper","","a b","from-a-newer-build"]}"#;
        assert_eq!(
            read_hidden(text),
            Ok(set(&["w6-eu7", "from-a-newer-build"]))
        );
    }

    #[test]
    fn damaged_and_newer_files_are_told_apart() {
        for text in ["", "{", "[]", r#"{"format_version":1}"#, r#"{"hidden":[]}"#] {
            assert_eq!(read_hidden(text), Err(HiddenError::Damaged), "{text}");
        }
        let newer = r#"{"format_version":2,"hidden":["x"]}"#;
        assert_eq!(read_hidden(newer), Err(HiddenError::Newer));
    }
}
