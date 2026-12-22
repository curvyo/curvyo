//! Thin host bridge for the words of Start in this browser (`specs/yccg-cloud/ux-notes.md` 19.7).
//! The words are `curvyo_ui_core::start_here_text`'s; this file only hands them over.

use curvyo_ui_core::start_here_text as texts;
use wasm_bindgen::prelude::*;

use crate::wasm_start_over::not_started_reason;

/// `{"startHere", "tooltip", "incomplete", "failed", "otherTab", "alreadyStarted", "first",
/// "restoreFirst"}`: the fixed words of Start in this browser.
#[wasm_bindgen]
#[must_use]
pub fn start_here_texts_json() -> String {
    serde_json::json!({
        "startHere": texts::START_HERE,
        "tooltip": texts::START_HERE_TOOLTIP,
        "incomplete": texts::START_HERE_INCOMPLETE,
        "failed": texts::START_HERE_FAILED,
        "otherTab": texts::START_HERE_OTHER_TAB,
        "alreadyStarted": texts::ALREADY_STARTED,
        "first": texts::START_HERE_FIRST,
        "restoreFirst": texts::RESTORE_FIRST,
    })
    .to_string()
}

/// The confirm's sentence.
#[wasm_bindgen]
#[must_use]
pub fn start_here_confirm(provider: &str) -> String {
    texts::start_here_confirm(provider)
}

/// Outcome `other-account` for the signed-in account's display name.
#[wasm_bindgen]
#[must_use]
pub fn start_here_other_account(name: &str) -> String {
    texts::start_here_other_account(name)
}

/// Outcome `not-fresh`.
#[wasm_bindgen]
#[must_use]
pub fn start_here_not_fresh(provider: &str) -> String {
    texts::start_here_not_fresh(provider)
}

/// Outcome `unreachable`.
#[wasm_bindgen]
#[must_use]
pub fn start_here_unreachable(provider: &str) -> String {
    texts::start_here_unreachable(provider)
}

/// Why the device group could not be started, for `reason` (`not-connected`, `timeout`, `store`,
/// `keys`).
#[wasm_bindgen]
#[must_use]
pub fn start_here_not_started(reason: &str) -> String {
    texts::start_here_not_started(not_started_reason(reason))
}
