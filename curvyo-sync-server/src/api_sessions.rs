//! `GET /api/sessions` and `POST /api/sessions/revoke` (ADR k68q note 2026-12-15, criterion 40
//! point f): a signed-in browser or desktop lists the account's sessions and ends one.
//!
//! A row is a kind, two times and a mark for the caller's own; no address, agent or device name.

use std::net::IpAddr;

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use curvyo_account_core::SessionKind;
use serde::Deserialize;
use serde_json::json;

use crate::accounts_sessions::{Revoke, RevokeAnswer};
use crate::accounts_signin::Message;
use crate::api::{
    BODY_MAX, Presented, ask, busy, invalid, json, presented, signed_out, with_cookies,
};
use crate::cookies;
use crate::routes::AppState;

/// `GET /api/sessions`: the caller's live sessions, newest first.
pub(crate) async fn list(state: &AppState, headers: &HeaderMap) -> Response {
    let Presented::Token(token, kind) = presented(headers) else {
        return signed_out();
    };
    match ask(state, |reply| Message::Sessions { token, kind, reply }).await {
        Some(Some(rows)) => {
            let rows: Vec<_> = rows
                .into_iter()
                .map(|r| {
                    json!({
                        "id": r.id,
                        "kind": r.kind.word(),
                        "created": r.created,
                        "last_use": r.last_use,
                        "current": r.current,
                    })
                })
                .collect();
            json(StatusCode::OK, &json!({"sessions": rows}))
        }
        Some(None) => signed_out(),
        None => busy(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevokeBody {
    id: String,
}

/// `POST /api/sessions/revoke`: ends one session of the caller's account; the caller's own is a
/// sign-out (a browser is sent the cleared cookie).
pub(crate) async fn revoke(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    body: Body,
) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let Ok(RevokeBody { id }) = serde_json::from_slice(&bytes) else {
        return invalid();
    };
    let Presented::Token(token, kind) = presented(headers) else {
        return signed_out();
    };
    let answer = ask(state, |reply| {
        Message::Revoke(Revoke {
            token,
            kind,
            id,
            source,
            reply,
        })
    })
    .await;
    match answer {
        Some(RevokeAnswer::Revoked { current }) => {
            let ok = json(StatusCode::OK, &json!({"ok": true, "current": current}));
            if current && kind == SessionKind::Browser {
                with_cookies(ok, &[cookies::session_clear()])
            } else {
                ok
            }
        }
        Some(RevokeAnswer::Unknown) => json(StatusCode::BAD_REQUEST, &json!({"error": "unknown"})),
        Some(RevokeAnswer::SignedOut) => signed_out(),
        Some(RevokeAnswer::Failed) => json(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"error": "store"}),
        ),
        None => busy(),
    }
}
