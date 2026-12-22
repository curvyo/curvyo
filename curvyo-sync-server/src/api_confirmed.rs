//! `POST /api/account/confirmed`: whether this browser session itself confirmed a fresh act (ADR
//! k68q note 2026-12-22, criterion 133 c).
//!
//! The page founds a device group only on this route's `200`, never on the address it was opened
//! with: an address can be written by anyone. The answer is given once, for the act the session
//! started and whose own fresh sign-in the callback accepted, within `CONFIRMED_LIFETIME`.

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use curvyo_account_core::audit::FreshAct;
use serde::Deserialize;
use serde_json::json;

use crate::accounts_signin::Message;
use crate::api::{BODY_MAX, ask, busy, invalid, json, session_token, signed_out};
use crate::routes::AppState;

/// The acts a page may ask about, by the word of their fragment.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Asked {
    Found,
    StartOver,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActBody {
    act: Asked,
}

/// The request: exactly `{"act": "found"}` or `{"act": "start-over"}` and the session's cookie.
pub(crate) async fn confirmed(state: &AppState, headers: &HeaderMap, body: Body) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let Ok(ActBody { act }) = serde_json::from_slice(&bytes) else {
        return invalid();
    };
    let Some(token) = session_token(headers) else {
        return signed_out();
    };
    let act = match act {
        Asked::Found => FreshAct::Found,
        Asked::StartOver => FreshAct::StartOver,
    };
    match ask(state, |reply| Message::Confirmed { act, token, reply }).await {
        Some(Some(true)) => json(StatusCode::OK, &json!({"ok": true})),
        Some(Some(false)) => json(StatusCode::CONFLICT, &json!({"error": "none"})),
        Some(None) => signed_out(),
        None => busy(),
    }
}
