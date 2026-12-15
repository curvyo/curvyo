//! The one dispatcher of the `/api` routes of sign-in (ADR k68q note 2026-12-14 decisions 5 to 7):
//! an unknown path, a wrong method and a cloud with login off give the same 404 from here. A route
//! that needs the accounts task answers 503 `busy` while its inbox is full.

use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_TYPE, HeaderName, ORIGIN, RETRY_AFTER, SET_COOKIE,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use curvyo_account_core::{Login, Secret};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::accounts_signin::{MeInfo, Message};
use crate::accounts_task::ToAccounts;
use crate::cookies;
use crate::forwarded::client_address;
use crate::routes::AppState;

/// The only body a start reads is a short JSON object.
pub(crate) const BODY_MAX: usize = 1024;

/// Answers every `/api` request.
pub(crate) async fn route(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if state.login.borrow().login == Login::Off {
        return not_found();
    }
    let source = source_of(&state, peer.ip(), &headers);
    // The callback answers a full inbox with its own redirect (`incomplete`), the rest with 503.
    if state.accounts.capacity() == 0 && uri.path() != "/api/oidc/callback" {
        return busy();
    }
    match (method, uri.path()) {
        (Method::POST, "/api/oidc/start") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_oidc::start(&state, source, &headers, body).await
        }
        (Method::GET, "/api/oidc/callback") => {
            crate::api_oidc::callback(&state, source, &headers, uri.query().unwrap_or_default())
                .await
        }
        (method, path) if path.starts_with("/api/admin/") => {
            crate::api_admin::route(
                &state,
                &method,
                path,
                uri.query().unwrap_or_default(),
                &headers,
                body,
            )
            .await
        }
        (Method::GET, "/api/me") => me(&state, &headers).await,
        (Method::GET, "/api/account") => crate::api_ticket::account(&state, &headers).await,
        (Method::POST, "/api/account/delete") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_delete::start(&state, source, &headers, body).await
        }
        (Method::POST, "/api/ticket") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_ticket::ticket(&state, &headers, body).await
        }
        (Method::POST, "/api/signout") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            sign_out(&state, source, &headers, false).await
        }
        (Method::POST, "/api/signout-everywhere") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            sign_out(&state, source, &headers, true).await
        }
        _ => not_found(),
    }
}

/// The client's address: the peer's, or the one a trusted proxy names (ADR 49wc decision 3).
fn source_of(state: &AppState, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
    let forwarded: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    let forwarded = (!forwarded.is_empty()).then(|| forwarded.join(","));
    client_address(peer, forwarded.as_deref(), &state.trusted)
}

/// The CSRF rule of a state-changing request: a JSON content type and an `Origin` that is the
/// origin of the public URL, byte for byte (ADR k68q note 2026-12-14 decision 7).
pub(crate) fn csrf_ok(state: &AppState, headers: &HeaderMap) -> bool {
    let json_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|media| media.trim().eq_ignore_ascii_case("application/json"));
    let origin = state
        .identity
        .1
        .as_ref()
        .map(crate::public_url::PublicUrl::origin);
    let sent = headers.get(ORIGIN).map(HeaderValue::as_bytes);
    json_type && origin.is_some_and(|o| sent == Some(o.as_bytes()))
}

/// A JSON answer: every `/api` answer is JSON and is never cached.
pub(crate) fn json(status: StatusCode, body: &Value) -> Response {
    let mut response = (status, body.to_string()).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `response` with these `Set-Cookie` values added.
pub(crate) fn with_cookies(mut response: Response, cookies: &[String]) -> Response {
    for cookie in cookies {
        if let Ok(value) = HeaderValue::from_str(cookie) {
            response.headers_mut().append(SET_COOKIE, value);
        }
    }
    response
}

/// Sets a header whose value is known to be valid text.
pub(crate) fn with_header(mut response: Response, name: HeaderName, value: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(value) {
        response.headers_mut().insert(name, value);
    }
    response
}

/// The one 404 of every path the sign-in does not answer.
pub(crate) fn not_found() -> Response {
    json(StatusCode::NOT_FOUND, &json!({"error": "not-found"}))
}

/// The accounts task's inbox (or the hub's table) is full: try again in a second.
pub(crate) fn busy() -> Response {
    with_header(
        json(StatusCode::SERVICE_UNAVAILABLE, &json!({"error": "busy"})),
        RETRY_AFTER,
        "1",
    )
}

/// The CSRF rule failed.
fn forbidden() -> Response {
    json(StatusCode::FORBIDDEN, &json!({"error": "forbidden"}))
}

/// The request is not what the route reads.
pub(crate) fn invalid() -> Response {
    json(StatusCode::BAD_REQUEST, &json!({"error": "invalid"}))
}

/// Sends `message` to the accounts task and waits for its answer; `None` when its inbox is full
/// or the task is gone (never waits for room: a full inbox is the caller's 503).
pub(crate) async fn ask<T>(
    state: &AppState,
    message: impl FnOnce(oneshot::Sender<T>) -> Message,
) -> Option<T> {
    let (reply, answer) = oneshot::channel();
    state
        .accounts
        .try_send(ToAccounts::SignIn(message(reply)))
        .ok()?;
    answer.await.ok()
}

/// The session token of the cookie, if there is one of the right form.
pub(crate) fn session_token(headers: &HeaderMap) -> Option<Secret> {
    cookies::read(headers, cookies::SESSION_COOKIE).and_then(|v| Secret::from_text(&v))
}

/// `GET /api/me`: always 200, so a signed-out page logs no error.
async fn me(state: &AppState, headers: &HeaderMap) -> Response {
    let info: Option<MeInfo> = match session_token(headers) {
        Some(token) => ask(state, |reply| Message::Me { token, reply })
            .await
            .flatten(),
        None => None,
    };
    let body = match info {
        Some(info) => json!({
            "signed_in": true,
            "display_name": info.display_name,
            "provider_id": info.provider.as_str(),
            "provider": state.oidc.config(&info.provider).map_or("", |c| c.name.as_str()),
            "admin": info.admin.word(),
        }),
        None => json!({
            "signed_in": false,
            "providers": state
                .oidc
                .listed()
                .map(|(id, name)| json!({"id": id.as_str(), "name": name}))
                .collect::<Vec<_>>(),
        }),
    };
    json(StatusCode::OK, &body)
}

/// `POST /api/signout` and `/api/signout-everywhere`: 200 and the cookie cleared, also for no
/// session.
async fn sign_out(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    everywhere: bool,
) -> Response {
    if let Some(token) = session_token(headers) {
        let recorded = ask(state, |reply| Message::SignOut {
            token,
            everywhere,
            source,
            reply,
        })
        .await;
        if recorded != Some(true) {
            return json(
                StatusCode::INTERNAL_SERVER_ERROR,
                &json!({"error": "store"}),
            );
        }
    }
    with_cookies(
        json(StatusCode::OK, &json!({"ok": true})),
        &[cookies::session_clear()],
    )
}
