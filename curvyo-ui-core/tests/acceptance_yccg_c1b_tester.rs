//! Acceptance tests of the words of PR c1b "Start in this browser" (`specs/yccg-cloud/ux-notes.md`
//! 19.2, 19.5, 19.6, 19.7; criterion 133 c and e, criterion 44a's greyed reason). Written from the
//! UX notes before the module was read; the words are compared exactly.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_ui_core::start_here_text::{
    ALREADY_STARTED, START_HERE, START_HERE_FAILED, START_HERE_FIRST, START_HERE_INCOMPLETE,
    START_HERE_TOOLTIP, start_here_confirm, start_here_not_fresh, start_here_other_account,
    start_here_unreachable,
};

/// 19.7: the button's name and its tooltip.
#[test]
fn c133a_the_button_is_start_in_this_browser_with_its_tooltip() {
    assert_eq!(START_HERE, "Start in this browser");
    assert_eq!(
        START_HERE_TOOLTIP,
        "Makes this browser the first of your devices."
    );
}

/// 19.2: the confirm names what it does, the provider, and the keys' place; no typed name.
#[test]
fn c133c_the_confirm_sentence_is_the_ux_notes_words() {
    assert_eq!(
        start_here_confirm("Keycloak"),
        "Start in this browser? Keycloak asks you to sign in once more. This browser then becomes the first of your devices, and only it holds the keys to your documents until you make a recovery code, back up with a passkey or add another device."
    );
}

/// 19.5 and 19.7: the outcome sentences of the start and the return.
#[test]
fn c133e_the_outcome_sentences_are_the_ux_notes_words() {
    assert_eq!(
        START_HERE_INCOMPLETE,
        "Sign-in did not complete. Nothing changed. Try again."
    );
    assert_eq!(
        START_HERE_FAILED,
        "Could not start in this browser. Nothing changed. Try again."
    );
    assert_eq!(
        start_here_other_account("marc"),
        "You signed in as another account. Nothing changed. Try again as marc."
    );
    assert_eq!(
        start_here_not_fresh("Keycloak"),
        "Keycloak did not ask for your sign-in again. Nothing changed. Sign out at Keycloak, then try again."
    );
    assert_eq!(
        start_here_unreachable("Keycloak"),
        "Cannot reach Keycloak. Nothing changed. Try again later."
    );
}

/// 19.6: the lost race's sentence names Restore my devices, which is the button it points to.
#[test]
fn c133e_the_lost_race_sentence_names_restore_my_devices() {
    assert_eq!(
        ALREADY_STARTED,
        "Your account has devices already, so this browser did not start its own. Nothing changed here. Press Restore my devices to join them."
    );
    assert!(ALREADY_STARTED.contains("Restore my devices"));
}

/// 19.1 and criterion 44a: while the action is offered, New workspace and Add device say this
/// greyed reason, not the pairing words.
#[test]
fn c44a_the_greyed_reason_names_the_action() {
    assert_eq!(
        START_HERE_FIRST,
        "Press Start in this browser in the Share tab first."
    );
    assert!(START_HERE_FIRST.contains(START_HERE));
    assert!(!START_HERE_FIRST.contains("Pair this device"));
}
