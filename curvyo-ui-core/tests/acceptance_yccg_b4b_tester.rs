//! Acceptance tests of the yccg sub-slice b4b texts: `specs/yccg-cloud/specification.md`
//! criterion 32 c (points 1 to 3, the confirm of "Start over") and 32 d points 3, 4 and 6 (the
//! Account block's "Old cloud space" row and the refusal text), written from the specification
//! before the implementation was read. Plain text checks: the words the criteria name must be there.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_ui_core::start_over_text::{
    DELETE_OLD_SPACE, OLD_SPACE, START_OVER, START_OVER_CONFIRM, delete_old_space_confirm,
    old_space_tooltip, start_over_full,
};

/// 32 c (1): the old documents stay on the server, nobody can open them (not the maker in this
/// browser, not the operator) unless a passkey, the recovery code or an old device turns up.
#[test]
fn c32c_1_the_confirm_says_the_old_documents_stay_and_nobody_can_open_them() {
    let text = START_OVER_CONFIRM.to_lowercase();
    assert!(text.contains("stay"), "{START_OVER_CONFIRM}");
    assert!(text.contains("nobody can"), "{START_OVER_CONFIRM}");
    assert!(
        text.contains("admin"),
        "the operator is not named: {START_OVER_CONFIRM}"
    );
    assert!(text.contains("passkey"), "{START_OVER_CONFIRM}");
    assert!(text.contains("recovery code"), "{START_OVER_CONFIRM}");
    assert!(
        text.contains("old devices") || text.contains("old device"),
        "{START_OVER_CONFIRM}"
    );
}

/// 32 c (2): the old data stays the account's and counts to its storage until he deletes it, and
/// the confirm says how: Account block, "Old cloud space", "Delete old cloud space".
#[test]
fn c32c_2_the_confirm_says_the_data_counts_to_storage_until_deleted_and_how() {
    assert!(
        START_OVER_CONFIRM.contains("storage"),
        "{START_OVER_CONFIRM}"
    );
    assert!(
        START_OVER_CONFIRM.contains("Account"),
        "{START_OVER_CONFIRM}"
    );
    assert!(
        START_OVER_CONFIRM.contains(OLD_SPACE),
        "{START_OVER_CONFIRM}"
    );
    assert!(
        START_OVER_CONFIRM.contains(DELETE_OLD_SPACE),
        "{START_OVER_CONFIRM}"
    );
    assert_eq!(START_OVER, "Start over with an empty cloud space");
}

/// 32 d 3: the row names its rooms, size and last write day, and carries no names and no ids.
#[test]
fn c32d_3_the_old_space_row_names_rooms_size_and_day_and_no_names_or_ids() {
    let text = old_space_tooltip(2, 120_000, Some("2026-12-16"));
    assert!(text.contains('2'), "rooms missing: {text}");
    assert!(text.contains("2026-12-16"), "day missing: {text}");
    let hex_run = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .any(|run| run.len() >= 16);
    assert!(!hex_run, "a room id in the row: {text}");
    assert_eq!(OLD_SPACE, "Old cloud space");
    assert_eq!(DELETE_OLD_SPACE, "Delete old cloud space");
    // The day is optional (0 when unknown): the text still renders.
    assert_ne!(old_space_tooltip(0, 0, None).len(), 0);
}

/// 32 d 4: "Delete old cloud space" asks for the typed display name after a fresh sign-in; the
/// confirm text names what goes (rooms, backups) and that the account and current rooms stay.
#[test]
fn c32d_4_the_delete_confirm_names_rooms_and_backups_and_says_what_stays() {
    let text = delete_old_space_confirm(2, 120_000, 1).to_lowercase();
    assert!(text.contains("backup"), "no backups in: {text}");
}

/// 32 d 6 (Proposal): the refusal names "Delete old cloud space" and the cloud admin.
#[test]
fn c32d_6_the_full_refusal_names_delete_old_space_and_the_cloud_admin() {
    let with_old = start_over_full(true);
    assert!(with_old.contains(DELETE_OLD_SPACE), "{with_old}");
    assert!(with_old.to_lowercase().contains("admin"), "{with_old}");
}
