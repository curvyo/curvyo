//! Thin host bridge for the words of Start over and of the old cloud space
//! (`specs/yccg-cloud/ux-notes.md` 17.7, 17.8). The words are `curvyo_ui_core::start_over_text`'s;
//! this file only hands them over.

use curvyo_ui_core::cloud_access_text::day_text;
use curvyo_ui_core::start_over_text as texts;
use wasm_bindgen::prelude::*;

use crate::wasm_account::count;

/// `{"startOver", "startOverConfirm", "signInAndStartOver", "otherAccount", "incomplete", "failed",
/// "startEmpty", "startEmptyTooltip", "starting", "otherTab", "oldSpace", "deleteOldSpace",
/// "deleteOldFailed"}`: the fixed words of Start over and of the old cloud space.
#[wasm_bindgen]
#[must_use]
pub fn start_over_texts_json() -> String {
    serde_json::json!({
        "startOver": texts::START_OVER,
        "startOverConfirm": texts::START_OVER_CONFIRM,
        "signInAndStartOver": texts::SIGN_IN_AND_START_OVER,
        "otherAccount": texts::START_OVER_OTHER_ACCOUNT,
        "incomplete": texts::START_OVER_INCOMPLETE,
        "failed": texts::START_OVER_FAILED,
        "startEmpty": texts::START_EMPTY,
        "startEmptyTooltip": texts::START_EMPTY_TOOLTIP,
        "starting": texts::STARTING,
        "otherTab": texts::START_OVER_OTHER_TAB,
        "oldSpace": texts::OLD_SPACE,
        "deleteOldSpace": texts::DELETE_OLD_SPACE,
        "deleteOldFailed": texts::DELETE_OLD_FAILED,
    })
    .to_string()
}

/// "Keycloak did not ask for your sign-in again. Nothing changed."
#[wasm_bindgen]
#[must_use]
pub fn start_over_not_fresh(provider: &str) -> String {
    texts::start_over_not_fresh(provider)
}

/// "Cannot reach Keycloak. Nothing changed."
#[wasm_bindgen]
#[must_use]
pub fn start_over_unreachable(provider: &str) -> String {
    texts::start_over_unreachable(provider)
}

/// The throttle text of Start over's sign-in for the wait in seconds the cloud names.
#[wasm_bindgen]
#[must_use]
pub fn start_over_throttled(seconds: u32) -> String {
    texts::start_over_throttled(u64::from(seconds))
}

/// The `full` outcome, naming Delete old cloud space when the account has an old space.
#[wasm_bindgen]
#[must_use]
pub fn start_over_full(has_old: bool) -> String {
    texts::start_over_full(has_old)
}

/// The continuation's refusal line for `reason` (`not-connected`, `timeout`, `store`, `keys`).
#[wasm_bindgen]
#[must_use]
pub fn start_over_not_started(reason: &str) -> String {
    texts::not_started(not_started_reason(reason))
}

/// The host's word for why a device group could not be founded.
pub(crate) fn not_started_reason(word: &str) -> texts::NotStarted {
    match word {
        "timeout" => texts::NotStarted::Timeout,
        "store" => texts::NotStarted::Store,
        "keys" => texts::NotStarted::KeysNotStored,
        _ => texts::NotStarted::NotConnected,
    }
}

/// The Old cloud space row's tooltip. `last_write` is Unix seconds (0: unknown) and the day is
/// shown in the zone `offset_minutes` east of UTC.
#[wasm_bindgen]
#[must_use]
pub fn start_over_old_space_tooltip(
    rooms: f64,
    lists: f64,
    bytes: f64,
    last_write: f64,
    offset_minutes: i32,
) -> String {
    let seconds = count(last_write);
    let day = (seconds > 0).then(|| {
        let shifted = i64::try_from(seconds).unwrap_or(0) + i64::from(offset_minutes) * 60;
        day_text(u64::try_from(shifted).unwrap_or(0))
    });
    texts::old_space_tooltip_with_lists(count(rooms), count(lists), count(bytes), day.as_deref())
}

/// The sentence of Delete old cloud space for the numbers `GET /api/account` names.
#[wasm_bindgen]
#[must_use]
pub fn start_over_delete_confirm(rooms: f64, lists: f64, bytes: f64, backups: f64) -> String {
    texts::delete_old_space_confirm_with_lists(
        count(rooms),
        count(lists),
        count(bytes),
        count(backups),
    )
}
