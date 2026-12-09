//! The colour history: the 24 colours last applied, newest first
//! (`specs/0022-color-management` criteria 7, 8, 11, 21; ADR 54aq decisions 8 and 9).
//!
//! One list per app, stored as `colour-history.json`
//! (`{"format_version": 1, "entries": ["#2F6FEEFF", ...]}`). This module holds the list, its
//! put-first rule and the text rules; the host only moves the text.

use serde::{Deserialize, Serialize};

use crate::colour_swatch::Swatch;
use curvyo_library_core::{EnvelopeError, open, pretty};

/// The format this build writes and the newest it reads.
pub const HISTORY_FORMAT_VERSION: u64 = 1;
/// The most entries kept (criterion 8).
pub const MAX_HISTORY_ENTRIES: usize = 24;
/// The longest history text read or written, bytes (ADR 54aq decision 8, Proposal).
pub const MAX_HISTORY_TEXT_BYTES: usize = 4 * 1024;
/// The history file's name in the config directory.
pub const HISTORY_FILE: &str = "colour-history.json";

/// How a stored history text read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryLoad {
    /// Read; the entries, newest first.
    Read(Vec<Swatch>),
    /// Not read: damaged text. The history starts empty and the next entry replaces the file.
    Damaged,
    /// Written by a newer build. The history starts empty, lives in memory and the file is never
    /// written by this build.
    Newer,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryJson {
    format_version: u64,
    entries: Vec<String>,
}

/// Reads the history file text.
#[must_use]
pub fn read_history(text: &str) -> HistoryLoad {
    let value = match open(
        text,
        MAX_HISTORY_TEXT_BYTES,
        HISTORY_FORMAT_VERSION,
        HISTORY_FORMAT_VERSION,
    ) {
        Ok((value, _)) => value,
        Err(EnvelopeError::Newer) => return HistoryLoad::Newer,
        Err(_) => return HistoryLoad::Damaged,
    };
    let Ok(json) = serde_json::from_value::<HistoryJson>(value) else {
        return HistoryLoad::Damaged;
    };
    if json.entries.len() > MAX_HISTORY_ENTRIES {
        return HistoryLoad::Damaged;
    }
    let mut entries: Vec<Swatch> = Vec::with_capacity(json.entries.len());
    for text in &json.entries {
        match Swatch::from_hex(text) {
            Some(swatch) if !entries.contains(&swatch) => entries.push(swatch),
            _ => return HistoryLoad::Damaged,
        }
    }
    HistoryLoad::Read(entries)
}

/// The canonical text of `entries` (read, write, read is the identity).
#[must_use]
pub fn write_history(entries: &[Swatch]) -> String {
    pretty(&HistoryJson {
        format_version: HISTORY_FORMAT_VERSION,
        entries: entries.iter().map(|swatch| swatch.hex()).collect(),
    })
}

/// `swatch` put first in `entries` (an equal one moves, never doubles), the 25th dropped.
pub fn put_first(entries: &mut Vec<Swatch>, swatch: Swatch) {
    entries.retain(|held| *held != swatch);
    entries.insert(0, swatch);
    entries.truncate(MAX_HISTORY_ENTRIES);
}

/// The colour history of a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColourHistory {
    entries: Vec<Swatch>,
    /// A newer file stands on disk: nothing is written this run (ADR 54aq decision 8).
    read_only: bool,
    /// Entries recorded but not yet in the stored file, oldest first: a write that failed must
    /// not lose them (ADR 54aq decision 10); they are put first again on every load.
    unsaved: Vec<Swatch>,
}

impl ColourHistory {
    /// A history read from the stored text (`None`: no file).
    #[must_use]
    pub fn load(stored: Option<&str>) -> Self {
        let mut history = Self::default();
        history.reload(stored);
        history
    }

    /// Takes the stored text again (another window may have written, the host lists it anew):
    /// the unsaved entries go back on top; a newer file already found keeps this run's entries.
    pub fn reload(&mut self, stored: Option<&str>) {
        let (mut entries, read_only) = match stored.map(read_history) {
            None | Some(HistoryLoad::Damaged) => (Vec::new(), false),
            Some(HistoryLoad::Read(entries)) => (entries, false),
            Some(HistoryLoad::Newer) if self.read_only => return,
            Some(HistoryLoad::Newer) => (Vec::new(), true),
        };
        for swatch in &self.unsaved {
            put_first(&mut entries, *swatch);
        }
        self.entries = entries;
        self.read_only = read_only;
    }

    /// The entries, newest first.
    #[must_use]
    pub fn entries(&self) -> &[Swatch] {
        &self.entries
    }

    /// Whether a newer file keeps this run from writing.
    #[must_use]
    pub const fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Records `swatch` in memory; the entry the host must merge into the stored file, `None`
    /// while a newer file stands.
    pub fn record(&mut self, swatch: Swatch) -> Option<Swatch> {
        put_first(&mut self.entries, swatch);
        if self.read_only {
            return None;
        }
        self.unsaved.retain(|held| *held != swatch);
        self.unsaved.push(swatch);
        Some(swatch)
    }

    /// The text to write for `swatch` on top of the stored text: the stored list with every
    /// unsaved entry and `swatch` put first. `None` for a newer file.
    #[must_use]
    pub fn merged_text(&self, stored: Option<&str>, swatch: Swatch) -> Option<String> {
        let mut entries = match stored.map(read_history) {
            None | Some(HistoryLoad::Damaged) => Vec::new(),
            Some(HistoryLoad::Read(entries)) => entries,
            Some(HistoryLoad::Newer) => return None,
        };
        for held in self.unsaved.iter().filter(|held| **held != swatch) {
            put_first(&mut entries, *held);
        }
        put_first(&mut entries, swatch);
        Some(write_history(&entries))
    }

    /// The host wrote the text [`ColourHistory::merged_text`] made: nothing is unsaved any more.
    pub fn mark_saved(&mut self) {
        self.unsaved.clear();
    }
}

/// The text to write after recording `swatch` on top of the stored text `stored` (read, put first,
/// write: one list per app although several sessions run, ADR 54aq decision 9). A damaged or
/// missing stored text starts from an empty list; `None` for a newer one, which is never written.
#[must_use]
pub fn merge_stored(stored: Option<&str>, swatch: Swatch) -> Option<String> {
    ColourHistory::default().merged_text(stored, swatch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Color;

    fn swatch(n: u8) -> Swatch {
        Swatch {
            color: Color { r: n, g: 0, b: 0 },
            alpha: 255,
        }
    }

    #[test]
    fn put_first_moves_an_equal_entry_and_drops_the_25th() {
        let mut entries = Vec::new();
        for n in 0..30 {
            put_first(&mut entries, swatch(n));
        }
        assert_eq!(entries.len(), 24);
        assert_eq!(entries[0], swatch(29));
        assert_eq!(entries[23], swatch(6));
        put_first(&mut entries, swatch(10));
        assert_eq!(entries[0], swatch(10));
        assert_eq!(entries.iter().filter(|s| **s == swatch(10)).count(), 1);
        assert_eq!(entries.len(), 24);
    }

    #[test]
    fn the_same_rgb_with_another_alpha_is_another_entry() {
        let mut entries = vec![swatch(1)];
        put_first(
            &mut entries,
            Swatch {
                alpha: 128,
                ..swatch(1)
            },
        );
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn text_round_trips_and_damage_is_told_apart_from_newer() {
        let text = write_history(&[swatch(1), swatch(2)]);
        assert_eq!(
            read_history(&text),
            HistoryLoad::Read(vec![swatch(1), swatch(2)])
        );
        assert_eq!(write_history(&[swatch(1), swatch(2)]), text);
        assert_eq!(read_history("{"), HistoryLoad::Damaged);
        assert_eq!(
            read_history("{\"format_version\":1,\"entries\":[\"#010000FF\",\"#010000FF\"]}"),
            HistoryLoad::Damaged
        );
        assert_eq!(
            read_history("{\"format_version\":1,\"entries\":[],\"extra\":1}"),
            HistoryLoad::Damaged
        );
        assert_eq!(
            read_history("{\"format_version\":2,\"entries\":[]}"),
            HistoryLoad::Newer
        );
    }

    #[test]
    fn a_newer_file_is_never_written() {
        let mut history = ColourHistory::load(Some("{\"format_version\":2}"));
        assert!(history.is_read_only());
        assert_eq!(history.record(swatch(1)), None);
        assert_eq!(history.entries(), &[swatch(1)]);
        assert_eq!(
            merge_stored(Some("{\"format_version\":2}"), swatch(1)),
            None
        );
    }

    #[test]
    fn merging_puts_the_entry_first_on_the_stored_list() {
        let stored = write_history(&[swatch(2), swatch(3)]);
        let merged = merge_stored(Some(&stored), swatch(3)).unwrap();
        assert_eq!(
            read_history(&merged),
            HistoryLoad::Read(vec![swatch(3), swatch(2)])
        );
        assert_eq!(
            read_history(&merge_stored(Some("garbage"), swatch(1)).unwrap()),
            HistoryLoad::Read(vec![swatch(1)])
        );
    }
}

#[cfg(test)]
mod unsaved_tests {
    use super::*;
    use curvyo_document_core::Color;

    fn swatch(n: u8) -> Swatch {
        Swatch {
            color: Color { r: n, g: 0, b: 0 },
            alpha: 255,
        }
    }

    #[test]
    fn an_entry_whose_write_failed_survives_a_reload_and_goes_into_the_next_write() {
        let mut history = ColourHistory::default();
        assert_eq!(history.record(swatch(1)), Some(swatch(1)));
        // The write failed: the host lists the (empty) file again.
        history.reload(None);
        assert_eq!(history.entries(), &[swatch(1)]);
        let text = history.merged_text(None, swatch(2)).unwrap();
        assert_eq!(
            read_history(&text),
            HistoryLoad::Read(vec![swatch(2), swatch(1)])
        );
        history.mark_saved();
        history.reload(Some(&text));
        assert_eq!(history.entries(), &[swatch(2), swatch(1)]);
        // Saved entries are no longer put back over what another window did.
        history.reload(Some(&write_history(&[swatch(3)])));
        assert_eq!(history.entries(), &[swatch(3)]);
    }
}
