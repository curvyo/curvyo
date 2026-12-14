//! Thin host bridge for the words of a cloud that refuses a device (`specs/yccg-cloud/ux-notes.md`
//! 15.3, 15.4, 15.12). The words are `curvyo_ui_core::cloud_access_text`'s; the lines of a
//! refused link come in the share and devices views.

use curvyo_ui_core::cloud_access_text as texts;
use wasm_bindgen::prelude::*;

/// `{"loginRequired", "accountDisabled", "signInAgain", "needsNewer", "requiresLoginReason"}`:
/// the fixed words of a refused device.
#[wasm_bindgen]
#[must_use]
pub fn cloud_access_texts_json() -> String {
    serde_json::json!({
        "loginRequired": texts::LOGIN_REQUIRED_WORD,
        "accountDisabled": texts::ACCOUNT_DISABLED_WORD,
        "signInAgain": texts::SIGN_IN_AGAIN_WORD,
        "needsNewer": texts::NEEDS_NEWER_WORD,
        "requiresLoginReason": texts::REQUIRES_LOGIN_REASON,
    })
    .to_string()
}

/// The alert under a control that makes a new room after the cloud refused one; `cloud` is the
/// cloud's address as shown.
#[wasm_bindgen]
#[must_use]
pub fn cloud_requires_login_to_add(cloud: &str) -> String {
    texts::requires_login_to_add(cloud)
}
