//! Acceptance tests of the yccg c1 texts (`specs/yccg-cloud/specification.md` criteria 44 (e),
//! 45 (a, c), 51 (c), 58, 60, 66, and the words of 55's register of the File tab).
//!
//! Written from the specification before the production code was read; the names of the
//! functions come from the public API of `curvyo_ui_core::cloud_list_text` (the only surface
//! they need). Runs against: pure functions and constants, no server, no UI, no browser.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{ByteCount, UnixMillis, WorkspaceSummary};
use curvyo_ui_core::cloud_list_text::{
    DOWNLOAD_COPY, KEYS_REASON, NEW_WORKSPACE, NOT_NOW, NotMade, ON_THIS_DEVICE_ONLY, RowPlace,
    SAVE_TO_CLOUD, cloud_full_alert, not_made, row_line, row_name, row_tooltip, section_name,
};

fn full_summary() -> WorkspaceSummary {
    WorkspaceSummary {
        modified: Some(UnixMillis::new(1_700_000_000_000)),
        bytes: Some(ByteCount(4_200_000)),
        documents: Some(6),
    }
}

fn empty_summary() -> WorkspaceSummary {
    WorkspaceSummary {
        modified: None,
        bytes: None,
        documents: None,
    }
}

const NOW: i64 = 1_700_100_000_000;

/// Criterion 44 e (Frage dfq7 B): the keys step's reason, now the tooltip of Make a recovery
/// code, and its "Not now" button, in the words of the spec.
#[test]
fn c1_44e_keys_step_reason_and_not_now_are_the_specified_words() {
    assert_eq!(
        KEYS_REASON,
        "Only this browser holds the keys to your documents."
    );
    assert_eq!(NOT_NOW, "Not now");
}

/// Criterion 44: the button is New workspace in the File tab.
#[test]
fn c1_44_the_button_says_new_workspace() {
    assert_eq!(NEW_WORKSPACE, "New workspace");
}

/// Criterion 45 a: a cloud row says "in the cloud" in its tooltip and accessible name, and does
/// not carry the exception word "On this device only".
#[test]
fn c1_45a_a_cloud_row_says_in_the_cloud_and_not_the_exception() {
    let tooltip = row_tooltip(
        &full_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::InTheCloud { shared_with: 0 },
    );
    assert!(tooltip.contains("In the cloud"), "{tooltip}");
    assert!(!tooltip.contains(ON_THIS_DEVICE_ONLY), "{tooltip}");

    let name = row_name(
        "Box job",
        &full_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::InTheCloud { shared_with: 0 },
    );
    assert!(name.starts_with("Box job"), "{name}");
    assert!(name.contains("in the cloud"), "{name}");
}

/// Criterion 45 a: the one visible "where" word on a row is the exception, "On this device only";
/// a device-only row does not claim the cloud.
#[test]
fn c1_45a_a_device_only_row_shows_the_exception_word() {
    let tooltip = row_tooltip(
        &full_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::OnThisDeviceOnly,
    );
    assert!(tooltip.contains(ON_THIS_DEVICE_ONLY), "{tooltip}");
    assert!(!tooltip.contains("In the cloud"), "{tooltip}");

    let name = row_name(
        "Poster",
        &full_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::OnThisDeviceOnly,
    );
    assert!(name.contains("on this device only"), "{name}");
    assert!(!name.contains("in the cloud"), "{name}");
}

/// Criterion 45 c: a summary without values shows no size, no time and no zero. Nothing like
/// "0 B" or "0 documents" comes out of the words of a row that has no summary yet.
#[test]
fn c1_45c_missing_summary_values_are_left_out_and_never_shown_as_zero() {
    assert_eq!(row_line(&empty_summary(), UnixMillis::new(NOW), 0), "");
    let tooltip = row_tooltip(
        &empty_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::InTheCloud { shared_with: 0 },
    );
    assert!(!tooltip.contains("0 B"), "{tooltip}");
    assert!(!tooltip.contains("0 documents"), "{tooltip}");
    assert!(!tooltip.contains("Changed"), "{tooltip}");
    let name = row_name(
        "Box job",
        &empty_summary(),
        UnixMillis::new(NOW),
        0,
        RowPlace::InTheCloud { shared_with: 0 },
    );
    assert!(!name.contains('0'), "{name}");
}

/// Criterion 51 c: the browser's offer of a copy of an open cloud document reads "Download a
/// copy".
#[test]
fn c1_51c_download_a_copy_word() {
    assert_eq!(DOWNLOAD_COPY, "Download a copy");
}

/// Criterion 58: the quota alert names the cloud, and the refusal of a save that does not fit
/// is a different reason from a full browser storage.
#[test]
fn c1_58_cloud_full_names_the_cloud_and_differs_from_a_full_browser() {
    let alert = cloud_full_alert("cloud.lan");
    assert!(alert.contains("cloud.lan"), "{alert}");
    let full = not_made("Box job", NotMade::CloudFull);
    assert!(full.contains("Box job"), "{full}");
    assert_ne!(full, not_made("Box job", NotMade::StorageFull));
}

/// Criterion 60: "Save to cloud" is the choice's word; the disk-file entry is not the Open
/// button's.
#[test]
fn c1_60_save_to_cloud_word_and_its_own_name() {
    assert!(
        SAVE_TO_CLOUD.starts_with("Save to cloud"),
        "{SAVE_TO_CLOUD}"
    );
    assert_ne!(SAVE_TO_CLOUD, "Open from my computer");
}

/// Criterion 66: each cloud's section has its own name; two clouds never get the same one.
#[test]
fn c1_66_each_cloud_section_has_its_own_name() {
    let a = section_name("a.lan");
    let b = section_name("b.lan");
    assert!(a.contains("a.lan"), "{a}");
    assert_ne!(a, b);
}
