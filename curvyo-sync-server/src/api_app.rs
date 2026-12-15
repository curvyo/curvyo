//! The two routes of a desktop's sign-in (ADR k68q note 2026-12-15): the start the app opens in
//! the system browser and the redeem of the one-time code for a bearer token.
//!
//! The browser is sent back to `127.0.0.1` in every case; a code, a verifier and a token are
//! never logged and never part of an address except the code in that one redirect.

use std::net::IpAddr;

use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;
use curvyo_account_core::app_signin::{Outcome, StartQuery, loopback_location};
use curvyo_account_core::transaction::Intent;
use serde::Deserialize;
use serde_json::json;

use crate::accounts_app::{Redeem, RedeemAnswer};
use crate::accounts_signin::Message;
use crate::api::{BODY_MAX, ask, busy, invalid, json, not_found};
use crate::api_oidc::{Stop, prepare, see_other, throttled};
use crate::cookies;
use crate::routes::AppState;

/// `GET /api/oidc/start?provider=&app=&state=&challenge=`: a `303` to the provider's URL, or to
/// the app's loopback address with the reason it did not start. A query without `app` is a wrong
/// method (the 404); one that is not exactly the four keys is the app's bug (400 `invalid`).
pub(crate) async fn start(state: &AppState, source: IpAddr, query: &str) -> Response {
    if !query
        .split('&')
        .any(|pair| pair.split('=').next() == Some("app"))
    {
        return not_found();
    }
    let Some(StartQuery {
        provider,
        port,
        state: app_state,
        challenge,
    }) = StartQuery::parse(query).filter(|q| state.oidc.config(&q.provider).is_some())
    else {
        return invalid();
    };
    let back = |outcome: Outcome<'_>| {
        see_other(
            &loopback_location(port, &app_state, provider.as_str(), &outcome),
            &[],
        )
    };
    if state.accounts.capacity() == 0 {
        return back(Outcome::Incomplete);
    }
    let intent = Intent::App {
        port,
        state: app_state,
        challenge,
    };
    match prepare(state, source, (provider.clone(), None), intent).await {
        Ok((location, id_text)) => see_other(&location, &[cookies::transaction_set(&id_text)]),
        Err(Stop::Throttled(wait)) => back(Outcome::Throttled(wait)),
        Err(Stop::Unreachable) => back(Outcome::Unreachable),
        Err(Stop::Busy) => back(Outcome::Incomplete),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RedeemBody {
    code: String,
    verifier: String,
}

/// `POST /api/oidc/redeem`: 200 `{"token"}`; every failure is the one 400 `invalid`, a blocked
/// source 429. A body that is not exactly `{"code","verifier"}` fails like a wrong code, and is
/// counted like one.
pub(crate) async fn redeem(state: &AppState, source: IpAddr, body: Body) -> Response {
    let read = axum::body::to_bytes(body, BODY_MAX).await.ok();
    let (code, verifier) = read
        .and_then(|bytes| serde_json::from_slice::<RedeemBody>(&bytes).ok())
        .map(|b| (b.code, b.verifier))
        .unwrap_or_default();
    let answer = ask(state, |reply| {
        Message::Redeem(Redeem {
            source,
            code,
            verifier,
            reply,
        })
    })
    .await;
    match answer {
        Some(RedeemAnswer::Token(token)) => {
            json(StatusCode::OK, &json!({"token": token.to_text()}))
        }
        Some(RedeemAnswer::Invalid) => invalid(),
        Some(RedeemAnswer::Blocked(wait)) => throttled(wait),
        None => busy(),
    }
}
