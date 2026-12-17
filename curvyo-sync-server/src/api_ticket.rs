//! `POST /api/ticket` and `GET /api/account` (ADR zway and k68q notes 2026-12-14 (b2)): a page that
//! holds a session asks for a relay ticket, or for what its account's rooms add up to.
//!
//! The accounts task vouches for the session; the ticket's 32 bytes are drawn here and only their
//! hash goes to the hub, so nothing of a ticket is stored, logged or kept after the answer. The
//! ticket is for the first frame of the `wss://` relay socket only.

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use curvyo_account_core::{AccountId, Secret, TICKET_LIFETIME};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::accounts_signin::Message;
use crate::api::{BODY_MAX, Presented, ask, busy, invalid, json, presented, signed_out};
use crate::entropy;
use crate::hub::ToHub;
use crate::routes::AppState;

/// The enabled account of the request's session; the answer to give when there is none.
async fn session_account(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AccountId, Box<Response>> {
    let Presented::Token(token, kind) = presented(headers) else {
        return Err(Box::new(signed_out()));
    };
    match ask(state, |reply| Message::Session { token, kind, reply }).await {
        Some(Some(account)) => Ok(account),
        Some(None) => Err(Box::new(signed_out())),
        None => Err(Box::new(busy())),
    }
}

/// `POST /api/ticket`: a ticket for the session's account. The body is exactly `{}`.
pub(crate) async fn ticket(state: &AppState, headers: &HeaderMap, body: Body) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let empty = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v.as_object().map(serde_json::Map::is_empty));
    if empty != Some(true) {
        return invalid();
    }
    let account = match session_account(state, headers).await {
        Ok(account) => account,
        Err(answer) => return *answer,
    };
    let Some(ticket) = entropy::bytes::<32>().map(Secret) else {
        return busy();
    };
    let (done, held) = oneshot::channel();
    let sent = state.hub.send(ToHub::Ticket {
        hash: ticket.hash(),
        account,
        done,
    });
    if sent.is_err() || !held.await.unwrap_or(false) {
        return busy();
    }
    json(
        StatusCode::OK,
        &json!({
            "ticket": ticket.to_text(),
            "account": account.to_string(),
            "expires_in": TICKET_LIFETIME.0,
        }),
    )
}

/// `GET /api/account`: the rooms and bytes linked to the session's account (old ones included),
/// its current group room, the ids and sizes of its current backup records (nothing else of them)
/// and the numbers of its old cloud space (`old`, `null` when there is none; no names, and only its old
/// device groups' room ids, so a browser of one knows it is still the account's).
pub(crate) async fn account(state: &AppState, headers: &HeaderMap) -> Response {
    let account = match session_account(state, headers).await {
        Ok(account) => account,
        Err(answer) => return *answer,
    };
    let (reply, answer) = oneshot::channel();
    if state
        .hub
        .send(ToHub::AccountUsage { account, reply })
        .is_err()
    {
        return busy();
    }
    let Ok(usage) = answer.await else {
        return busy();
    };
    json(
        StatusCode::OK,
        &json!({
            "rooms": usage.rooms,
            "bytes": usage.bytes,
            "linked_group": usage.linked_group.map(crate::store::room_hex),
            "backups": usage.backups.iter().map(|(id, bytes)| {
                json!({"id": curvyo_account_core::links_file::BackupRef(id.0).to_string(), "bytes": bytes})
            }).collect::<Vec<_>>(),
            "old": usage.old.map(|old| json!({
                "rooms": old.rooms,
                "bytes": old.bytes,
                "last_write": old.last_write,
                "backups": old.backups,
                "groups": old.groups.iter().copied().map(crate::store::room_hex).collect::<Vec<_>>(),
            })),
        }),
    )
}
