//! The fixed texts of a page on a cloud's origin for the page (`specs/yccg-cloud/ux-notes.md` 5.1
//! to 5.3). The words are `curvyo_ui_core::cloud_text`'s; this file only hands them over.

use curvyo_ui_core::cloud_find_text as find;
use curvyo_ui_core::cloud_text as texts;
use wasm_bindgen::prelude::*;

/// `{"needsHttps", "howToSetUpHttps", "proxyGuideUrl", "openItThere", "copyAddress", "copied", "showQr"}`.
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
        "showQr": texts::SHOW_QR,
    })
    .to_string()
}

/// "This cloud's address is cloud.example.org."; `shown` is the address in its shown form.
#[wasm_bindgen]
#[must_use]
pub fn cloud_elsewhere(shown: &str) -> String {
    texts::elsewhere_text(shown)
}

/// `{"button", "list", "searching", "noneFound", "unavailable", "cancel", "connect", "connecting", "plainRow", "plainRowShort"}`:
/// the fixed words of "Connect to a Curvyo cloud" (UX notes 6.1).
#[wasm_bindgen]
#[must_use]
pub fn cloud_find_texts_json() -> String {
    serde_json::json!({
        "button": find::BUTTON,
        "list": find::LIST,
        "searching": find::SEARCHING,
        "noneFound": find::NONE_FOUND,
        "unavailable": find::UNAVAILABLE,
        "cancel": find::CANCEL,
        "connect": find::CONNECT,
        "connecting": find::CONNECTING,
        "plainRow": find::PLAIN_ROW,
        "plainRowShort": find::PLAIN_ROW_SHORT,
    })
    .to_string()
}

/// "Connect to Workshop", the name of the confirm.
#[wasm_bindgen]
#[must_use]
pub fn cloud_find_confirm_name(name: &str) -> String {
    find::confirm_name(name)
}

/// "Cannot reach cloud.lan. Nothing was changed."; `shown` is the address in its shown form.
#[wasm_bindgen]
#[must_use]
pub fn cloud_find_cannot_reach(shown: &str) -> String {
    find::cannot_reach_text(shown)
}

/// "cloud.lan is not a Curvyo cloud. Nothing was changed."
#[wasm_bindgen]
#[must_use]
pub fn cloud_find_not_a_cloud(shown: &str) -> String {
    find::not_a_cloud_text(shown)
}

/// The QR code of the cloud at relay address `address` for its own page: `{"url", "size", "path",
/// "label"}` (the path in module units, the quiet zone included), or `""` for an address that has
/// no public `https` URL.
#[wasm_bindgen]
#[must_use]
pub fn cloud_qr_json(address: &str) -> String {
    curvyo_ui_core::cloud_qr::address_qr(address).map_or_else(String::new, |qr| {
        serde_json::json!({
            "label": curvyo_ui_core::cloud_qr::qr_label(&qr.url),
            "url": qr.url,
            "size": qr.size,
            "path": qr.path,
        })
        .to_string()
    })
}
