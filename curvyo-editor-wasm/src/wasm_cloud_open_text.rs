//! The words of getting a cloud document onto this device for the page (`specs/yccg-cloud`
//! ux-notes 20.12), pass-throughs to `curvyo-ui-core::cloud_open_text`.

use curvyo_ui_core::cloud_open_text as texts;
use wasm_bindgen::prelude::*;

/// A fixed word by key (`cancel`, `not-available-offline`, `on-device-name`,
/// `on-device-tooltip`, `keep-on-device`, `kept-name`, `kept-tooltip`, `not-in-sync`,
/// `not-in-sync-reason`); empty for an unknown key.
#[wasm_bindgen]
#[must_use]
pub fn cloud_open_word(key: &str) -> String {
    match key {
        "cancel" => texts::CANCEL,
        "not-available-offline" => texts::NOT_AVAILABLE_OFFLINE,
        "on-device-name" => texts::ON_DEVICE_NAME,
        "on-device-tooltip" => texts::ON_DEVICE_TOOLTIP,
        "keep-on-device" => texts::KEEP_ON_DEVICE,
        "kept-name" => texts::KEPT_NAME,
        "kept-tooltip" => texts::KEPT_TOOLTIP,
        "not-in-sync" => texts::NOT_IN_SYNC,
        "not-in-sync-reason" => texts::NOT_IN_SYNC_REASON,
        _ => "",
    }
    .to_owned()
}

/// "Receiving 1.2 of 3.4 MB" (bytes as JSON numbers).
#[wasm_bindgen]
#[must_use]
pub fn cloud_receiving_part(done: f64, total: f64) -> String {
    texts::receiving_part(bytes(done), bytes(total))
}

/// "Receiving Lid..." (the hidden status).
#[wasm_bindgen]
#[must_use]
pub fn cloud_receiving_status(name: &str) -> String {
    texts::receiving_status(name)
}

/// "Cancel opening Lid".
#[wasm_bindgen]
#[must_use]
pub fn cloud_cancel_opening(name: &str) -> String {
    texts::cancel_opening(name)
}

/// "Lid was not opened: ..." for `why` (`connection-lost`, `no-answer`, `storage-full`,
/// `refused`; anything else reads as `refused`).
#[wasm_bindgen]
#[must_use]
pub fn cloud_not_opened(name: &str, why: &str) -> String {
    let why = match why {
        "connection-lost" => texts::NotOpened::ConnectionLost,
        "no-answer" => texts::NotOpened::NoAnswer,
        "storage-full" => texts::NotOpened::StorageFull,
        _ => texts::NotOpened::Refused,
    };
    texts::not_opened(name, why)
}

/// "Lid is not on this device. Connect to open it."
#[wasm_bindgen]
#[must_use]
pub fn cloud_not_here_reason(name: &str) -> String {
    texts::not_here_reason(name)
}

/// A byte count the page passes as a JSON number (whole, at least 0).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn bytes(n: f64) -> u64 {
    n.max(0.0) as u64
}
