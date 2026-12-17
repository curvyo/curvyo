//! The recovery code's words for the page (`ux-notes.md` 17): fixed texts by key, the typed
//! field's reading, the spelled groups and the saved file's text.

use curvyo_ui_core::cloud_access_text::day_text;
use curvyo_ui_core::recovery_code_text as texts;
use wasm_bindgen::prelude::*;

use crate::wasm_recovery_code::millis;
use crate::wasm_recovery_restore::restore_text;

/// A fixed word of the recovery code by key (`make`, `new`, `row-label`, `remove`, `copy`,
/// `sign-in`, `frozen`, `save-file`, `holder`, `old-stops`, `next`, `back`, `save`, `saving`,
/// `type-field`, `no-match`, `leave-failed`, `restore-my-devices`, `restore-tooltip`, `code-field`,
/// `restore`, `device-code`, `device-code-tooltip`, `none-of-these`, `honest`, `enter-all`,
/// `reading`, `adding`, `joined`, `partly`, `use-again`, `not-connected`, `use-passkey`,
/// `copied`, `too-long`), or
/// an outcome kind (`no-backup`, `damaged`, ...); empty for another key.
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_text(key: &str) -> String {
    match key {
        "make" => texts::MAKE,
        "new" => texts::NEW,
        "row-label" => texts::ROW_LABEL,
        "remove" => texts::REMOVE_NAME,
        "copy" => texts::COPY_NAME,
        "sign-in" => texts::SIGN_IN_TO_MAKE,
        "frozen" => texts::FROZEN_REASON,
        "save-file" => texts::SAVE_FILE,
        "holder" => texts::HOLDER_SENTENCE,
        "old-stops" => texts::OLD_STOPS,
        "next" => texts::NEXT,
        "back" => texts::BACK,
        "save" => texts::SAVE_CODE,
        "saving" => texts::SAVING,
        "type-field" => texts::TYPE_FIELD,
        "no-match" => texts::NO_MATCH,
        "leave-failed" => texts::REMOVE_BEFORE_LEAVE_FAILED,
        "restore-my-devices" => texts::RESTORE_MY_DEVICES,
        "restore-tooltip" => texts::RESTORE_TOOLTIP,
        "code-field" => texts::CODE_FIELD,
        "restore" => texts::RESTORE,
        "device-code" => texts::USE_DEVICE_CODE,
        "device-code-tooltip" => texts::DEVICE_CODE_TOOLTIP,
        "none-of-these" => texts::NONE_OF_THESE,
        "honest" => texts::HONEST_TEXT,
        "enter-all" => texts::ENTER_ALL,
        "too-long" => texts::TOO_LONG,
        "copied" => curvyo_ui_core::cloud_text::COPIED,
        "reading" => texts::READING,
        "adding" => texts::ADDING,
        "joined" => texts::JOINED_STATUS,
        "join-failed" => texts::JOIN_FAILED,
        "partly" => texts::PARTLY_ARRIVED,
        "use-again" => texts::USE_CODE_AGAIN,
        "not-connected" => texts::NOT_CONNECTED,
        "use-passkey" => curvyo_ui_core::key_backup_text::USE_PASSKEY,
        other => restore_text(other),
    }
    .to_owned()
}

/// What the field shows for `typed`: `{"display","count","foreign","reason"}`, `foreign` the
/// line "Not a recovery code character: U" or empty, `reason` why Restore is greyed or empty.
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_normalise(typed: &str) -> String {
    let normalised = texts::normalise(&texts::paste_text(typed));
    serde_json::json!({
        "display": normalised.display,
        "count": normalised.count,
        "foreign": normalised.foreign.map(texts::not_code_character).unwrap_or_default(),
        "reason": texts::code_reason(&normalised),
    })
    .to_string()
}

/// The field regrouped as typed with its caret (UTF-16 units): `{"text","caret"}`.
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_regroup(typed: &str, caret: u32) -> String {
    let regrouped = texts::regroup(typed, usize::try_from(caret).unwrap_or(usize::MAX));
    serde_json::json!({ "text": regrouped.text, "caret": regrouped.caret }).to_string()
}

/// `group` of the code spelled for a screen reader ("7 K Q D 2").
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_spelled(group: &str) -> String {
    texts::spelled_group(group)
}

/// "Not saved: not connected. ..." (`timeout` false) or "... did not answer in time. ...".
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_not_saved(timeout: bool) -> String {
    texts::not_saved(timeout)
}

/// The text file of the code for the cloud at `server`, made at `now` (ms).
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_file(server: &str, code: &str, now: f64, offset_minutes: i32) -> String {
    let day = day_text(local_seconds(now, offset_minutes));
    texts::recovery_file_text(&shown_host(server), code, &day)
}

/// The text file's name for the cloud at `server`.
#[wasm_bindgen]
#[must_use]
pub fn recovery_code_file_name(server: &str) -> String {
    texts::file_name(&shown_host(server))
}

fn local_seconds(now: f64, offset_minutes: i32) -> u64 {
    let seconds =
        i64::try_from(millis(now).unix_seconds()).unwrap_or(0) + i64::from(offset_minutes) * 60;
    u64::try_from(seconds).unwrap_or(0)
}

/// `cloud.lan` for `wss://cloud.lan`.
fn shown_host(server: &str) -> String {
    curvyo_ui_core::share_text::server_shown(server).to_owned()
}
