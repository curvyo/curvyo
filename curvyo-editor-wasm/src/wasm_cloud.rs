//! The fixed texts of a page on a cloud's origin for the page (`specs/yccg-cloud/ux-notes.md` 5.1
//! to 5.3). The words are `curvyo_ui_core::cloud_text`'s; this file only hands them over.

use curvyo_ui_core::cloud_text as texts;
use wasm_bindgen::prelude::*;

/// `{"needsHttps", "howToSetUpHttps", "proxyGuideUrl", "openItThere", "copyAddress", "copied"}`.
#[wasm_bindgen]
#[must_use]
pub fn cloud_texts_json() -> String {
    serde_json::json!({
        "needsHttps": texts::NEEDS_HTTPS,
        "howToSetUpHttps": texts::HOW_TO_SET_UP_HTTPS,
        "proxyGuideUrl": texts::PROXY_GUIDE_URL,
        "openItThere": texts::OPEN_IT_THERE,
        "copyAddress": texts::COPY_ADDRESS,
        "copied": texts::COPIED,
    })
    .to_string()
}

/// "This cloud's address is cloud.example.org."; `shown` is the address in its shown form.
#[wasm_bindgen]
#[must_use]
pub fn cloud_elsewhere(shown: &str) -> String {
    texts::elsewhere_text(shown)
}
