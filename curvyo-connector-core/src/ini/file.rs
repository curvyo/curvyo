//! The file a settings table was read from: its path, its text and the hash that guards a write.

use serde::{Deserialize, Serialize};

/// The largest INI text the model reads, in bytes (ADR rgmg decision 3).
pub const MAX_INI_BYTES: usize = 256 * 1024;

/// The SHA-256 of a file's bytes as 64 lower-case hex digits; core needs no hash crate, the
/// connector computes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FileHash(String);

impl FileHash {
    /// The hash `hex`, or `None` when it is not 64 lower-case hex digits.
    #[must_use]
    pub fn new(hex: &str) -> Option<Self> {
        (hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .then(|| Self(hex.to_owned()))
    }

    /// The digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for FileHash {
    type Error = String;

    fn try_from(hex: String) -> Result<Self, String> {
        Self::new(&hex).ok_or_else(|| format!("{hex:?} is not a SHA-256 in hex"))
    }
}

impl From<FileHash> for String {
    fn from(hash: FileHash) -> Self {
        hash.0
    }
}

/// The INI file a table was read from, at most [`MAX_INI_BYTES`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsFile {
    /// Its path on the connector's host, as configured.
    pub path: String,
    /// Its text.
    pub text: String,
    /// The hash of its bytes when read.
    pub hash: FileHash,
}
