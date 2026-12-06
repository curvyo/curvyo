//! The sentences of copy, paste and duplicate (`specs/0175-editing-basics` UX notes section 6 and
//! 8): what was skipped or refused, and what the screen reader says.

/// Ctrl+C or Ctrl+D with nothing selected (criteria 8, 29).
pub const CLIPBOARD_NOTHING_SELECTED_NOTICE: &str = "Nothing selected.";
/// The marker write of a copy was rejected: the in-app copy was forgotten (criterion 13).
pub const COPY_NOTHING_ON_CLIPBOARD_NOTICE: &str =
    "Could not copy. Nothing is on the clipboard from this copy.";
/// A paste inside a read-only group of a laser page (criterion 9).
pub const READ_ONLY_GROUP_PASTE_NOTICE: &str = "This group is read-only. Nothing was pasted.";
/// A paste the document refused for another reason (nothing was changed).
pub const PASTE_FAILED_NOTICE: &str = "Could not paste. Nothing was changed.";
/// A paste of pictures or fonts that would pass the project's limit (ADR 0047 section 3).
pub const PASTE_TOO_BIG_NOTICE: &str =
    "The pictures and fonts would take the project over its limit. Nothing was pasted.";

/// What a copy or a duplicate does, for the sentences about what it skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkippedBy {
    /// Ctrl+C.
    Copy,
    /// Ctrl+D.
    Duplicate,
}

impl SkippedBy {
    const fn past(self) -> &'static str {
        match self {
            Self::Copy => "copied",
            Self::Duplicate => "duplicated",
        }
    }
}

fn objects(count: usize) -> String {
    if count == 1 {
        "1 object".to_owned()
    } else {
        format!("{count} objects")
    }
}

/// `"2 locked"`, `"1 hidden object"` in the form "2 locked objects".
fn with_state(count: usize, state: &str) -> String {
    if count == 1 {
        format!("1 {state} object")
    } else {
        format!("{count} {state} objects")
    }
}

/// `"2 locked objects were not copied."` and its mixed forms (criterion 9); `None` when nothing
/// was skipped.
#[must_use]
pub fn clipboard_skipped_notice(by: SkippedBy, locked: usize, hidden: usize) -> Option<String> {
    let what = match (locked, hidden) {
        (0, 0) => return None,
        (l, 0) => with_state(l, "locked"),
        (0, h) => with_state(h, "hidden"),
        (l, h) => format!("{l} locked and {}", with_state(h, "hidden")),
    };
    let verb = if locked + hidden == 1 { "was" } else { "were" };
    Some(format!("{what} {verb} not {}.", by.past()))
}

/// The refusal when every selected object is locked or hidden (criterion 9).
#[must_use]
pub fn all_skipped_notice(by: SkippedBy, locked: bool, hidden: bool) -> String {
    let who = match (locked, hidden) {
        (true, true) => "Locked and hidden objects",
        (true, false) => "Locked objects",
        _ => "Hidden objects",
    };
    match by {
        SkippedBy::Copy => format!("{who} cannot be copied. Nothing was copied."),
        SkippedBy::Duplicate => format!("{who} cannot be duplicated. Nothing was changed."),
    }
}

/// The refusal of a paste into a target that is locked, hidden or read-only (criteria 9, 38):
/// `kind` is `"layer"` or `"path"`, `state` `"locked"` or `"hidden"`.
#[must_use]
pub fn target_refusal_notice(kind: &str, name: &str, state: &str) -> String {
    if kind == "layer" {
        format!("The layer {name} is {state}. Nothing was pasted.")
    } else {
        format!("The {kind} is {state}. Nothing was pasted.")
    }
}

/// What the screen reader hears after a copy (UX notes section 8).
#[must_use]
pub fn copied_announcement(count: usize) -> String {
    format!("Copied {}.", objects(count))
}

/// What the screen reader hears after a paste.
#[must_use]
pub fn pasted_announcement(count: usize) -> String {
    format!("Pasted {}.", objects(count))
}

/// What the screen reader hears after a duplicate.
#[must_use]
pub fn duplicated_announcement(count: usize) -> String {
    format!("Duplicated {}.", objects(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_skipped_is_counted_in_the_ux_sentences() {
        assert_eq!(clipboard_skipped_notice(SkippedBy::Copy, 0, 0), None);
        assert_eq!(
            clipboard_skipped_notice(SkippedBy::Copy, 2, 0).unwrap(),
            "2 locked objects were not copied."
        );
        assert_eq!(
            clipboard_skipped_notice(SkippedBy::Duplicate, 0, 1).unwrap(),
            "1 hidden object was not duplicated."
        );
        assert_eq!(
            clipboard_skipped_notice(SkippedBy::Duplicate, 1, 2).unwrap(),
            "1 locked and 2 hidden objects were not duplicated."
        );
    }

    #[test]
    fn a_selection_that_is_all_skipped_is_refused_in_words() {
        assert_eq!(
            all_skipped_notice(SkippedBy::Copy, true, false),
            "Locked objects cannot be copied. Nothing was copied."
        );
        assert_eq!(
            all_skipped_notice(SkippedBy::Duplicate, false, true),
            "Hidden objects cannot be duplicated. Nothing was changed."
        );
        assert_eq!(
            all_skipped_notice(SkippedBy::Duplicate, true, true),
            "Locked and hidden objects cannot be duplicated. Nothing was changed."
        );
    }

    #[test]
    fn a_locked_target_names_itself() {
        assert_eq!(
            target_refusal_notice("layer", "Cut", "locked"),
            "The layer Cut is locked. Nothing was pasted."
        );
        assert_eq!(
            target_refusal_notice("path", "", "hidden"),
            "The path is hidden. Nothing was pasted."
        );
    }

    #[test]
    fn the_screen_reader_counts() {
        assert_eq!(copied_announcement(3), "Copied 3 objects.");
        assert_eq!(pasted_announcement(1), "Pasted 1 object.");
        assert_eq!(duplicated_announcement(2), "Duplicated 2 objects.");
    }
}
