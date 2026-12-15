//! `POST /api/account/delete` (ADR k68q note 2026-12-14 (b2) decision 8 item 6, criterion 36): a
//! person deleting their own account types their display name and signs in at the provider again.
//!
//! This route only checks the session and the name and starts that sign-in; the callback
//! (`api_oidc.rs`) deletes, and only when the provider's `auth_time` is within 300 s and the
//! identity is the account's.

use std::net::IpAddr;

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use curvyo_account_core::transaction::Intent;
use serde::Deserialize;
use serde_json::json;

use crate::accounts_delete::DeleteStart;
use crate::accounts_signin::Message;
use crate::api::{BODY_MAX, ask, busy, invalid, json, session_token};
use crate::routes::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteBody {
    name: String,
}

/// The request: the typed display name and the session's cookie; the answer is the provider's
/// URL as for a sign-in start.
pub(crate) async fn start(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    body: Body,
) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let Ok(DeleteBody { name }) = serde_json::from_slice(&bytes) else {
        return invalid();
    };
    let Some(token) = session_token(headers) else {
        return signed_out();
    };
    match ask(state, |reply| Message::DeleteStart { token, name, reply }).await {
        Some(DeleteStart::Go { account, provider }) => {
            if state.oidc.config(&provider).is_none() {
                return signed_out_unavailable();
            }
            crate::api_oidc::begin(state, source, (provider, None), Intent::Delete(account)).await
        }
        Some(DeleteStart::Name) => json(StatusCode::BAD_REQUEST, &json!({"error": "name"})),
        Some(DeleteStart::SignedOut) => signed_out(),
        None => busy(),
    }
}

fn signed_out() -> Response {
    json(StatusCode::UNAUTHORIZED, &json!({"error": "signed-out"}))
}

/// The account's provider is no longer configured: it cannot be asked.
fn signed_out_unavailable() -> Response {
    json(
        StatusCode::SERVICE_UNAVAILABLE,
        &json!({"outcome": "unreachable"}),
    )
}
