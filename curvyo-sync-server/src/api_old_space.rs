//! The start routes of the fresh acts on the old cloud space (criterion 32d, architect b4b pass
//! 3.1).
//!
//! `POST /api/account/start-over` or `POST /api/account/delete-old`: the person types their
//! display name, then signs in at the provider again.
//!
//! These routes only check the browser session, the name and what there is to act on, then start
//! that sign-in; the callback (`api_fresh.rs`) acts, and only when the provider's `auth_time` is
//! within 300 s and the identity is the account's. A request with a bearer token never gets here
//! (`api.rs` answers it with the 404 of an unknown path).

use std::net::IpAddr;

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use curvyo_account_core::audit::FreshAct;
use curvyo_account_core::transaction::Intent;
use serde::Deserialize;
use serde_json::json;

use crate::accounts_old_space::OldSpaceStart;
use crate::accounts_signin::Message;
use crate::api::{BODY_MAX, ask, busy, invalid, json, session_token, signed_out};
use crate::routes::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameBody {
    name: String,
}

/// The request of `act`: exactly `{"name": "<typed display name>"}` and the session's cookie; the
/// answer is the provider's URL as for a sign-in start.
pub(crate) async fn start(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    body: Body,
    act: FreshAct,
) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let Ok(NameBody { name }) = serde_json::from_slice(&bytes) else {
        return invalid();
    };
    let Some(token) = session_token(headers) else {
        return signed_out();
    };
    let answer = ask(state, |reply| Message::OldSpaceStart {
        act,
        token,
        name,
        reply,
    })
    .await;
    match answer {
        Some(OldSpaceStart::Go { account, provider }) => {
            if state.oidc.config(&provider).is_none() {
                return json(
                    StatusCode::SERVICE_UNAVAILABLE,
                    &json!({"outcome": "unreachable"}),
                );
            }
            let intent = match act {
                FreshAct::StartOver => Intent::StartOver(account),
                FreshAct::DeleteOld => Intent::DeleteOld(account),
            };
            crate::api_oidc::begin(state, source, (provider, None), intent).await
        }
        Some(OldSpaceStart::Name) => json(StatusCode::BAD_REQUEST, &json!({"error": "name"})),
        Some(OldSpaceStart::None) => json(StatusCode::CONFLICT, &json!({"error": "none"})),
        Some(OldSpaceStart::Full) => json(StatusCode::CONFLICT, &json!({"error": "full"})),
        Some(OldSpaceStart::SignedOut) => signed_out(),
        Some(OldSpaceStart::Busy) | None => busy(),
    }
}
