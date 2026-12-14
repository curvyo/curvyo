//! Thin host bridge for the Account block's words (`specs/yccg-cloud/ux-notes.md` 14.8). The
//! words are `curvyo_ui_core::account_text`'s; this file only hands them over.

use curvyo_ui_core::account_text as texts;
use wasm_bindgen::prelude::*;

/// `{"account", "signOut", "signOutEverywhere", "signOutEverywhereArmed", "signingOut",
/// "sessionEnded", "signInIncomplete", "signOutFailed"}`: the fixed words of the Account block.
#[wasm_bindgen]
#[must_use]
pub fn account_texts_json() -> String {
    serde_json::json!({
        "account": texts::ACCOUNT,
        "signOut": texts::SIGN_OUT,
        "signOutEverywhere": texts::SIGN_OUT_EVERYWHERE,
        "signOutEverywhereArmed": texts::SIGN_OUT_EVERYWHERE_ARMED,
        "signingOut": texts::SIGNING_OUT,
        "sessionEnded": texts::SESSION_ENDED,
        "signInIncomplete": texts::SIGN_IN_INCOMPLETE,
        "signOutFailed": texts::SIGN_OUT_FAILED,
        "linkToMyAccount": texts::LINK_TO_MY_ACCOUNT,
        "link": texts::LINK,
        "cancel": texts::CANCEL,
        "linking": texts::LINKING,
        "linkOnlyAdmin": texts::LINK_ONLY_ADMIN,
        "linkedWord": texts::LINKED_WORD,
        "linkedTooltip": texts::LINKED_TOOLTIP,
        "linkRefusedOtherAccount": texts::LINK_REFUSED_OTHER_ACCOUNT,
        "linkRefusedOtherGroup": texts::LINK_REFUSED_OTHER_GROUP,
        "linkStoreFailed": texts::LINK_STORE_FAILED,
        "linkTimeout": texts::LINK_TIMEOUT,
        "sessionEndedSync": texts::SESSION_ENDED_SYNC,
        "signInAgain": texts::SIGN_IN_AGAIN,
    })
    .to_string()
}

/// "Sign in with Keycloak".
#[wasm_bindgen]
#[must_use]
pub fn account_sign_in_with(provider: &str) -> String {
    texts::sign_in_with(provider)
}

/// "Opens Keycloak's sign-in in this tab."
#[wasm_bindgen]
#[must_use]
pub fn account_sign_in_tooltip(provider: &str) -> String {
    texts::sign_in_tooltip(provider)
}

/// "Opening Keycloak..."
#[wasm_bindgen]
#[must_use]
pub fn account_opening_text(provider: &str) -> String {
    texts::opening_text(provider)
}

/// "Keycloak" or "Keycloak · Admin".
#[wasm_bindgen]
#[must_use]
pub fn account_provider_line(provider: &str, admin: bool) -> String {
    texts::provider_line(provider, admin)
}

/// "Signed in as Marc with Keycloak", ", admin" appended for an admin and ", devices linked"
/// once the device group is the account's.
#[wasm_bindgen]
#[must_use]
pub fn account_signed_in_group(name: &str, provider: &str, admin: bool, linked: bool) -> String {
    texts::signed_in_group(name, provider, admin, linked)
}

/// The sentence of the Link to my account confirm (criterion 30).
#[wasm_bindgen]
#[must_use]
pub fn account_link_confirm(account: &str) -> String {
    texts::link_confirm(account)
}

/// "Your devices need an account on this cloud from 13 Jan 2027." for the end the cloud named
/// (Unix seconds).
#[wasm_bindgen]
#[must_use]
pub fn account_grace_line(end: f64) -> String {
    // The cloud's end is a whole number of seconds well inside u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    texts::grace_account_line(end.max(0.0) as u64)
}

/// "Signed in as Marc."
#[wasm_bindgen]
#[must_use]
pub fn account_signed_in_status(name: &str) -> String {
    texts::signed_in_status(name)
}

/// "You are still signed in at Keycloak."
#[wasm_bindgen]
#[must_use]
pub fn account_still_signed_in(provider: &str) -> String {
    texts::still_signed_in_text(provider)
}

/// "Cannot reach Keycloak. Try again later."
#[wasm_bindgen]
#[must_use]
pub fn account_cannot_reach_provider(provider: &str) -> String {
    texts::cannot_reach_provider_text(provider)
}

/// The refusal with its reference.
#[wasm_bindgen]
#[must_use]
pub fn account_refused_text(reference: &str) -> String {
    texts::refused_text(reference)
}

/// The throttle text for the wait in seconds that the cloud names.
#[wasm_bindgen]
#[must_use]
pub fn account_throttled_text(seconds: u32) -> String {
    texts::throttled_text_for_wait(u64::from(seconds))
}

/// The display name without control and bidirectional formatting characters.
#[wasm_bindgen]
#[must_use]
pub fn account_shown_name(raw: &str) -> String {
    texts::shown_name(raw)
}
