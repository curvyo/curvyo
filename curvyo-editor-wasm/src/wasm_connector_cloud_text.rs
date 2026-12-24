//! The words of a connector through the cloud and of its enrolment for the page (`specs/yccg-cloud`
//! ux-notes 22.14): pass-throughs to `curvyo-ui-core::connector_cloud_text` and
//! `connector_enrol_text`.

use curvyo_ui_core::connector_cloud_text as cloud;
use curvyo_ui_core::connector_enrol_text as enrol;
use wasm_bindgen::prelude::*;

/// A fixed word by key; empty for an unknown key.
#[wasm_bindgen]
#[must_use]
pub fn connector_cloud_word(key: &str) -> String {
    match key {
        "heading" => cloud::CONNECTORS_HEADING,
        "path-cloud" => cloud::PATH_CLOUD,
        "path-lan" => cloud::PATH_LAN,
        "not-verified" => cloud::NOT_VERIFIED,
        "not-verified-word" => cloud::NOT_VERIFIED_WORD,
        "machine-offline" => cloud::MACHINE_OFFLINE,
        "offline-word" => cloud::OFFLINE_WORD,
        "connection-lost" => cloud::CONNECTION_LOST,
        "connecting" => cloud::CONNECTING,
        "connecting-cause" => cloud::CONNECTING_CAUSE,
        "owner-disabled-word" => cloud::OWNER_DISABLED_WORD,
        "deleted-word" => cloud::DELETED_WORD,
        "update-word" => cloud::UPDATE_WORD,
        "removed-word" => cloud::REMOVED_WORD,
        "removed-line" => cloud::REMOVED_LINE,
        "enrolled-elsewhere-word" => cloud::ENROLLED_ELSEWHERE_WORD,
        "cloud-too-old" => cloud::CLOUD_TOO_OLD,
        "exits-after-job" => cloud::EXITS_AFTER_JOB,
        "start-warning" => cloud::START_WARNING,
        "use-the-lan" => cloud::USE_THE_LAN,
        "rotate" => cloud::ROTATE,
        "by-address" => cloud::PICK_BY_ADDRESS,
        "job-running" => cloud::JOB_RUNNING,
        "rotate-armed" => cloud::ROTATE_ARMED,
        "keyring-behind" => cloud::KEYRING_BEHIND,
        "label-connector" => cloud::LABEL_CONNECTOR,
        "label-belongs-to" => cloud::LABEL_BELONGS_TO,
        "label-this-app" => cloud::LABEL_THIS_APP,
        "label-path" => cloud::LABEL_PATH,
        "label-key" => cloud::LABEL_KEY,
        "label-version" => cloud::LABEL_VERSION,
        "role-owner" => cloud::ROLE_OWNER,
        "role-member" => cloud::ROLE_MEMBER,
        "log-ok" => cloud::LOG_OK,
        "enrol-button" => enrol::ENROL_BUTTON,
        "enrol-name" => enrol::ENROL_NAME,
        "enrol-code" => enrol::CODE,
        "enrol-connect" => enrol::CONNECT,
        "enrol-connecting" => enrol::CONNECTING,
        "enrol-words-match" => enrol::WORDS_MATCH_CTL,
        "enrol-check-words" => enrol::CHECK_WORDS,
        "enrol-pair" => enrol::PAIR,
        "enrol-words-differ" => enrol::WORDS_DIFFER,
        "enrol-try-again" => enrol::TRY_AGAIN,
        "enrol-from-pick" => enrol::ENROL_FROM_PICK,
        _ => "",
    }
    .to_owned()
}

/// A formatted text by key with up to three arguments; empty for an unknown key.
#[wasm_bindgen]
#[must_use]
pub fn connector_cloud_text(key: &str, a: &str, b: &str, c: &str) -> String {
    match key {
        "owner-disabled" => cloud::owner_disabled(a),
        "room-deleted" => cloud::room_deleted(a),
        "update-connector" => cloud::update_connector(a, b, c),
        "enrolled-elsewhere" => cloud::enrolled_elsewhere(a),
        "stop-not-sent" => cloud::stop_not_sent(a, b),
        "start-waits" => cloud::start_waits(a),
        "refused-job-running" => cloud::refused_job_running(a),
        "reachable-line" => cloud::reachable_line(a == "cloud", b),
        "row-name" => cloud::connector_row_name(a, b),
        "pick-label" => cloud::connector_pick_label((!a.is_empty()).then_some(a)),
        "pick-name" => cloud::connector_pick_name(a),
        "could-not-rotate" => cloud::could_not_rotate(a),
        "remove-name" => cloud::remove_connector_name(a),
        "sent-by" => cloud::sent_by(a, b),
        "must-pair-again" => cloud::must_pair_again(
            &a.split('\n')
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        ),
        "log-changed" => cloud::log_changed(
            a,
            match b {
                "jobs" => cloud::LogWhich::Jobs,
                "both" => cloud::LogWhich::Both,
                _ => cloud::LogWhich::Admin,
            },
            c,
        ),
        "enrol-heading" => enrol::enrol_heading(a),
        "enrol-sees" => enrol::enrol_sees(a),
        "enrolling" => enrol::enrolling(a),
        "enrol-failure" => enrol::failure_text(a),
        "enrol-group-name" => enrol::compare_group_name(
            a,
            &b.split(' ')
                .filter(|w| !w.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        ),
        _ => String::new(),
    }
}

/// "Wrong code, 4 attempts left".
#[wasm_bindgen]
#[must_use]
pub fn connector_enrol_wrong_code(tries_left: u8) -> String {
    enrol::wrong_code(tries_left)
}

/// The row's machine state word; `percent` below 0 for none.
#[wasm_bindgen]
#[must_use]
pub fn connector_machine_state(state: &str, percent: i32) -> String {
    cloud::machine_state_text(state, u8::try_from(percent).ok())
}

/// "Not received completely (50 %)".
#[wasm_bindgen]
#[must_use]
pub fn connector_not_received(percent: u8) -> String {
    cloud::not_received(percent)
}

/// The end word of a job (criterion 119): `kind` `completed`, `stopped`, `alarm`, `failed`,
/// `lost`, `signal` or `unclean`, `line` its line or line count, `text` the stopper, the alarm's
/// meaning or the cause, `number` the alarm's number.
#[wasm_bindgen]
#[must_use]
pub fn connector_job_end_text(kind: &str, line: f64, text: &str, number: u32) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let line = line.max(0.0) as u64;
    let end = match kind {
        "completed" => cloud::JobEnd::Completed { lines: line },
        "stopped" => cloud::JobEnd::Stopped {
            line,
            by: (!text.is_empty()).then(|| text.to_owned()),
        },
        "alarm" => cloud::JobEnd::Alarm {
            meaning: text.to_owned(),
            number,
        },
        "failed" => cloud::JobEnd::Failed {
            line,
            cause: text.to_owned(),
        },
        "lost" => cloud::JobEnd::LostController { line },
        "signal" => cloud::JobEnd::InterruptedStopped { line },
        "unclean" => cloud::JobEnd::InterruptedUnclean { line },
        _ => return String::new(),
    };
    cloud::job_end_text(&end)
}

/// The oldest connector version that takes jobs through the cloud (criterion 83).
#[wasm_bindgen]
#[must_use]
pub fn connector_min_version() -> String {
    curvyo_connector_core::cloud::CONNECTOR_MIN_VERSION.to_owned()
}

/// Whether the connector's `version` is at least the minimum.
#[wasm_bindgen]
#[must_use]
pub fn connector_version_ok(version: &str) -> bool {
    curvyo_connector_core::cloud::version_at_least(
        version,
        curvyo_connector_core::cloud::CONNECTOR_MIN_VERSION,
    )
}
