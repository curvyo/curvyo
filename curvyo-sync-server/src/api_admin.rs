//! The `/api/admin/*` routes (ADR k68q note 2026-12-14 (b2) decisions 3 and 7, criterion 37).
//!
//! Every path under `/api/admin/` is asked of the accounts task together with the session cookie,
//! and the task answers only a session that holds admin rights at that request. For anybody else
//! (no cookie, a regular user, an admin whose window ended) the route answers the 404 of a path
//! that does not exist, whatever the method, the body or the CSRF proof: so the answer never
//! tells whether the function exists. A state-changing route answers an admin without the CSRF
//! proof with 403, and a body that is not what the route reads with 400.

use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use curvyo_account_core::{AccountId, Bytes, Login, Reference, SettingKey, SettingValue};
use serde_json::{Map, Value};
use tokio::sync::oneshot;

use crate::accounts_browser::{Action, Answer, Call};
use crate::accounts_task::ToAccounts;
use crate::admin_wire_accounts::{parse_key, parse_value};
use crate::api::{BODY_MAX, busy, csrf_ok, json, not_found, session_token};
use crate::routes::AppState;

/// Answers a request for a path under `/api/admin/`.
pub(crate) async fn route(
    state: &AppState,
    method: &Method,
    path: &str,
    query: &str,
    headers: &HeaderMap,
    body: Body,
) -> Response {
    let Some(token) = session_token(headers) else {
        return not_found();
    };
    let call = if *method == Method::GET {
        get(path, query)
    } else if *method == Method::POST {
        let allowed = csrf_ok(state, headers);
        let bytes = axum::body::to_bytes(body, BODY_MAX).await.ok();
        post(path, allowed, bytes.as_deref())
    } else {
        Err(Answer::not_found())
    };
    let (reply, answer) = oneshot::channel();
    if state
        .accounts
        .try_send(ToAccounts::Browser { token, call, reply })
        .is_err()
    {
        return busy();
    }
    match answer.await {
        Ok(Some(answer)) => {
            let status = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::NOT_FOUND);
            json(status, &answer.body)
        }
        Ok(None) => not_found(),
        Err(_) => busy(),
    }
}

fn get(path: &str, query: &str) -> Result<Call, Answer> {
    match path {
        "/api/admin/overview" => Ok(Call::Overview),
        "/api/admin/accounts" => Ok(Call::Accounts),
        "/api/admin/identities" => Ok(Call::Identities),
        "/api/admin/rooms" => form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == "account")
            .and_then(|(_, value)| AccountId::parse(&value))
            .map(Call::Rooms)
            .ok_or_else(|| Answer::error("unknown-account")),
        _ => Err(Answer::not_found()),
    }
}

fn forbidden() -> Answer {
    Answer {
        status: 403,
        body: serde_json::json!({"error": "forbidden"}),
    }
}

fn post(path: &str, csrf: bool, body: Option<&[u8]>) -> Result<Call, Answer> {
    if !matches!(
        path,
        "/api/admin/settings" | "/api/admin/account" | "/api/admin/allow"
    ) {
        return Err(Answer::not_found());
    }
    if !csrf {
        return Err(forbidden());
    }
    let object = body
        .and_then(|b| serde_json::from_slice::<Value>(b).ok())
        .and_then(|v| match v {
            Value::Object(object) => Some(object),
            _ => None,
        })
        .ok_or_else(|| Answer::error("invalid"))?;
    match path {
        "/api/admin/settings" => settings(&object),
        "/api/admin/account" => account(&object),
        _ => allow(&object),
    }
}

/// The keys of `object` must all be among `allowed`.
fn only(object: &Map<String, Value>, allowed: &[&str]) -> Result<(), Answer> {
    if object.keys().all(|k| allowed.contains(&k.as_str())) {
        Ok(())
    } else {
        Err(Answer::error("invalid"))
    }
}

/// `{"key","value"}`; `login` may be `optional` or `required` only (`off` is the operator's).
fn settings(object: &Map<String, Value>) -> Result<Call, Answer> {
    only(object, &["key", "value"])?;
    let invalid = |_| Answer::error("invalid");
    let key: SettingKey = parse_key(object.get("key").and_then(Value::as_str)).map_err(invalid)?;
    let value = parse_value(key, object.get("value")).map_err(invalid)?;
    if value == SettingValue::Login(Login::Off) {
        return Err(Answer::error("invalid"));
    }
    Ok(Call::Settings { key, value })
}

/// `{"account","action":"disable"|"enable"}`, `{.., "action":"quota","quota":n|null}`,
/// `{.., "action":"delete","name":"<typed>"}`.
fn account(object: &Map<String, Value>) -> Result<Call, Answer> {
    only(object, &["account", "action", "quota", "name"])?;
    let id = object
        .get("account")
        .and_then(Value::as_str)
        .and_then(AccountId::parse)
        .ok_or_else(|| Answer::error("unknown-account"))?;
    let action = object.get("action").and_then(Value::as_str);
    let extra = |key: &str| object.contains_key(key);
    let action = match action {
        Some("disable") if !extra("quota") && !extra("name") => Action::Disable,
        Some("enable") if !extra("quota") && !extra("name") => Action::Enable,
        Some("quota") if extra("quota") && !extra("name") => match &object["quota"] {
            Value::Null => Action::Quota(None),
            number => Action::Quota(Some(Bytes(
                number.as_u64().ok_or_else(|| Answer::error("invalid"))?,
            ))),
        },
        Some("delete") if extra("name") && !extra("quota") => Action::Delete(
            object["name"]
                .as_str()
                .ok_or_else(|| Answer::error("invalid"))?
                .to_owned(),
        ),
        _ => return Err(Answer::error("invalid")),
    };
    Ok(Call::Account {
        account: id,
        action,
    })
}

/// `{"ref"}`, in either case.
fn allow(object: &Map<String, Value>) -> Result<Call, Answer> {
    only(object, &["ref"])?;
    object
        .get("ref")
        .and_then(Value::as_str)
        .and_then(Reference::parse)
        .map(Call::Allow)
        .ok_or_else(|| Answer::error("unknown-ref"))
}
