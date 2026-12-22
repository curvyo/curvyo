//! The one dispatcher of the `/api` routes of sign-in (ADR k68q note 2026-12-14 decisions 5 to 7):
//! an unknown path, a wrong method and a cloud with login off give the same 404 from here. A route
//! that needs the accounts task answers 503 `busy` while its inbox is full.

use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::{ConnectInfo, State};
use axum::http::header::{
    AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE, HeaderName, ORIGIN, RETRY_AFTER, SET_COOKIE,
};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use curvyo_account_core::audit::FreshAct;
use curvyo_account_core::{Login, Secret, SessionKind};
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
    // A request with an `Authorization` header is for a bearer route or it is for nothing.
    if headers.contains_key(AUTHORIZATION) && !bearer_route(&method, uri.path()) {
        return not_found();
    }
    // The callback and the desktop's start answer a full inbox with their own redirect
    // (`incomplete`), the rest with 503.
    let redirects = matches!(
        (&method, uri.path()),
        (&Method::GET, "/api/oidc/callback" | "/api/oidc/start")
    );
    if state.accounts.capacity() == 0 && !redirects {
        return busy();
    }
    match (method, uri.path()) {
        (Method::POST, "/api/oidc/start") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_oidc::start(&state, source, &headers, body).await
        }
        (Method::GET, "/api/oidc/start") => {
            crate::api_app::start(&state, source, uri.query().unwrap_or_default()).await
        }
        (Method::POST, "/api/oidc/redeem") => {
            if !bearer_csrf_ok(&headers) {
                return forbidden();
            }
            crate::api_app::redeem(&state, source, body).await
        }
        (Method::GET, "/api/sessions") => crate::api_sessions::list(&state, &headers).await,
        (Method::POST, "/api/sessions/revoke") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_sessions::revoke(&state, source, &headers, body).await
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
        (
            Method::POST,
            path @ ("/api/account/start-over" | "/api/account/delete-old" | "/api/account/found"),
        ) => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_old_space::start(&state, source, &headers, body, fresh_act(path)).await
        }
        (Method::POST, "/api/account/confirmed") => {
            if !csrf_ok(&state, &headers) {
                return forbidden();
            }
            crate::api_confirmed::confirmed(&state, &headers, body).await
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

/// The act of one of the three start paths on the account's cloud space.
fn fresh_act(path: &str) -> FreshAct {
    match path {
        "/api/account/start-over" => FreshAct::StartOver,
        "/api/account/delete-old" => FreshAct::DeleteOld,
        _ => FreshAct::Found,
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

/// The routes that take `Authorization: Bearer` (ADR k68q note 2026-12-15): every other path with
/// that header answers the 404 of an unknown path.
fn bearer_route(method: &Method, path: &str) -> bool {
    matches!(
        (method, path),
        (&Method::GET, "/api/me" | "/api/account" | "/api/sessions")
            | (
                &Method::POST,
                "/api/ticket" | "/api/signout" | "/api/signout-everywhere" | "/api/sessions/revoke"
            )
    )
}

fn json_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|media| media.trim().eq_ignore_ascii_case("application/json"))
}

/// The CSRF rule of a request that is not a browser page's: a JSON content type and **no**
/// `Origin` (a page cannot set `Authorization` across sites without a preflight that is never
/// granted, and the desktop app sends no `Origin`).
pub(crate) fn bearer_csrf_ok(headers: &HeaderMap) -> bool {
    json_content_type(headers) && !headers.contains_key(ORIGIN)
}

/// The CSRF rule of a state-changing request: a JSON content type and an `Origin` that is the
/// origin of the public URL, byte for byte (ADR k68q note 2026-12-14 decision 7); for a request
/// with a bearer token [`bearer_csrf_ok`].
pub(crate) fn csrf_ok(state: &AppState, headers: &HeaderMap) -> bool {
    if headers.contains_key(AUTHORIZATION) {
        return bearer_csrf_ok(headers);
    }
    let json_type = json_content_type(headers);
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
pub(crate) fn forbidden() -> Response {
    json(StatusCode::FORBIDDEN, &json!({"error": "forbidden"}))
}

/// The request is not what the route reads.
pub(crate) fn invalid() -> Response {
    json(StatusCode::BAD_REQUEST, &json!({"error": "invalid"}))
}

/// Whether a body is exactly the empty JSON object, for a route that asks nothing of its caller.
pub(crate) fn empty_object(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes)
        .is_ok_and(|v| v.as_object().is_some_and(serde_json::Map::is_empty))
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

/// What a request presents as its session.
pub(crate) enum Presented {
    /// A token and the channel it came in: a bearer names an `app` session, a cookie a `browser`
    /// session.
    Token(Secret, SessionKind),
    /// Nothing (no `Authorization`, no cookie of the right form).
    Nothing,
    /// An `Authorization` header that is not exactly `Bearer <43>`; the cookie is not read.
    Malformed,
}

/// The one place that reads the credential: an `Authorization` header wins over the cookie.
pub(crate) fn presented(headers: &HeaderMap) -> Presented {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let Some(value) = values.next() else {
        return session_token(headers).map_or(Presented::Nothing, |t| {
            Presented::Token(t, SessionKind::Browser)
        });
    };
    let token = value
        .to_str()
        .ok()
        .filter(|_| values.next().is_none())
        .and_then(|v| v.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .and_then(|(_, token)| Secret::from_text(token));
    token.map_or(Presented::Malformed, |t| {
        Presented::Token(t, SessionKind::App)
    })
}

/// The `401` of a request without a live session of an enabled account.
pub(crate) fn signed_out() -> Response {
    json(StatusCode::UNAUTHORIZED, &json!({"error": "signed-out"}))
}

/// `GET /api/me`: for a cookie always 200, so a signed-out page logs no error; for a bearer token
/// that names no live app session 401, so the desktop learns that it is signed out.
async fn me(state: &AppState, headers: &HeaderMap) -> Response {
    let (token, kind) = match presented(headers) {
        Presented::Malformed => return signed_out(),
        Presented::Token(token, kind) => (Some(token), kind),
        Presented::Nothing => (None, SessionKind::Browser),
    };
    let info: Option<MeInfo> = match token {
        Some(token) => ask(state, |reply| Message::Me { token, kind, reply })
            .await
            .flatten(),
        None => None,
    };
    if info.is_none() && kind == SessionKind::App {
        return signed_out();
    }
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

/// `POST /api/signout` and `/api/signout-everywhere`: 200, also for no session; a cookie is
/// cleared, a bearer token is the desktop's to forget.
async fn sign_out(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    everywhere: bool,
) -> Response {
    let (token, kind) = match presented(headers) {
        Presented::Malformed => return signed_out(),
        Presented::Token(token, kind) => (Some(token), kind),
        Presented::Nothing => (None, SessionKind::Browser),
    };
    if let Some(token) = token {
        let recorded = ask(state, |reply| Message::SignOut {
            token,
            kind,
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
    let answer = json(StatusCode::OK, &json!({"ok": true}));
    match kind {
        SessionKind::Browser => with_cookies(answer, &[cookies::session_clear()]),
        SessionKind::App => answer,
    }
}
