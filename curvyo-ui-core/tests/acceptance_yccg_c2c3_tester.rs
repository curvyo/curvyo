//! Acceptance tests of the visible words of yccg slices c2 and c3 (`specs/yccg-cloud` criteria
//! 41 e, 49 c, 50, 52 a to d, 53 a and b), through ui-core's public text functions.
//!
//! Written from the specification before the production code was read. Runs against: the pure
//! text functions, no clock, no I/O.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{UnixMillis, WorkspaceSummary};
use curvyo_ui_core::cloud_list_text::{
    RowHere, RowPlace, row_name, row_name_here, row_tooltip_here,
};
use curvyo_ui_core::cloud_open_text::{
    KEEP_ON_DEVICE, NOT_AVAILABLE_OFFLINE, NOT_IN_SYNC, not_here_reason, receiving_part,
};
use curvyo_ui_core::cloud_recent_text::{
    CLEAR_LIST, CLEAR_TOOLTIP, KEEP_RECENT, RECENT_HEADING, RecentRowState, recent_line,
    recent_row_name, recent_section_name, remove_from_recent,
};
use curvyo_ui_core::devices_text::browser_storage_text;

fn summary() -> WorkspaceSummary {
    WorkspaceSummary {
        modified: None,
        bytes: None,
        documents: Some(20),
    }
}

/// 50: the words of `specs/39n4-recent-documents` and Frage enr4 A: "Empties", "Remove ... from
/// Recent", never "erase" or "delete".
#[test]
fn c3_50_the_words_of_recent() {
    assert_eq!(RECENT_HEADING, "Recent");
    assert_eq!(CLEAR_LIST, "Clear list");
    assert_eq!(CLEAR_TOOLTIP, "Empties Recent on all your devices.");
    assert_eq!(KEEP_RECENT, "Keep a recent list");
    assert_eq!(remove_from_recent("Lid"), "Remove Lid from Recent");
    for text in [
        CLEAR_LIST,
        CLEAR_TOOLTIP,
        KEEP_RECENT,
        &remove_from_recent("Lid"),
    ] {
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("erase") && !lower.contains("delete"),
            "{text}"
        );
    }
}

/// 49 c: a row's second line is the workspace and its folders; a section is named by its cloud.
#[test]
fn c3_49c_a_rows_lines_and_the_sections_name() {
    let folders = vec!["Sides".to_owned(), "Small".to_owned()];
    assert_eq!(recent_line("Box job", &folders), "Box job / Sides / Small");
    assert_eq!(recent_line("Box job", &[]), "Box job");
    assert_eq!(recent_section_name("cloud.lan"), "Recent on cloud.lan");
    // 66: two clouds give two differently named sections, never one merged.
    assert_ne!(
        recent_section_name("cloud.lan"),
        recent_section_name("friend.example")
    );
}

/// 52 d: a Recent row that is not here offline says "not available offline" in its name; the
/// visible word is exactly "Not available offline" and the reason names the document.
#[test]
fn c2_52d_not_available_offline_words() {
    assert_eq!(NOT_AVAILABLE_OFFLINE, "Not available offline");
    assert_eq!(
        not_here_reason("Lid"),
        "Lid is not on this device. Connect to open it."
    );
    let name = recent_row_name("Lid", "Box job", RecentRowState::NotAvailableOffline);
    assert_eq!(name, "Lid, Box job, not available offline");
    assert_eq!(
        recent_row_name("Lid", "Box job", RecentRowState::Normal),
        "Lid, Box job",
        "a row that opens carries no state"
    );
}

/// 52 c and 53 a: "on this device" and "kept on this device" live in the accessible name and
/// the tooltip of a workspace row only; with nothing held, nothing is added.
#[test]
fn c2_52c_53a_on_this_device_is_said_only_in_name_and_tooltip() {
    let s = summary();
    let now = UnixMillis::new(1_800_000_000_000);
    let place = RowPlace::InTheCloud { shared_with: 0 };
    let plain = row_name("Box job", &s, now, 0, place);
    assert_eq!(
        row_name_here("Box job", &s, now, 0, place, RowHere::Nothing),
        plain
    );
    assert_eq!(
        row_name_here("Box job", &s, now, 0, place, RowHere::OnDevice),
        format!("{plain}, on this device")
    );
    assert_eq!(
        row_name_here("Box job", &s, now, 0, place, RowHere::Kept),
        format!("{plain}, kept on this device")
    );
    let tip = row_tooltip_here(&s, now, 0, place, RowHere::Kept);
    assert!(tip.ends_with(" · Kept on this device"), "{tip}");
    let tip = row_tooltip_here(&s, now, 0, place, RowHere::OnDevice);
    assert!(tip.ends_with(" · On this device"), "{tip}");
}

/// 53 a, b: the toggle's name is "Keep on this device"; "Receiving 7 of 20" for a kept workspace
/// is a state word and the shown number never passes its total (47 c).
#[test]
fn c2_53_keep_and_receiving_words() {
    assert_eq!(KEEP_ON_DEVICE, "Keep on this device");
    let s = summary();
    let now = UnixMillis::new(1_800_000_000_000);
    assert_eq!(
        row_name("Lid kit", &s, now, 0, RowPlace::State("Receiving 7 of 20")),
        "Lid kit, receiving 7 of 20"
    );
    assert_eq!(
        receiving_part(1_200_000, 3_400_000),
        "Receiving 1.2 of 3.4 MB"
    );
    assert_eq!(
        receiving_part(9_000_000, 3_400_000),
        "Receiving 3.4 of 3.4 MB"
    );
}

/// 52 a: the storage line is the first number of what is kept and the second the cap.
#[test]
fn c2_52a_the_storage_line() {
    let line = browser_storage_text(
        120_000_000,
        500_000_000,
        &["Box job".into(), "Poster".into()],
    );
    assert_eq!(
        line,
        "Stored 120 MB of 500 MB on this device: Box job, Poster."
    );
    assert_eq!(
        browser_storage_text(0, 500_000_000, &[]),
        "Stored 0 MB of 500 MB on this device."
    );
}

/// 55 and the Not in sync words (ux-notes 20): the state word is exactly "Not in sync".
#[test]
fn c2_not_in_sync_word() {
    assert_eq!(NOT_IN_SYNC, "Not in sync");
}
