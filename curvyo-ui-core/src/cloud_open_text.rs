//! The words of getting a cloud document onto this device (`specs/yccg-cloud/ux-notes.md` 20.2
//! to 20.4, 20.8 and the text table 20.12): receiving, cancel, not opened, not available
//! offline, on this device, Keep on this device, Not in sync. Names, sizes and causes are passed
//! in; the frontend only wires them.

use crate::cloud_storage_text::size_text;

/// The receiving row's button.
pub const CANCEL: &str = "Cancel";
/// A row state while the room cannot be reached and the thing is not here (20.3).
pub const NOT_AVAILABLE_OFFLINE: &str = "Not available offline";
/// The row name's part of a document on this device (20.3).
pub const ON_DEVICE_NAME: &str = ", on this device";
/// The tooltip's part of a workspace whose documents are all here (20.3).
pub const ON_DEVICE_TOOLTIP: &str = " · On this device";
/// The header toggle (20.4); its name does not change with its state.
pub const KEEP_ON_DEVICE: &str = "Keep on this device";
/// The row name's part of a kept workspace (20.4).
pub const KEPT_NAME: &str = ", kept on this device";
/// The tooltip's part of a kept workspace (20.4).
pub const KEPT_TOOLTIP: &str = " · Kept on this device";
/// The state of a document whose change from another device does not apply (20.8).
pub const NOT_IN_SYNC: &str = "Not in sync";
/// Its tooltip and description.
pub const NOT_IN_SYNC_REASON: &str = "A change from another device could not be applied here.";

/// Why an opening did not end (20.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotOpened {
    /// The connection dropped.
    ConnectionLost,
    /// No answer in 30 s.
    NoAnswer,
    /// This browser's storage refused the write after eviction.
    StorageFull,
    /// The server refused.
    Refused,
}

/// "Receiving 1.2 of 3.4 MB" (sizes by [`size_text`]; the unit once when both share it, and
/// nothing yet is "0").
#[must_use]
pub fn receiving_part(done: u64, total: u64) -> String {
    let done_text = size_text(done.min(total));
    let total_text = size_text(total);
    let unit = |text: &str| text.rsplit(' ').next().unwrap_or_default().to_owned();
    let done_shown = if done == 0 {
        "0".to_owned()
    } else if unit(&done_text) == unit(&total_text) {
        done_text
            .rsplit_once(' ')
            .map_or(done_text.clone(), |(n, _)| n.to_owned())
    } else {
        done_text
    };
    format!("Receiving {done_shown} of {total_text}")
}

/// The hidden status when a row starts receiving: "Receiving Lid...".
#[must_use]
pub fn receiving_status(name: &str) -> String {
    format!("Receiving {name}...")
}

/// The accessible name of the Cancel button: "Cancel opening Lid".
#[must_use]
pub fn cancel_opening(name: &str) -> String {
    format!("{CANCEL} opening {name}")
}

/// The alert of an opening that did not end: "Lid was not opened: the connection was lost.".
#[must_use]
pub fn not_opened(name: &str, why: NotOpened) -> String {
    let cause = match why {
        NotOpened::ConnectionLost => "the connection was lost.",
        NotOpened::NoAnswer => "the server did not answer in time.",
        NotOpened::StorageFull => "this browser's storage is full.",
        NotOpened::Refused => "the server refused it.",
    };
    format!("{name} was not opened: {cause}")
}

/// The reason of a row that is not here while the room cannot be reached (52 d).
#[must_use]
pub fn not_here_reason(name: &str) -> String {
    format!("{name} is not on this device. Connect to open it.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receiving_shows_the_unit_once_and_never_passes_the_total() {
        assert_eq!(
            receiving_part(1_200_000, 3_400_000),
            "Receiving 1.2 of 3.4 MB"
        );
        assert_eq!(
            receiving_part(850_000, 3_400_000),
            "Receiving 850 kB of 3.4 MB"
        );
        assert_eq!(
            receiving_part(9_000_000, 3_400_000),
            "Receiving 3.4 of 3.4 MB"
        );
        assert_eq!(receiving_part(0, 500), "Receiving 0 of 500 B");
        // Nothing yet reads in the total's unit too (UX review of c2/c3, S1).
        assert_eq!(receiving_part(0, 1_900_000), "Receiving 0 of 1.9 MB");
    }

    #[test]
    fn the_sentences_of_20_12_word_for_word() {
        assert_eq!(receiving_status("Lid"), "Receiving Lid...");
        assert_eq!(cancel_opening("Lid"), "Cancel opening Lid");
        assert!(cancel_opening("Lid").contains(CANCEL));
        assert_eq!(
            not_opened("Lid", NotOpened::ConnectionLost),
            "Lid was not opened: the connection was lost."
        );
        assert_eq!(
            not_opened("Box job", NotOpened::NoAnswer),
            "Box job was not opened: the server did not answer in time."
        );
        assert_eq!(
            not_opened("Lid", NotOpened::StorageFull),
            "Lid was not opened: this browser's storage is full."
        );
        assert_eq!(
            not_opened("Lid", NotOpened::Refused),
            "Lid was not opened: the server refused it."
        );
        assert_eq!(
            not_here_reason("Lid"),
            "Lid is not on this device. Connect to open it."
        );
        assert_eq!(NOT_AVAILABLE_OFFLINE, "Not available offline");
        assert_eq!(KEEP_ON_DEVICE, "Keep on this device");
        assert_eq!(
            (KEPT_NAME, KEPT_TOOLTIP),
            (", kept on this device", " · Kept on this device")
        );
        assert_eq!(
            (ON_DEVICE_NAME, ON_DEVICE_TOOLTIP),
            (", on this device", " · On this device")
        );
        assert_eq!(
            NOT_IN_SYNC_REASON,
            "A change from another device could not be applied here."
        );
    }
}
