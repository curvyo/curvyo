//! Which source a Ctrl+V takes (`specs/0175-editing-basics` criterion 13, ADR 0113 decision 4):
//! the last copy wins, exactly, by the marker Curvyo writes to the system clipboard.

use crate::paste_rank::PasteRank;

/// What the clipboard text of a Curvyo copy of objects or nodes looks like: `curvyo-copy:` and 16
/// hex digits, random, never any content.
pub const COPY_MARKER_PREFIX: &str = "curvyo-copy:";

/// Where a paste takes its content from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteSource {
    /// The copy held in the app: the system clipboard's text is its marker.
    Held,
    /// A picture or files of the system clipboard: the `0087` import centred on the pointer.
    Picture,
    /// Neither: the files the OS clipboard names (desktop) are tried, then "Nothing to paste.".
    Nothing,
}

/// The source of a paste, in the order (a) the clipboard text equals the held copy's marker
/// (`held_marker` is `None` when the app holds nothing), (b) a picture or files, (c) nothing.
/// There is no fallback to a held copy whose marker is no longer on the system clipboard.
#[must_use]
pub fn pick_paste_source(
    clip_text: &str,
    held_marker: Option<&str>,
    rank: PasteRank,
) -> PasteSource {
    if held_marker.is_some_and(|marker| marker == clip_text.trim()) {
        PasteSource::Held
    } else if rank == PasteRank::None {
        PasteSource::Nothing
    } else {
        PasteSource::Picture
    }
}

/// Whether `text` has the shape of a copy marker (the page checks what it is about to write).
#[must_use]
pub fn is_copy_marker(text: &str) -> bool {
    text.strip_prefix(COPY_MARKER_PREFIX)
        .is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &str = "curvyo-copy:0123456789abcdef";

    #[test]
    fn the_marker_beats_a_picture() {
        assert_eq!(
            pick_paste_source(MARKER, Some(MARKER), PasteRank::Image),
            PasteSource::Held
        );
    }

    /// A picture copied in Curvyo (PNG, no marker) or in another program after the object copy
    /// replaced the marker: the picture pastes.
    #[test]
    fn a_picture_without_the_marker_is_the_picture_even_with_a_held_copy() {
        assert_eq!(
            pick_paste_source("", Some(MARKER), PasteRank::Image),
            PasteSource::Picture
        );
        assert_eq!(
            pick_paste_source("", Some(MARKER), PasteRank::Refused),
            PasteSource::Picture
        );
    }

    /// Plain text copied elsewhere after an object copy: no fallback to the held copy.
    #[test]
    fn other_text_gives_nothing_even_with_a_held_copy() {
        assert_eq!(
            pick_paste_source("hello", Some(MARKER), PasteRank::None),
            PasteSource::Nothing
        );
        assert_eq!(
            pick_paste_source(MARKER, None, PasteRank::None),
            PasteSource::Nothing,
            "a marker of a copy the app no longer holds (forgotten) pastes nothing"
        );
    }

    #[test]
    fn the_marker_has_a_pinned_format() {
        assert!(is_copy_marker(MARKER));
        assert!(!is_copy_marker("curvyo-copy:xyz"));
        assert!(!is_copy_marker("curvyo-copy:0123456789abcde"));
        assert!(!is_copy_marker("copy:0123456789abcdef"));
    }
}
