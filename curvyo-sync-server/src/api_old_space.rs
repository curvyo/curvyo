//! The start routes of the fresh acts on the account's cloud space (criteria 32d and 133, architect
//! b4b pass 3.1, ADR k68q note 2026-12-22).
//!
//! `POST /api/account/start-over` or `POST /api/account/delete-old`: the person types their
//! display name, then signs in at the provider again. `POST /api/account/found` (Start in this
//! browser) overwrites nothing, so nothing is typed: its body is `{}`.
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
use crate::api::{BODY_MAX, ask, busy, empty_object, invalid, json, session_token, signed_out};
use crate::routes::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameBody {
    name: String,
}

/// The request of `act`: exactly `{"name": "<typed display name>"}` (`{}` for Start in this
/// browser) and the session's cookie; the answer is the provider's URL as for a sign-in start.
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
    let read = match act {
        FreshAct::Found => empty_object(&bytes).then_some(None),
        FreshAct::StartOver | FreshAct::DeleteOld => serde_json::from_slice(&bytes)
            .ok()
            .map(|NameBody { name }| Some(name)),
    };
    let Some(name) = read else {
        return invalid();
    };
    let Some(token) = session_token(headers) else {
        return signed_out();
    };
    let session = token.hash();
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
                FreshAct::Found => Intent::Found(account),
            };
            crate::api_oidc::begin(state, source, (provider, Some(session)), intent).await
        }
        Some(OldSpaceStart::Name) => json(StatusCode::BAD_REQUEST, &json!({"error": "name"})),
        Some(OldSpaceStart::None) => json(StatusCode::CONFLICT, &json!({"error": "none"})),
        Some(OldSpaceStart::Linked) => json(StatusCode::CONFLICT, &json!({"error": "linked"})),
        Some(OldSpaceStart::Full) => json(StatusCode::CONFLICT, &json!({"error": "full"})),
        Some(OldSpaceStart::SignedOut) => signed_out(),
        Some(OldSpaceStart::Busy) | None => busy(),
    }
}
