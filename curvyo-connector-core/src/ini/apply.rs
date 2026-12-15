//! The write of an INI text: only the value text of the keys written changes.

use super::{Hold, IniDoc};
use crate::settings_table::{SettingKey, SettingWrite};

/// Why a row cannot be put into the text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IniError {
    /// The file has no such key (it may sit in an `#INCLUDE`d file).
    #[error("{0} is not in the file")]
    Missing(SettingKey),
    /// The key stands twice in the file.
    #[error("{0} stands twice in the file, so Curvyo does not change it")]
    Repeated(SettingKey),
    /// The value of the key runs over several lines.
    #[error("{0} has a value over several lines, so Curvyo does not change it")]
    Continued(SettingKey),
    /// The line of the key has a checksum.
    #[error("{0} stands on a line with a checksum, so Curvyo does not change it")]
    Checksum(SettingKey),
    /// The line of the key stands inside an `if` or `while` block.
    #[error("{0} stands inside an if or while block, so Curvyo does not change it")]
    Conditional(SettingKey),
}

/// `text` with each row's value in place of the old one; every other byte stays.
///
/// # Errors
/// [`IniError`] for a key the file does not hold once, on a single line.
pub fn apply(text: &str, rows: &[SettingWrite]) -> Result<String, IniError> {
    apply_doc(&IniDoc::parse(text), text, rows)
}

/// [`apply`] with the document of `text` already parsed, in whichever syntax.
///
/// # Errors
/// [`IniError`] as [`apply`].
pub fn apply_doc(doc: &IniDoc, text: &str, rows: &[SettingWrite]) -> Result<String, IniError> {
    let mut splices = Vec::new();
    for row in rows {
        let entry = doc
            .entries()
            .iter()
            .find(|e| e.key == row.key)
            .ok_or_else(|| IniError::Missing(row.key.clone()))?;
        match entry.hold {
            Some(Hold::Repeated) => return Err(IniError::Repeated(row.key.clone())),
            Some(Hold::Continued) => return Err(IniError::Continued(row.key.clone())),
            Some(Hold::Checksum) => return Err(IniError::Checksum(row.key.clone())),
            Some(Hold::Conditional) => return Err(IniError::Conditional(row.key.clone())),
            None => splices.push((entry.span.clone(), row.value.as_str())),
        }
    }
    splices.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = text.to_owned();
    for (span, value) in splices {
        out.replace_range(span, value);
    }
    Ok(out)
}
