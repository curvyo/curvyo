//! The words of Start over with an empty cloud space, the old cloud space it leaves included
//! (`specs/yccg-cloud/ux-notes.md` 17.7, 17.8, 17.11; b4b).
//!
//! Numbers, days and the provider are passed in. The frontend only wires them.

use crate::account_text::throttled_text_for_wait;
use crate::cloud_storage_text::size_text;

/// "Old cloud space", one spelling for the row, the confirm and the refusal.
macro_rules! old_space {
    () => {
        "Old cloud space"
    };
}

/// "Delete old cloud space", one spelling for the button, the confirm and the refusal.
macro_rules! delete_old_space {
    () => {
        "Delete old cloud space"
    };
}

/// The destructive button under the honest text.
pub const START_OVER: &str = "Start over with an empty cloud space";
/// The confirm's sentence (criterion 32c (1) and (2)).
pub const START_OVER_CONFIRM: &str = concat!(
    "Start over with an empty cloud space? Your old documents stay stored on this cloud, encrypted. This browser cannot open them, and nobody can, not the cloud admin either, unless a passkey, your recovery code or one of your old devices turns up. They count to your account's storage until you delete them: in Account, under ",
    old_space!(),
    ", press ",
    delete_old_space!(),
    " (with a new sign-in). This browser becomes the first of your new devices."
);
/// The confirm's destructive button.
pub const SIGN_IN_AND_START_OVER: &str = "Sign in and start over";
/// Outcome `other-account`.
pub const START_OVER_OTHER_ACCOUNT: &str = "You signed in as another account. Nothing changed.";
/// Outcome `incomplete`.
pub const START_OVER_INCOMPLETE: &str = "Sign-in did not complete. Nothing changed.";
/// Outcome `failed` (and every answer without its own sentence).
pub const START_OVER_FAILED: &str = "Could not start over. Nothing changed.";
/// The continuation of state S.
pub const START_EMPTY: &str = "Start with an empty cloud space";
/// The continuation's tooltip and accessible description.
pub const START_EMPTY_TOOLTIP: &str =
    "Makes this browser the first of your new devices. Your old cloud space stays as it is.";
/// The continuation while it runs.
pub const STARTING: &str = "Starting...";
/// A return `done` in a tab that is not the browser's device: it founds nothing there. It does not
/// say that nothing changed, since the old space is set aside by then.
pub const START_OVER_OTHER_TAB: &str =
    "This device is open in another tab. Close the other tab, then try again.";
/// Line 1 of the old cloud space's row.
pub const OLD_SPACE: &str = old_space!();
/// The row's action.
pub const DELETE_OLD_SPACE: &str = delete_old_space!();
/// Outcome `failed` of Delete old cloud space, also `deleted` while an old space is still named.
pub const DELETE_OLD_FAILED: &str =
    "Could not delete all of your old cloud space. Try again to delete what is left.";

/// Why the continuation could not found the new group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotStarted {
    /// No connection to the cloud.
    NotConnected,
    /// No answer within 30 s.
    Timeout,
    /// The cloud could not store the group.
    Store,
    /// This browser could not write the new group's keys; nothing was linked.
    KeysNotStored,
}

impl NotStarted {
    /// The cause inside "... could not start your devices: <cause>."; `None` for the keys, which
    /// have a sentence of their own.
    pub(crate) fn cause(self) -> Option<&'static str> {
        match self {
            Self::NotConnected => Some("not connected"),
            Self::Timeout => Some("the server did not answer in time"),
            Self::Store => Some("the cloud could not save it"),
            Self::KeysNotStored => None,
        }
    }
}

/// Outcome `not-fresh`: "Keycloak did not ask for your sign-in again. Nothing changed."
#[must_use]
pub fn start_over_not_fresh(provider: &str) -> String {
    format!("{provider} did not ask for your sign-in again. Nothing changed.")
}

/// Outcome `unreachable`: "Cannot reach Keycloak. Nothing changed."
#[must_use]
pub fn start_over_unreachable(provider: &str) -> String {
    format!("Cannot reach {provider}. Nothing changed.")
}

/// Outcome `throttled`, for the wait in seconds the cloud names.
#[must_use]
pub fn start_over_throttled(seconds: u64) -> String {
    format!("{} Nothing changed.", throttled_text_for_wait(seconds))
}

/// Outcome `full`: with an old space it names Delete old cloud space.
#[must_use]
pub fn start_over_full(has_old: bool) -> String {
    if has_old {
        format!(
            "Your account's storage on this cloud is full: press {DELETE_OLD_SPACE} in Account or ask your cloud admin for more. Nothing changed."
        )
    } else {
        "Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed.".to_owned()
    }
}

/// The continuation's refusal line.
#[must_use]
pub fn not_started(reason: NotStarted) -> String {
    let Some(why) = reason.cause() else {
        return "This browser could not store the keys of your new devices, so nothing was linked. Your old cloud space stays as it is.".to_owned();
    };
    format!(
        "This browser could not start your new devices: {why}. Your old cloud space stays as it is."
    )
}

/// "1 room", "4 rooms".
fn rooms_count(rooms: u64) -> String {
    if rooms == 1 {
        "1 room".to_owned()
    } else {
        format!("{rooms} rooms")
    }
}

/// What the old space holds, as the person knows it: `rooms` of the cloud's count, of which
/// `lists` are the old device groups' own rooms (their lists of devices). Without lists the
/// cloud's own word "rooms" ("4 rooms"); with them, workspaces and device lists apart, so two
/// workspaces do not read "3 rooms" (UX review b4b minor 6).
struct Held {
    rooms: u64,
    lists: u64,
}

impl Held {
    fn workspaces(&self) -> u64 {
        self.rooms.saturating_sub(self.lists)
    }

    fn count(&self) -> String {
        if self.lists == 0 {
            return rooms_count(self.rooms);
        }
        let lists = if self.lists == 1 {
            "your device list".to_owned()
        } else {
            format!("{} device lists", self.lists)
        };
        match self.workspaces() {
            0 => lists,
            1 => format!("1 workspace and {lists}"),
            n => format!("{n} workspaces and {lists}"),
        }
    }

    /// The workspaces' part of the delete confirm: the shared-room warning, the local copies.
    fn shared_and_copies(&self) -> (&'static str, &'static str) {
        match (self.lists, self.workspaces(), self.rooms) {
            (_, _, 0) => ("", ""),
            (0, _, 1) => (
                "A room you shared is deleted for everyone in it.",
                "Devices that still hold the rooms keep their copies as local files.",
            ),
            (0, _, _) => (
                "Rooms you shared are deleted for everyone in them.",
                "Devices that still hold the rooms keep their copies as local files.",
            ),
            (_, 0, _) => ("", ""),
            (_, 1, _) => (
                "A workspace you shared is deleted for everyone in it.",
                "Devices that still hold the workspace keep their copies as local files.",
            ),
            _ => (
                "Workspaces you shared are deleted for everyone in them.",
                "Devices that still hold the workspaces keep their copies as local files.",
            ),
        }
    }
}

/// The row's tooltip: "4 rooms, 1.2 GB, last changed 3 Dec 2026. Stored until you delete them."
/// (`day` is the last write as a local-zone day, `None` when unknown); no rooms: "Key backups
/// only. Stored until you delete them."
#[must_use]
pub fn old_space_tooltip(rooms: u64, bytes: u64, day: Option<&str>) -> String {
    old_space_tooltip_with_lists(rooms, 0, bytes, day)
}

/// `old_space_tooltip` for a cloud that names the old device groups' rooms (`lists` of the
/// `rooms`): "2 workspaces and your device list, 1.2 GB, last changed 3 Dec 2026. Stored until
/// you delete them."
#[must_use]
pub fn old_space_tooltip_with_lists(
    rooms: u64,
    lists: u64,
    bytes: u64,
    day: Option<&str>,
) -> String {
    if rooms == 0 {
        return "Key backups only. Stored until you delete them.".to_owned();
    }
    let changed = day.map_or_else(String::new, |day| format!(", last changed {day}"));
    let count = Held { rooms, lists }.count();
    let mut letters = count.chars();
    let sentence_start: String = letters
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect());
    format!(
        "{sentence_start}, {}{changed}. Stored until you delete them.",
        size_text(bytes)
    )
}

/// The confirm of Delete old cloud space (`ux-notes.md` 17.8), with the 1 room, no backups and no
/// rooms forms.
#[must_use]
pub fn delete_old_space_confirm(rooms: u64, bytes: u64, backups: u64) -> String {
    delete_old_space_confirm_with_lists(rooms, 0, bytes, backups)
}

/// `delete_old_space_confirm` for a cloud that names the old device groups' rooms (`lists` of the
/// `rooms`): "Delete your old cloud space, 2 workspaces and your device list (1.2 GB)? ...".
#[must_use]
pub fn delete_old_space_confirm_with_lists(
    rooms: u64,
    lists: u64,
    bytes: u64,
    backups: u64,
) -> String {
    const BACKUPS: &str =
        "Its key backups are deleted too: old recovery codes and passkey backups stop working.";
    if rooms == 0 {
        return format!("Delete your old cloud space? {BACKUPS} This cannot be undone.");
    }
    let held = Held { rooms, lists };
    let (shared, copies) = held.shared_and_copies();
    let mut parts = Vec::new();
    for part in [shared, if backups == 0 { "" } else { BACKUPS }, copies] {
        if !part.is_empty() {
            parts.push(part);
        }
    }
    parts.push("This cannot be undone.");
    format!(
        "Delete your old cloud space, {} ({})? {}",
        held.count(),
        size_text(bytes),
        parts.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices_text::BROWSER_OTHER_TAB;

    #[test]
    fn the_fixed_words_are_the_ux_notes() {
        assert_eq!(START_OVER, "Start over with an empty cloud space");
        assert_eq!(SIGN_IN_AND_START_OVER, "Sign in and start over");
        assert_eq!(START_EMPTY, "Start with an empty cloud space");
        assert_eq!(STARTING, "Starting...");
        assert_eq!(OLD_SPACE, "Old cloud space");
        assert_eq!(DELETE_OLD_SPACE, "Delete old cloud space");
        assert!(START_OVER_CONFIRM.contains("count to your account's storage until you delete them: in Account, under Old cloud space, press Delete old cloud space (with a new sign-in)"));
        assert!(
            START_OVER_CONFIRM.contains(
                "unless a passkey, your recovery code or one of your old devices turns up"
            )
        );
        for outcome in [
            START_OVER_OTHER_ACCOUNT,
            START_OVER_INCOMPLETE,
            START_OVER_FAILED,
        ] {
            assert!(outcome.ends_with(" Nothing changed."), "{outcome}");
        }
        assert_eq!(
            START_OVER_OTHER_TAB,
            format!("{BROWSER_OTHER_TAB} Close the other tab, then try again.")
        );
    }

    #[test]
    fn the_outcomes_name_the_provider_and_the_wait() {
        assert_eq!(
            start_over_not_fresh("Keycloak"),
            "Keycloak did not ask for your sign-in again. Nothing changed."
        );
        assert_eq!(
            start_over_unreachable("Keycloak"),
            "Cannot reach Keycloak. Nothing changed."
        );
        assert_eq!(
            start_over_throttled(240),
            "Too many sign-in attempts from this network. Try again in 4 minutes. Nothing changed."
        );
        assert!(
            start_over_full(true)
                .contains("press Delete old cloud space in Account or ask your cloud admin")
        );
        assert_eq!(
            start_over_full(false),
            "Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed."
        );
        assert_eq!(
            not_started(NotStarted::NotConnected),
            "This browser could not start your new devices: not connected. Your old cloud space stays as it is."
        );
        assert!(not_started(NotStarted::Timeout).contains(": the server did not answer in time."));
        assert!(not_started(NotStarted::Store).contains(": the cloud could not save it."));
        assert_eq!(
            not_started(NotStarted::KeysNotStored),
            "This browser could not store the keys of your new devices, so nothing was linked. Your old cloud space stays as it is."
        );
    }

    #[test]
    fn workspaces_and_device_lists_are_counted_apart() {
        assert_eq!(
            old_space_tooltip_with_lists(3, 1, 1_200_000_000, Some("3 Dec 2026")),
            "2 workspaces and your device list, 1.2 GB, last changed 3 Dec 2026. Stored until you delete them."
        );
        assert_eq!(
            old_space_tooltip_with_lists(7, 3, 2_100_000, None),
            "4 workspaces and 3 device lists, 2.1 MB. Stored until you delete them."
        );
        assert_eq!(
            old_space_tooltip_with_lists(1, 1, 2_100_000, None),
            "Your device list, 2.1 MB. Stored until you delete them."
        );
        assert_eq!(
            old_space_tooltip_with_lists(2, 1, 2_100_000, None),
            "1 workspace and your device list, 2.1 MB. Stored until you delete them."
        );
        assert_eq!(
            delete_old_space_confirm_with_lists(3, 1, 1_200_000_000, 2),
            "Delete your old cloud space, 2 workspaces and your device list (1.2 GB)? Workspaces you shared are deleted for everyone in them. Its key backups are deleted too: old recovery codes and passkey backups stop working. Devices that still hold the workspaces keep their copies as local files. This cannot be undone."
        );
        assert_eq!(
            delete_old_space_confirm_with_lists(1, 1, 2_100_000, 0),
            "Delete your old cloud space, your device list (2.1 MB)? This cannot be undone."
        );
        assert_eq!(
            delete_old_space_confirm_with_lists(2, 1, 2_100_000, 0),
            "Delete your old cloud space, 1 workspace and your device list (2.1 MB)? A workspace you shared is deleted for everyone in it. Devices that still hold the workspace keep their copies as local files. This cannot be undone."
        );
    }

    #[test]
    fn the_row_tooltip_and_the_confirm_have_their_forms() {
        assert_eq!(
            old_space_tooltip(4, 1_200_000_000, Some("3 Dec 2026")),
            "4 rooms, 1.2 GB, last changed 3 Dec 2026. Stored until you delete them."
        );
        assert_eq!(
            old_space_tooltip(4, 1_200_000_000, None),
            "4 rooms, 1.2 GB. Stored until you delete them."
        );
        assert_eq!(
            old_space_tooltip(0, 0, Some("3 Dec 2026")),
            "Key backups only. Stored until you delete them."
        );
        assert_eq!(
            delete_old_space_confirm(4, 1_200_000_000, 2),
            "Delete your old cloud space, 4 rooms (1.2 GB)? Rooms you shared are deleted for everyone in them. Its key backups are deleted too: old recovery codes and passkey backups stop working. Devices that still hold the rooms keep their copies as local files. This cannot be undone."
        );
        assert_eq!(
            delete_old_space_confirm(1, 2_100_000, 0),
            "Delete your old cloud space, 1 room (2.1 MB)? A room you shared is deleted for everyone in it. Devices that still hold the rooms keep their copies as local files. This cannot be undone."
        );
        assert_eq!(
            delete_old_space_confirm(0, 0, 1),
            "Delete your old cloud space? Its key backups are deleted too: old recovery codes and passkey backups stop working. This cannot be undone."
        );
    }
}
