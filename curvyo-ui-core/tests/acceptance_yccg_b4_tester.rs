//! Acceptance tests of the yccg epic's sub-slice b4a, the copy of the honest unlock
//! (`specs/yccg-cloud/specification.md` criterion 32 a and the wording of 2026-12-15): the words
//! the app shows a signed-in browser that holds no keys name the three ways and say plainly that
//! the documents are encrypted; the tooltip and the honest text carry no document or workspace
//! name, and no "Start over" is offered in b4a. Written from the specification before the copy
//! was read (`docs/playbooks/tester.md`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_ui_core::recovery_code_text::{
    DEVICE_CODE_TOOLTIP, HONEST_TEXT, NONE_OF_THESE, RESTORE_MY_DEVICES, RESTORE_TOOLTIP,
};

/// 32 a: the honest text says the documents are encrypted and names the three ways (the
/// recovery code, a passkey, and one of the person's devices) in that order, and what follows.
#[test]
fn c32a_the_honest_text_says_encrypted_and_names_the_three_ways() {
    assert!(HONEST_TEXT.starts_with("Your documents are encrypted."));
    let passkey = HONEST_TEXT.find("passkey").expect("the passkey way");
    let code = HONEST_TEXT
        .find("recovery code")
        .expect("the recovery code way");
    let device = HONEST_TEXT
        .find("one of your devices")
        .expect("the device way");
    assert!(
        passkey < code && code < device,
        "the ways are out of order: {HONEST_TEXT}"
    );
    assert!(HONEST_TEXT.contains("cannot be opened"));
    assert!(HONEST_TEXT.contains("not by signing in, not by the cloud admin"));
    assert_eq!(NONE_OF_THESE, "I have none of these");
}

/// 32 a: the tooltip of "Restore my devices" carries the same reason, and the pairing way has its
/// own tooltip that says what the person does on the other device.
#[test]
fn c32a_the_row_tooltip_gives_the_reason_and_the_device_way_says_what_to_do() {
    assert_eq!(RESTORE_MY_DEVICES, "Restore my devices");
    assert!(RESTORE_TOOLTIP.starts_with("Your documents are encrypted."));
    for way in ["passkey", "recovery code", "one of your devices"] {
        assert!(RESTORE_TOOLTIP.contains(way), "the tooltip omits {way}");
    }
    assert!(DEVICE_CODE_TOOLTIP.contains("Add device"));
}

/// 32 a (b4a): the honest copy has no document or workspace name, no placeholder, and no
/// "Start over" (that is b4b, criterion 32 c and d), and no line of it is a hint on the surface.
#[test]
fn c32a_the_unlock_copy_names_no_document_and_offers_no_start_over() {
    for text in [HONEST_TEXT, RESTORE_TOOLTIP, DEVICE_CODE_TOOLTIP] {
        assert!(!text.contains("Start over"), "{text}");
        assert!(
            !text.contains('{') && !text.contains('}'),
            "a placeholder in: {text}"
        );
        assert!(
            !text.to_lowercase().contains("workspace"),
            "a workspace is named: {text}"
        );
    }
}
