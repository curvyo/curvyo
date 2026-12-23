//! The words of a cloud's Recent (`specs/yccg-cloud` c3, `ux-notes.md` 21.8); names, folders,
//! times and clouds are passed in.

use crate::workspace_text::change_time_text;

/// The header of a cloud section's Recent.
pub const RECENT_HEADING: &str = "Recent";
/// The header's text link (the word of `specs/39n4-recent-documents`).
pub const CLEAR_LIST: &str = "Clear list";
/// Clear list's tooltip and description (criterion 50 b, e: never "erase" or "delete").
pub const CLEAR_TOOLTIP: &str = "Empties Recent on all your devices.";
/// The setting in My devices (criterion 50 c).
pub const KEEP_RECENT: &str = "Keep a recent list";
/// The setting's tooltip line and description.
pub const KEEP_RECENT_TOOLTIP: &str =
    "Your devices list the cloud documents you opened. The cloud cannot read the list.";

/// A row's state that replaces line 2 (ux-notes 21.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentRowState {
    /// Opens on a press.
    Normal,
    /// This document is being received.
    Receiving,
    /// Browser: not here and its room not reachable.
    NotAvailableOffline,
    /// Desktop: the workspace is arriving and this file is not there yet.
    NotOnThisComputer,
}

/// The section's accessible name: "Recent on cloud.lan".
#[must_use]
pub fn recent_section_name(cloud: &str) -> String {
    format!("Recent on {cloud}")
}

/// Line 2 of a row: "Box job / Sides".
#[must_use]
pub fn recent_line(workspace: &str, folders: &[String]) -> String {
    std::iter::once(workspace)
        .chain(folders.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" / ")
}

/// A row's tooltip: "Box job / Sides / Lid · Opened 2 Nov 12:03". Times are Unix seconds, local
/// `offset_minutes` east of UTC.
#[must_use]
pub fn recent_tooltip(
    workspace: &str,
    folders: &[String],
    name: &str,
    opened: u64,
    now: u64,
    offset_minutes: i32,
) -> String {
    format!(
        "{} / {name} · Opened {}",
        recent_line(workspace, folders),
        change_time_text(opened, now, offset_minutes)
    )
}

/// A row button's accessible name: "Lid, Box job / Sides", with the state appended.
#[must_use]
pub fn recent_row_name(name: &str, line: &str, state: RecentRowState) -> String {
    let tail = match state {
        RecentRowState::Normal => "",
        RecentRowState::Receiving => ", receiving",
        RecentRowState::NotAvailableOffline => ", not available offline",
        RecentRowState::NotOnThisComputer => ", not on this computer",
    };
    format!("{name}, {line}{tail}")
}

/// The remove button's name and tooltip: "Remove Lid from Recent" (criterion 50 a, e).
#[must_use]
pub fn remove_from_recent(name: &str) -> String {
    format!("Remove {name} from Recent")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_row() {
        let folders = vec!["Sides".to_owned()];
        assert_eq!(recent_line("Box job", &folders), "Box job / Sides");
        assert_eq!(recent_line("Box job", &[]), "Box job");
        assert_eq!(recent_section_name("cloud.lan"), "Recent on cloud.lan");
        assert_eq!(remove_from_recent("Lid"), "Remove Lid from Recent");
        assert_eq!(
            recent_row_name(
                "Lid",
                "Box job / Sides",
                RecentRowState::NotAvailableOffline
            ),
            "Lid, Box job / Sides, not available offline"
        );
        // 2 Nov 2026 12:03 UTC, read on 3 Dec 2026.
        let opened = 1_793_620_980;
        assert_eq!(
            recent_tooltip("Box job", &folders, "Lid", opened, opened + 31 * 86_400, 0),
            "Box job / Sides / Lid · Opened 2 Nov 12:03"
        );
    }

    #[test]
    fn the_surface_never_says_erase_or_delete() {
        for text in [CLEAR_LIST, CLEAR_TOOLTIP, KEEP_RECENT, KEEP_RECENT_TOOLTIP] {
            let lower = text.to_lowercase();
            assert!(
                !lower.contains("erase") && !lower.contains("delete"),
                "{text}"
            );
        }
        assert!(!remove_from_recent("Lid").to_lowercase().contains("delete"));
    }
}
