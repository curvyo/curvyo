//! The words of the Account block in the Share tab (`specs/yccg-cloud/ux-notes.md` 14.1 to 14.9):
//! the sign-in buttons, the signed-in lines, sign out and every outcome of a sign-in. The
//! frontend only wires them.

/// The block's heading.
pub const ACCOUNT: &str = "Account";
/// The outline button that ends this browser's session.
pub const SIGN_OUT: &str = "Sign out";
/// The Armed action that ends every session of the account.
pub const SIGN_OUT_EVERYWHERE: &str = "Sign out everywhere";
/// The name and tooltip of Sign out everywhere while it is armed.
pub const SIGN_OUT_EVERYWHERE_ARMED: &str = "Press again to sign out everywhere";
/// The hidden status while a sign-out runs.
pub const SIGNING_OUT: &str = "Signing out...";
/// The line of a person whose session ended on its own.
pub const SESSION_ENDED: &str = "Your sign-in has ended.";
/// The outcome that never says which check failed.
pub const SIGN_IN_INCOMPLETE: &str = "Sign-in did not complete. Try again.";
/// A sign-out the cloud answered with a failure.
pub const SIGN_OUT_FAILED: &str = "Could not sign out. Try again.";

/// The longest wait the throttle text names, in minutes.
const THROTTLE_MINUTES_MAX: u64 = 15;

/// "Sign in with Keycloak": the label of a provider's button.
#[must_use]
pub fn sign_in_with(provider: &str) -> String {
    format!("Sign in with {provider}")
}

/// The tooltip's second line of a provider's button.
#[must_use]
pub fn sign_in_tooltip(provider: &str) -> String {
    format!("Opens {provider}'s sign-in in this tab.")
}

/// "Opening Keycloak...": the hidden status while the cloud is asked to start.
#[must_use]
pub fn opening_text(provider: &str) -> String {
    format!("Opening {provider}...")
}

/// The muted line under the display name: "Keycloak", or "Keycloak · Admin" when this sign-in
/// made the account an admin.
#[must_use]
pub fn provider_line(provider: &str, admin: bool) -> String {
    if admin {
        format!("{provider} \u{b7} Admin")
    } else {
        provider.to_owned()
    }
}

/// The name of the signed-in group: "Signed in as Marc with Keycloak", ", admin" appended for an
/// admin.
#[must_use]
pub fn signed_in_group(name: &str, provider: &str, admin: bool) -> String {
    let suffix = if admin { ", admin" } else { "" };
    format!("Signed in as {name} with {provider}{suffix}")
}

/// "Signed in as Marc.": the hidden status after a return.
#[must_use]
pub fn signed_in_status(name: &str) -> String {
    format!("Signed in as {name}.")
}

/// The line after a sign-out: the provider's own session stays (ADR k68q decision 6).
#[must_use]
pub fn still_signed_in_text(provider: &str) -> String {
    format!("You are still signed in at {provider}.")
}

/// The provider does not answer (criterion 25).
#[must_use]
pub fn cannot_reach_provider_text(provider: &str) -> String {
    format!("Cannot reach {provider}. Try again later.")
}

/// The one text of every refusal (criteria 21, 24): the reference is the admin's way to the line.
#[must_use]
pub fn refused_text(reference: &str) -> String {
    format!(
        "This cloud refused the sign-in. Ask your cloud admin and give the reference {reference}."
    )
}

/// The throttle's text for a wait in whole minutes (1: "in a minute").
#[must_use]
pub fn throttled_text(minutes: u64) -> String {
    let when = match minutes {
        0 | 1 => "in a minute".to_owned(),
        n => format!("in {n} minutes"),
    };
    format!("Too many sign-in attempts from this network. Try again {when}.")
}

/// The wait of a throttled answer in minutes: up to 60 s one minute, else rounded up, at most 15.
#[must_use]
pub fn throttled_minutes(seconds: u64) -> u64 {
    seconds.div_ceil(60).clamp(1, THROTTLE_MINUTES_MAX)
}

/// The throttle's text for a wait in seconds, as the cloud names it.
#[must_use]
pub fn throttled_text_for_wait(seconds: u64) -> String {
    throttled_text(throttled_minutes(seconds))
}

/// The display name as the app shows it: control and bidirectional formatting characters are
/// dropped (the rule of the found clouds' names, criterion 5), the ends trimmed.
#[must_use]
pub fn shown_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() && !is_bidi_format(*c))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The Unicode bidirectional formatting characters: the marks and the embedding, override and
/// isolate controls.
fn is_bidi_format(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixed_texts_are_the_ux_notes_words() {
        assert_eq!(ACCOUNT, "Account");
        assert_eq!(SIGN_OUT, "Sign out");
        assert_eq!(SIGN_OUT_EVERYWHERE, "Sign out everywhere");
        assert_eq!(
            SIGN_OUT_EVERYWHERE_ARMED,
            "Press again to sign out everywhere"
        );
        assert_eq!(SIGNING_OUT, "Signing out...");
        assert_eq!(SESSION_ENDED, "Your sign-in has ended.");
        assert_eq!(SIGN_IN_INCOMPLETE, "Sign-in did not complete. Try again.");
        assert_eq!(SIGN_OUT_FAILED, "Could not sign out. Try again.");
    }

    #[test]
    fn the_provider_texts_name_the_provider() {
        assert_eq!(sign_in_with("Keycloak"), "Sign in with Keycloak");
        assert_eq!(
            sign_in_tooltip("Keycloak"),
            "Opens Keycloak's sign-in in this tab."
        );
        assert_eq!(opening_text("Keycloak"), "Opening Keycloak...");
        assert_eq!(
            still_signed_in_text("Keycloak"),
            "You are still signed in at Keycloak."
        );
        assert_eq!(
            cannot_reach_provider_text("Keycloak"),
            "Cannot reach Keycloak. Try again later."
        );
    }

    #[test]
    fn the_provider_line_adds_admin() {
        assert_eq!(provider_line("Keycloak", false), "Keycloak");
        assert_eq!(provider_line("Keycloak", true), "Keycloak \u{b7} Admin");
    }

    #[test]
    fn the_signed_in_group_and_status_name_the_person() {
        assert_eq!(
            signed_in_group("Marc", "Keycloak", false),
            "Signed in as Marc with Keycloak"
        );
        assert_eq!(
            signed_in_group("Marc", "Keycloak", true),
            "Signed in as Marc with Keycloak, admin"
        );
        assert_eq!(signed_in_status("Marc"), "Signed in as Marc.");
    }

    #[test]
    fn a_refusal_says_the_reference_and_nothing_of_the_reason() {
        assert_eq!(
            refused_text("K7QD"),
            "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD."
        );
    }

    #[test]
    fn the_throttle_text_names_minutes() {
        assert_eq!(
            throttled_text(1),
            "Too many sign-in attempts from this network. Try again in a minute."
        );
        assert_eq!(
            throttled_text(4),
            "Too many sign-in attempts from this network. Try again in 4 minutes."
        );
    }

    #[test]
    fn the_wait_rounds_up_to_whole_minutes_and_stops_at_fifteen() {
        assert_eq!(throttled_minutes(0), 1);
        assert_eq!(throttled_minutes(2), 1);
        assert_eq!(throttled_minutes(60), 1);
        assert_eq!(throttled_minutes(61), 2);
        assert_eq!(throttled_minutes(181), 4);
        assert_eq!(throttled_minutes(900), 15);
        assert_eq!(throttled_minutes(901), 15);
        assert_eq!(throttled_minutes(u64::MAX), 15);
        assert_eq!(
            throttled_text_for_wait(240),
            "Too many sign-in attempts from this network. Try again in 4 minutes."
        );
        assert_eq!(
            throttled_text_for_wait(30),
            "Too many sign-in attempts from this network. Try again in a minute."
        );
    }

    #[test]
    fn the_shown_name_drops_control_and_bidirectional_characters() {
        assert_eq!(shown_name("Marc"), "Marc");
        assert_eq!(shown_name("Ma\u{202e}rc\u{0}\n"), "Marc");
        assert_eq!(shown_name("\u{2066}Ben\u{2069}"), "Ben");
        assert_eq!(shown_name("\u{200f}\u{61c}Ana\u{200e}"), "Ana");
        assert_eq!(shown_name("  Eva  "), "Eva");
        assert_eq!(shown_name("\u{9f}\u{7f}"), "");
    }

    #[test]
    fn a_subject_shaped_name_is_shown_as_it_is() {
        let subject = "3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11";
        assert_eq!(shown_name(subject), subject);
        assert_eq!(shown_name("Zoë \u{4e2d}\u{6587}"), "Zoë \u{4e2d}\u{6587}");
    }
}
