//! The vendored machine database as typed entries with their variant combinations (ADR 5wxg
//! decision 1, `specs/cac8` MS9 to MS13). The data is `&'static str`, so nothing here reads a
//! file or the network.

mod default_key;
mod entry;
#[rustfmt::skip]
mod entries;
mod parse;
mod pick;
mod variants;

pub use default_key::default_key;
pub use entry::{
    Baud, CncTable, ConnectionTable, Entry, EntryError, Kind, LaserTable, MAX_EXTENT_MM,
    MachineTable, MmPerMin, Nanometres, Scenario, SettingNumber, Source, Sourced, Status,
    ToolChangeTable, Transport, Values, Variant, Watts,
};
pub use parse::parse;
pub use pick::{PickState, pick_state};
pub use variants::{Axis, Choice, Combination, PickError};

/// The release the app embeds: what `PIN` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    /// The tag (`v1`), or `main` while the data repository has no tag for the commit.
    pub tag: &'static str,
    /// The full commit the copy was taken from.
    pub commit: &'static str,
    /// The content hash of the copy.
    pub sha256: &'static str,
}

/// The embedded release.
#[must_use]
pub const fn release() -> Release {
    Release {
        tag: entries::PIN_TAG,
        commit: entries::PIN_COMMIT,
        sha256: entries::PIN_SHA256,
    }
}

/// Every embedded entry, in file-name order: the entry, or why it cannot be read. At run time an
/// entry that does not parse is listed with its reason and never left out (criterion 17).
#[must_use]
pub fn load() -> Vec<Result<Entry, EntryError>> {
    entries::FILES
        .iter()
        .map(|(file, text)| parse(file, text))
        .collect()
}

/// [`load`], parsed once: the same entries for every caller, so a listing that redraws often does
/// not read the 53 files again.
#[must_use]
pub fn loaded() -> &'static [Result<Entry, EntryError>] {
    static LOADED: std::sync::OnceLock<Vec<Result<Entry, EntryError>>> = std::sync::OnceLock::new();
    LOADED.get_or_init(load)
}

/// The file names and texts of the embedded entries.
#[must_use]
pub fn files() -> &'static [(&'static str, &'static str)] {
    entries::FILES
}
