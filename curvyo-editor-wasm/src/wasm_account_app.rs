//! Thin host bridge for the desktop sign-in and the sessions list
//! (`specs/yccg-cloud/ux-notes.md` 16.8). The words are `curvyo_ui_core::account_app_text`'s.

use curvyo_ui_core::account_app_text as texts;
use wasm_bindgen::prelude::*;

use crate::wasm_account::count;

/// A signed offset in seconds the host read from JSON.
#[allow(clippy::cast_possible_truncation)]
fn offset(seconds: f64) -> i64 {
    seconds as i64
}

/// `{"browserNotOpened", "signInAddress", "sessions", "sessionBrowser", "sessionApp", "showAll",
/// "revokeTooltip"}`: the fixed words of the desktop sign-in and the sessions list.
#[wasm_bindgen]
#[must_use]
pub fn account_app_texts_json() -> String {
    serde_json::json!({
        "browserNotOpened": texts::BROWSER_NOT_OPENED,
        "signInAddress": texts::SIGN_IN_ADDRESS,
        "sessions": texts::SESSIONS,
        "sessionBrowser": texts::SESSION_BROWSER,
        "sessionApp": texts::SESSION_APP,
        "showAll": texts::SHOW_ALL,
        "revokeTooltip": texts::REVOKE_TOOLTIP,
    })
    .to_string()
}

/// "Opens Keycloak's sign-in in your browser."
#[wasm_bindgen]
#[must_use]
pub fn account_sign_in_app_tooltip(provider: &str) -> String {
    texts::sign_in_app_tooltip(provider)
}

/// "Signing in with Keycloak in your browser..."
#[wasm_bindgen]
#[must_use]
pub fn account_waiting_text(provider: &str) -> String {
    texts::waiting_text(provider)
}

/// The refusal when no key store keeps the sign-in; `cloud` is the address as shown.
#[wasm_bindgen]
#[must_use]
pub fn account_no_key_store_text(cloud: &str) -> String {
    texts::no_key_store_text(cloud)
}

/// A row's second line: "Signed in 13 Dec 2026 · last used today".
#[wasm_bindgen]
#[must_use]
pub fn account_session_line(
    created: f64,
    last_use: f64,
    now: f64,
    offset_seconds: f64,
    own: bool,
) -> String {
    texts::session_line(
        count(created),
        count(last_use),
        count(now),
        offset(offset_seconds),
        own,
    )
}

/// A row's accessible name.
#[wasm_bindgen]
#[must_use]
pub fn account_session_name(
    app: bool,
    created: f64,
    last_use: f64,
    now: f64,
    offset_seconds: f64,
    own: bool,
) -> String {
    texts::session_name(
        app,
        count(created),
        count(last_use),
        count(now),
        offset(offset_seconds),
        own,
    )
}

/// The accessible name of a row's Sign out button.
#[wasm_bindgen]
#[must_use]
pub fn account_revoke_name(app: bool, created: f64, offset_seconds: f64) -> String {
    texts::revoke_name(app, count(created), offset(offset_seconds))
}

/// The disclosure row's accessible name: "Sessions, 3".
#[wasm_bindgen]
#[must_use]
pub fn account_sessions_name(sessions: u32) -> String {
    texts::sessions_name(sessions as usize)
}

/// "Browser" or "Desktop app".
#[wasm_bindgen]
#[must_use]
pub fn account_session_kind(app: bool) -> String {
    texts::kind_name(app).to_owned()
}
