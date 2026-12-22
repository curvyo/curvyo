//! The words of Start in this browser (`specs/yccg-cloud/ux-notes.md` 19.7, criterion 133).
//!
//! The provider, the account's name and the reason are passed in. The frontend only wires them.

use crate::start_over_text::NotStarted;

/// "Start in this browser", one spelling for the button, the confirm and the greyed reason.
macro_rules! start_here {
    () => {
        "Start in this browser"
    };
}

/// The button, and the confirm's action.
pub const START_HERE: &str = start_here!();
/// The button's tooltip and accessible description.
pub const START_HERE_TOOLTIP: &str = "Makes this browser the first of your devices.";
/// Outcome `incomplete`, and a finished sign-in the cloud does not confirm.
pub const START_HERE_INCOMPLETE: &str = "Sign-in did not complete. Nothing changed. Try again.";
/// Outcome `failed` (and every answer without its own sentence).
pub const START_HERE_FAILED: &str = "Could not start in this browser. Nothing changed. Try again.";
/// A return `done` in a tab that is not the browser's device: it asks and founds nothing there.
pub const START_HERE_OTHER_TAB: &str =
    "This device is open in another tab. Nothing changed. Close the other tab, then try again.";
/// The account has a device group by now: another browser or a desktop was first.
pub const ALREADY_STARTED: &str = "Your account has devices already, so this browser did not start its own. Nothing changed here. Press Restore my devices to join them.";
/// Why New workspace and Add device are greyed while Start in this browser is offered.
pub const START_HERE_FIRST: &str = concat!("Press ", start_here!(), " in the Share tab first.");

/// Why New workspace and Add device are greyed while the slot shows Restore my devices.
pub const RESTORE_FIRST: &str = "Press Restore my devices in the Share tab first.";

/// The confirm's sentence: what the act makes and who holds the keys afterwards.
#[must_use]
pub fn start_here_confirm(provider: &str) -> String {
    format!(
        "{START_HERE}? {provider} asks you to sign in once more. This browser then becomes the first of your devices, and only it holds the keys to your documents until you make a recovery code, back up with a passkey or add another device."
    )
}

/// Outcome `other-account`, for the display name `name` of the signed-in account.
#[must_use]
pub fn start_here_other_account(name: &str) -> String {
    format!("You signed in as another account. Nothing changed. Try again as {name}.")
}

/// Outcome `not-fresh`.
#[must_use]
pub fn start_here_not_fresh(provider: &str) -> String {
    format!(
        "{provider} did not ask for your sign-in again. Nothing changed. Sign out at {provider}, then try again."
    )
}

/// Outcome `unreachable`.
#[must_use]
pub fn start_here_unreachable(provider: &str) -> String {
    format!("Cannot reach {provider}. Nothing changed. Try again later.")
}

/// The line after a confirmed act whose device group could not be started.
#[must_use]
pub fn start_here_not_started(reason: NotStarted) -> String {
    match reason.cause() {
        Some(cause) => format!(
            "This browser could not start your devices: {cause}. Nothing was linked to your account. Try again."
        ),
        None => "This browser could not store the keys of your devices, so nothing was linked to your account. Allow this site to store data, then try again.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices_text::BROWSER_OTHER_TAB;
    use crate::recovery_code_text::RESTORE_MY_DEVICES;

    #[test]
    fn the_fixed_words_are_the_ux_notes() {
        assert_eq!(START_HERE, "Start in this browser");
        assert_eq!(
            START_HERE_TOOLTIP,
            "Makes this browser the first of your devices."
        );
        assert_eq!(
            START_HERE_INCOMPLETE,
            "Sign-in did not complete. Nothing changed. Try again."
        );
        assert_eq!(
            START_HERE_FAILED,
            "Could not start in this browser. Nothing changed. Try again."
        );
        assert_eq!(
            ALREADY_STARTED,
            "Your account has devices already, so this browser did not start its own. Nothing changed here. Press Restore my devices to join them."
        );
        assert_eq!(
            START_HERE_FIRST,
            "Press Start in this browser in the Share tab first."
        );
        assert_eq!(
            RESTORE_FIRST,
            "Press Restore my devices in the Share tab first."
        );
    }

    #[test]
    fn a_sentence_that_names_a_button_spells_it_as_the_button_does() {
        assert!(START_HERE_FIRST.contains(START_HERE));
        assert!(ALREADY_STARTED.contains(RESTORE_MY_DEVICES));
        assert!(RESTORE_FIRST.contains(RESTORE_MY_DEVICES));
        assert_eq!(
            START_HERE_OTHER_TAB,
            format!("{BROWSER_OTHER_TAB} Nothing changed. Close the other tab, then try again.")
        );
        assert!(start_here_confirm("Keycloak").starts_with(START_HERE));
    }

    #[test]
    fn the_confirm_names_what_it_makes_and_any_other_device() {
        let confirm = start_here_confirm("Keycloak");
        assert_eq!(
            confirm,
            "Start in this browser? Keycloak asks you to sign in once more. This browser then becomes the first of your devices, and only it holds the keys to your documents until you make a recovery code, back up with a passkey or add another device."
        );
        assert!(confirm.contains("add another device"));
        assert!(!confirm.to_lowercase().contains("desktop"));
    }

    #[test]
    fn the_outcomes_say_what_happened_and_what_to_do() {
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
        for (reason, cause) in [
            (NotStarted::NotConnected, "not connected"),
            (NotStarted::Timeout, "the server did not answer in time"),
            (NotStarted::Store, "the cloud could not save it"),
        ] {
            assert_eq!(
                start_here_not_started(reason),
                format!(
                    "This browser could not start your devices: {cause}. Nothing was linked to your account. Try again."
                )
            );
        }
        assert_eq!(
            start_here_not_started(NotStarted::KeysNotStored),
            "This browser could not store the keys of your devices, so nothing was linked to your account. Allow this site to store data, then try again."
        );
    }
}
