//! Thin host bridge for the words of the cloud admin page (`specs/yccg-cloud/ux-notes.md` 15.7 to
//! 15.10, 15.12). The words are `curvyo_ui_core::cloud_admin_text`'s.

use crate::wasm_account::count;
use curvyo_ui_core::cloud_admin_text as texts;
use wasm_bindgen::prelude::*;

/// The fixed words of the page: headings, column names, state words, buttons, hidden statuses
/// and refusals, by the names the frontend reads.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_texts_json() -> String {
    let words: &[(&str, &str)] = &[
        ("title", texts::ADMIN_TITLE),
        ("back", texts::BACK_TO_CURVYO),
        ("accounts", texts::ACCOUNTS),
        ("findAccount", texts::FIND_ACCOUNT),
        ("requests", texts::SIGN_IN_REQUESTS),
        ("loginAndQuotas", texts::LOGIN_AND_QUOTAS),
        ("providersAndAdmins", texts::PROVIDERS_AND_ADMINS),
        ("providersTooltip", texts::PROVIDERS_TOOLTIP),
        ("providers", texts::PROVIDERS),
        ("admins", texts::ADMINS),
        ("name", texts::NAME),
        ("provider", texts::PROVIDER),
        ("created", texts::CREATED),
        ("lastSignIn", texts::LAST_SIGN_IN),
        ("rooms", texts::ROOMS),
        ("stored", texts::STORED),
        ("quota", texts::QUOTA),
        ("state", texts::STATE),
        ("room", texts::ROOM),
        ("size", texts::SIZE),
        ("lastWrite", texts::LAST_WRITE),
        ("members", texts::MEMBERS),
        ("online", texts::ONLINE),
        ("alsoUsedBy", texts::ALSO_USED_BY),
        ("connector", texts::CONNECTOR),
        ("time", texts::TIME),
        ("reference", texts::REFERENCE),
        ("reason", texts::NAME_REASON),
        ("id", texts::ID),
        ("issuer", texts::ISSUER),
        ("filters", texts::FILTERS),
        ("named", texts::ADMIN_NAMED),
        ("disabled", texts::DISABLED),
        ("admin", texts::ADMIN),
        ("ready", texts::READY),
        ("cannotBeReached", texts::CANNOT_BE_REACHED),
        ("dash", texts::DASH),
        ("disable", texts::DISABLE),
        ("enable", texts::ENABLE),
        ("delete", texts::DELETE),
        ("allow", texts::ALLOW),
        ("allowed", texts::ALLOWED),
        ("cancel", texts::CANCEL),
        ("disabling", texts::DISABLING),
        ("deleting", texts::DELETING),
        ("deletingWord", texts::DELETING_WORD),
        ("countingRooms", texts::COUNTING_ROOMS),
        ("loginRequired", texts::LOGIN_REQUIRED),
        ("requireLogin", texts::REQUIRE_LOGIN),
        ("gracePeriod", texts::GRACE_PERIOD),
        ("days", texts::DAYS),
        ("graceEnds", texts::GRACE_ENDS),
        ("graceEnded", texts::GRACE_ENDED),
        ("createOnFirstLogin", texts::CREATE_ON_FIRST_LOGIN),
        ("createTooltip", texts::CREATE_TOOLTIP),
        ("roomQuota", texts::ROOM_QUOTA),
        ("totalQuota", texts::TOTAL_QUOTA),
        ("gb", texts::GB),
        ("freshSignIn", texts::ADMIN_FRESH_SIGN_IN),
        ("rightsEnded", texts::ADMIN_RIGHTS_ENDED),
        ("noRefused", texts::NO_REFUSED_SIGN_INS),
        ("accountLimit", texts::ACCOUNT_LIMIT_REASON),
        ("filterReason", texts::FILTER_REASON),
        ("ownReason", texts::OWN_ACCOUNT_REASON),
        ("enterSize", texts::ENTER_A_SIZE),
        ("sizeTooSmall", texts::SIZE_TOO_SMALL),
        ("enterDate", texts::ENTER_A_DATE),
        ("datePast", texts::DATE_IN_THE_PAST),
        ("enterDays", texts::ENTER_DAYS),
        ("noProvider", texts::NO_PROVIDER),
        ("noHttps", texts::NO_HTTPS),
        ("storeFailed", texts::STORE_FAILED),
        ("failed", texts::FAILED),
        ("unknownAccount", texts::UNKNOWN_ACCOUNT),
    ];
    serde_json::Value::Object(
        words
            .iter()
            .map(|(key, word)| ((*key).to_owned(), serde_json::Value::from(*word)))
            .collect(),
    )
    .to_string()
}

/// The line under a Delete the cloud could not finish.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_delete_failed(name: &str) -> String {
    texts::delete_failed(name)
}

/// "12 accounts".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_accounts_tooltip(n: f64) -> String {
    texts::accounts_tooltip(count(n))
}

/// "13 Dec 2026" for the `YYYY-MM-DD` day the cloud names.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_iso_day(day: &str) -> String {
    texts::iso_day_text(day)
}

/// A connector room's Connector cell: `online_since` Unix seconds, or a negative number for
/// "offline".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_connector_seen(online_since: f64) -> String {
    texts::connector_seen_text((online_since >= 0.0).then(|| count(online_since)))
}

/// "13 Dec 14:32" for a refused sign-in's Unix seconds.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_request_time(unix_seconds: f64) -> String {
    texts::request_time_text(count(unix_seconds))
}

/// "5 GB", or "None" for a negative quota (the host's stand-in for none).
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_quota_text(bytes: f64) -> String {
    texts::quota_text((bytes >= 0.0).then(|| count(bytes)))
}

/// "1.2 GB".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_bytes_text(bytes: f64) -> String {
    texts::bytes_text(count(bytes))
}

/// The first 8 hex digits of a room id.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_room_short(id: &str) -> String {
    texts::room_short(id)
}

/// The name of an account row's disclosure button.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_details_name(name: &str) -> String {
    texts::details_name(name)
}

/// The caption of a room table.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_rooms_caption(name: &str) -> String {
    texts::rooms_caption(name)
}

/// The name of an Allow button.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_allow_name(name: &str, reference: &str) -> String {
    texts::allow_name(name, reference)
}

/// "Type marc to delete".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_type_to_delete(name: &str) -> String {
    texts::type_to_delete(name)
}

/// "Type marc to delete.".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_type_to_delete_reason(name: &str) -> String {
    texts::type_to_delete_reason(name)
}

/// The sentence of Disable.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_disable_confirm(name: &str, rooms: f64) -> String {
    texts::disable_confirm(name, count(rooms))
}

/// The sentence of the admin's Delete.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_delete_confirm(name: &str, rooms: f64, bytes: f64) -> String {
    texts::delete_confirm(name, count(rooms), count(bytes))
}

/// The "Also used by" cell; `names` is a JSON array of display names.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_also_used_by(names: &str, without_account: f64) -> String {
    let names: Vec<String> = serde_json::from_str(names).unwrap_or_default();
    texts::also_used_by(&names, count(without_account))
}

/// "and 14 more rooms, 3.1 GB".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_more_rooms(n: f64, bytes: f64) -> String {
    texts::more_rooms(count(n), count(bytes))
}

/// The sentence of the Require login confirm.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_require_confirm(unlinked: f64, total: f64, grace_days: f64) -> String {
    let days = u16::try_from(count(grace_days).min(365)).unwrap_or(365);
    texts::require_login_confirm(count(unlinked), count(total), days)
}

/// "12 rooms without an account".
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_grace_tooltip(unlinked: f64) -> String {
    texts::grace_tooltip(count(unlinked))
}

/// The tooltip of the Login required switch; `end` is the grace end in Unix seconds, negative
/// for none.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_login_tooltip(required: bool, end: f64, ended: bool) -> String {
    texts::login_tooltip(required, (end >= 0.0).then(|| count(end)), ended)
}

/// The filters cell of a provider; an empty string is no filter.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_filters_text(email_domain: &str, group: &str) -> String {
    let some = |s: &str| (!s.is_empty()).then_some(s.to_owned());
    texts::filters_text(some(email_domain).as_deref(), some(group).as_deref())
}

/// The cell of an admin named by a subject.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_subject(subject: &str) -> String {
    texts::admin_subject(subject)
}

/// The cell of an admin named by a group.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_group(group: &str) -> String {
    texts::admin_group(group)
}

/// A refused sign-in's reason as a word.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_reason(word: &str) -> String {
    texts::reason_text(word).to_owned()
}

/// "Could not disable marc: the server did not answer in time."
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_disable_failed(name: &str) -> String {
    texts::disable_failed(name)
}

/// `text` cut in the middle with an ellipsis when it is longer than `max` characters.
#[wasm_bindgen]
#[must_use]
pub fn cloud_admin_middle_cut(text: &str, max: u32) -> String {
    texts::middle_cut(text, max as usize)
}
