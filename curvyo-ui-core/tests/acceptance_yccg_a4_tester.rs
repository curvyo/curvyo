//! Acceptance tests of cloud PR a4 "Room full and delete from server" for the app's words
//! (`specs/yccg-cloud`, criteria 11, 12 and 16; `ux-notes.md` section 7). Written by the tester
//! from the specification and the UX notes; the texts are checked verbatim.
//!
//! Not covered here (no function of this crate to call): where the usage sits (tooltip and
//! description only, no permanent line), the Workspace block's button and its focus order, and the
//! 400 ms arming of "Delete". Those are the frontend's; see the report of the PR.

use curvyo_ui_core::cloud_storage_text::{
    CANNOT_STORE_ALERT, DELETE_BUTTON, DELETED_STATE, DELETING, ONLY_ADMIN, almost_full,
    almost_full_line, cannot_store_state, delete_confirm, delete_timeout, deleted_alert,
    full_alert, full_state, size_text, usage_description,
};

const GB2: u64 = 2_000_000_000;

// ---- criterion 11: the usage text (tooltip and description) -------------------------------------

/// Criterion 11 and UX 7.1: sizes in decimal units, one decimal under 10 ("850 MB", "1.2 GB",
/// "12 GB").
#[test]
fn a4_c11_sizes_are_decimal_with_one_decimal_under_ten() {
    assert_eq!(size_text(850_000_000), "850 MB");
    assert_eq!(size_text(1_200_000_000), "1.2 GB");
    assert_eq!(size_text(12_000_000_000), "12 GB");
    assert_eq!(size_text(2_000_000_000), "2 GB");
}

/// Criterion 11 and UX 7.1: the tooltip and the description read "Server storage: <used> of
/// <quota>.".
#[test]
fn a4_c11_the_usage_description_is_the_ux_sentence() {
    assert_eq!(
        usage_description(1_200_000_000, GB2),
        "Server storage: 1.2 GB of 2 GB."
    );
}

/// UX 7.1: a room with no quota has no usage line at all.
#[test]
fn a4_c11_a_room_without_a_quota_has_no_usage_text() {
    assert_eq!(usage_description(1_200_000_000, 0), "");
}

/// Criterion 11 and UX 7.2: the status line starts at 90 percent, not at 89.
#[test]
fn a4_c11_almost_full_starts_at_ninety_percent() {
    assert!(
        !almost_full(1_780_000_000, GB2),
        "89 percent is not yet almost full"
    );
    assert!(almost_full(1_800_000_000, GB2), "90 percent is almost full");
    assert!(almost_full(GB2, GB2), "100 percent is almost full");
}

/// Criterion 11 and UX 7.2: the status line from 90 percent, verbatim.
#[test]
fn a4_c11_the_almost_full_line_is_the_ux_sentence() {
    assert_eq!(
        almost_full_line("Box job", 1_800_000_000, GB2),
        "Box job is almost full on the server: 1.8 GB of 2 GB."
    );
}

/// Criterion 11 and UX 7.2: the refused write at 100 percent, verbatim.
#[test]
fn a4_c11_the_full_alert_is_the_ux_sentence() {
    assert_eq!(
        full_alert("Box job", GB2),
        "Box job is full on the server (2 GB). New changes stay on this device until the cloud's operator raises the limit."
    );
}

/// UX 7.2: the sync state of a full room, with the count of waiting changes.
#[test]
fn a4_c11_the_full_state_names_the_waiting_changes() {
    assert_eq!(full_state(3), "Server full, 3 changes waiting");
}

// ---- criterion 16: the server cannot store (app part) ------------------------------------------

/// Criterion 16 and UX 7.3: the state and the alert, verbatim.
#[test]
fn a4_c16_the_cannot_store_state_and_alert_are_the_ux_sentences() {
    assert_eq!(
        cannot_store_state(2),
        "Server cannot store, 2 changes waiting"
    );
    assert_eq!(
        CANNOT_STORE_ALERT,
        "The server cannot store changes. They are kept on this device. Ask the cloud's operator to check its disk."
    );
}

// ---- criterion 12: delete from server, the words of the Share tab ------------------------------

/// Criterion 12 and UX 7.4: the confirm sentence names what is deleted and what stays, verbatim
/// for the example of the UX notes.
#[test]
fn a4_c12_the_confirm_sentence_names_what_is_deleted_and_what_stays() {
    assert_eq!(
        delete_confirm("Box job", 3, &["Ben"]),
        "Delete Box job from the server? Its data there is deleted for your 3 devices and for Ben. Every device keeps its copy as local files."
    );
}

/// UX 7.4: at most two other makers are named; the rest are counted.
#[test]
fn a4_c12_the_confirm_sentence_names_at_most_two_other_makers() {
    let sentence = delete_confirm("Box job", 3, &["Ben", "Ann", "Carl", "Dana"]);
    assert!(sentence.contains("2 other people"), "sentence: {sentence}");
    assert!(
        !sentence.contains("Carl") && !sentence.contains("Dana"),
        "more than two names: {sentence}"
    );
    assert!(sentence.ends_with("Every device keeps its copy as local files."));
}

/// Criterion 12 and UX 7.4: the button, the busy state and the admin-only reason, verbatim.
#[test]
fn a4_c12_the_button_and_its_words_are_the_ux_texts() {
    assert_eq!(DELETE_BUTTON, "Delete from server");
    assert_eq!(DELETING, "Deleting...");
    assert_eq!(ONLY_ADMIN, "Only an admin can delete it from the server.");
}

/// Criterion 12 and UX 7.4 (note 2026-12-13): a deletion that the server did not answer in 30 s
/// says only that, because the app cannot know whether the server deleted.
#[test]
fn a4_c12_a_timeout_says_only_that_the_server_did_not_answer() {
    assert_eq!(
        delete_timeout("Box job"),
        "Could not delete Box job from the server: the server did not answer in time."
    );
}

/// Criterion 12 and UX 7.5: the other devices learn of the deletion, keep their copy and see
/// the state "Deleted on the server".
#[test]
fn a4_c12_the_other_devices_are_told_and_keep_their_copy() {
    assert_eq!(
        deleted_alert("Box job"),
        "Box job was deleted on the server. Your copy stays here as local files."
    );
    assert_eq!(DELETED_STATE, "Deleted on the server");
}
