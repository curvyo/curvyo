//! The routes that carry a sign-in through the provider (ADR k68q note 2026-12-14 decisions 5, 6):
//! the start answers the provider's URL as JSON, the callback ends in a redirect.
//!
//! The redirect's fragment holds our own words and nothing the provider sent.

use std::net::IpAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, LOCATION, RETRY_AFTER};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use curvyo_account_core::app_signin::{Outcome as Loopback, loopback_location};
use curvyo_account_core::audit::Failure;
use curvyo_account_core::callback::{CallbackError, Query};
use curvyo_account_core::claims::Filters;
use curvyo_account_core::transaction::{Intent, Transaction};
use curvyo_account_core::{AccountId, ProviderId, Reference, Secret, TokenHash};
use serde::Deserialize;
use serde_json::json;

use crate::accounts_delete::{Confirm, DeleteAnswer, Who};
use crate::accounts_signin::{CallbackAnswer, Message, SignIn, SignInAnswer, StartAnswer};
use crate::api::{BODY_MAX, ask, invalid, json, session_token, with_cookies, with_header};
use crate::clock;
use crate::cookies;
use crate::entropy;
use crate::oidc::{self, ExchangeError, Ready};
use crate::oidc_http::CALL_TIMEOUT;
use crate::oidc_registry::Look;
use crate::routes::AppState;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartBody {
    provider: String,
}

/// `POST /api/oidc/start`: the throttle, the provider's discovery, a transaction and the URL.
pub(crate) async fn start(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    body: Body,
) -> Response {
    let Ok(bytes) = axum::body::to_bytes(body, BODY_MAX).await else {
        return invalid();
    };
    let Some(provider) = serde_json::from_slice::<StartBody>(&bytes)
        .ok()
        .and_then(|b| ProviderId::new(&b.provider))
        .filter(|id| state.oidc.config(id).is_some())
    else {
        return invalid();
    };
    begin(
        state,
        source,
        (provider, session_token(headers).map(|t| t.hash())),
        Intent::SignIn,
    )
    .await
}

/// The throttle, the provider's discovery, a transaction and the URL of a sign-in that is `intent`
/// for; `replaces` is the session the new one replaces. A deletion's request asks the provider for
/// a fresh sign-in (`prompt=login`, `max_age=0`, see `oidc.rs`).
pub(crate) async fn begin(
    state: &AppState,
    source: IpAddr,
    (provider, replaces): (ProviderId, Option<TokenHash>),
    intent: Intent,
) -> Response {
    match prepare(state, source, (provider, replaces), intent).await {
        Ok((location, id_text)) => with_cookies(
            json(StatusCode::OK, &json!({ "location": location })),
            &[cookies::transaction_set(&id_text)],
        ),
        Err(Stop::Throttled(wait)) => throttled(wait),
        Err(Stop::Unreachable | Stop::Busy) => unavailable(),
    }
}

/// Why a start made no transaction.
pub(crate) enum Stop {
    /// The source's starts are limited: wait this many seconds.
    Throttled(u64),
    /// The provider cannot be reached.
    Unreachable,
    /// The accounts task has no room or is gone.
    Busy,
}

/// The throttle, the discovery and the transaction of a start: the provider's URL and the text of
/// the transaction cookie's value.
pub(crate) async fn prepare(
    state: &AppState,
    source: IpAddr,
    (provider, replaces): (ProviderId, Option<TokenHash>),
    intent: Intent,
) -> Result<(String, String), Stop> {
    match ask(state, |reply| Message::Start { source, reply }).await {
        Some(StartAnswer::Go) => {}
        Some(StartAnswer::Wait(wait)) => return Err(Stop::Throttled(wait)),
        None => return Err(Stop::Busy),
    }
    let Some(ready) = state.oidc.ready(&provider, Look::Recheck).await else {
        return Err(Stop::Unreachable);
    };
    let Some((id, transaction)) = new_transaction(provider, replaces, intent) else {
        return Err(Stop::Busy);
    };
    let location = ready.authorization_url(&transaction);
    let id_text = id.to_text();
    match ask(state, |reply| Message::Begin {
        id,
        transaction: Box::new(transaction),
        reply,
    })
    .await
    {
        Some(true) => Ok((location, id_text)),
        Some(false) => Err(Stop::Throttled(60)),
        None => Err(Stop::Busy),
    }
}

/// 429 with the wait in the body and in `Retry-After`.
pub(crate) fn throttled(wait: u64) -> Response {
    with_header(
        json(
            StatusCode::TOO_MANY_REQUESTS,
            &json!({"outcome": "throttled", "wait": wait}),
        ),
        RETRY_AFTER,
        &wait.to_string(),
    )
}

/// 503: the provider cannot be reached.
fn unavailable() -> Response {
    json(
        StatusCode::SERVICE_UNAVAILABLE,
        &json!({"outcome": "unreachable"}),
    )
}

/// A transaction under a fresh id, every secret from the server's own entropy.
fn new_transaction(
    provider: ProviderId,
    replaces: Option<TokenHash>,
    intent: Intent,
) -> Option<(Secret, Transaction)> {
    let id = Secret(entropy::bytes()?);
    let transaction = Transaction {
        provider,
        state: Secret(entropy::bytes()?),
        nonce: Secret(entropy::bytes()?),
        verifier: Secret(entropy::bytes()?),
        created: clock::now(),
        replaces,
        intent,
    };
    Some((id, transaction))
}

/// What the callback's query holds; values are percent-decoded.
#[derive(Default)]
struct Params {
    code: Option<String>,
    state: String,
    iss: Option<String>,
    error: Option<String>,
}

fn params(query: &str) -> Params {
    let mut out = Params::default();
    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        let value = value.into_owned();
        match key.as_ref() {
            "code" if out.code.is_none() => out.code = Some(value),
            "state" if out.state.is_empty() => out.state = value,
            "iss" if out.iss.is_none() => out.iss = Some(value),
            "error" if out.error.is_none() => out.error = Some(value),
            _ => {}
        }
    }
    out
}

/// How a callback ended, for the fragment.
enum Outcome {
    Ok,
    Refused(Reference),
    Unreachable,
    Throttled(u64),
    Incomplete,
    /// A desktop's sign-in: the one-time code for the redirect to the app.
    Code(Secret),
    /// A deletion: the account and its rooms are gone.
    Deleted,
    /// A deletion: the person signed in as another identity.
    OtherAccount,
    /// A deletion: the provider did not sign the person in again just now.
    NotFresh,
    /// A deletion: something could not be stored or deleted.
    Failed,
}

/// `GET /api/oidc/callback`: always a `303` to the page, the transaction cookie cleared.
pub(crate) async fn callback(
    state: &AppState,
    source: IpAddr,
    headers: &HeaderMap,
    query: &str,
) -> Response {
    let id =
        cookies::read(headers, cookies::TRANSACTION_COOKIE).and_then(|v| Secret::from_text(&v));
    let mut cookies_out = vec![cookies::transaction_clear()];
    let (provider, outcome, intent) =
        match ask(state, |reply| Message::Callback { source, id, reply }).await {
            Some(CallbackAnswer::Taken(transaction)) => {
                let provider = transaction.provider.clone();
                let intent = transaction.intent;
                let (outcome, session) = finish(state, source, &params(query), *transaction).await;
                if let Some(token) = session {
                    cookies_out.push(cookies::session_set(&token.to_text()));
                }
                if matches!(outcome, Outcome::Deleted) {
                    cookies_out.push(cookies::session_clear());
                }
                (Some(provider), outcome, intent)
            }
            Some(CallbackAnswer::Blocked(wait, intent)) => (None, Outcome::Throttled(wait), intent),
            // Or the inbox is full or the task is gone: nothing was decided, the person tries
            // again.
            Some(CallbackAnswer::NoTransaction) | None => {
                (None, Outcome::Incomplete, Intent::SignIn)
            }
        };
    redirect(state, (intent, provider.as_ref()), &outcome, &cookies_out)
}

/// Records the failed sign-in (counted by the throttle or not) before the answer is sent.
async fn fail(
    state: &AppState,
    source: IpAddr,
    provider: &ProviderId,
    reason: Failure,
    counted: bool,
) {
    let provider = Some(provider.clone());
    ask(state, |reply| Message::Failed {
        source,
        provider,
        reason,
        counted,
        reply,
    })
    .await;
}

/// The checks and the exchange of a callback whose transaction was found.
async fn finish(
    state: &AppState,
    source: IpAddr,
    params: &Params,
    transaction: Transaction,
) -> (Outcome, Option<Secret>) {
    let provider = transaction.provider.clone();
    let replaces = transaction.replaces;
    let intent = transaction.intent;
    let Some(ready) = state.oidc.ready(&provider, Look::Cached).await else {
        fail(state, source, &provider, Failure::ProviderError, false).await;
        return (Outcome::Unreachable, None);
    };
    let query = Query {
        error: params.error.as_deref(),
        state: &params.state,
        iss: params.iss.as_deref(),
    };
    if let Err(error) = oidc::check_query(&query, &transaction.state, &ready) {
        let reason = match error {
            CallbackError::ProviderError => Failure::ProviderError,
            CallbackError::State => Failure::State,
            CallbackError::Issuer => Failure::Issuer,
        };
        fail(state, source, &provider, reason, true).await;
        return (Outcome::Incomplete, None);
    }
    let Some(code) = params.code.clone() else {
        fail(state, source, &provider, Failure::Token, true).await;
        return (Outcome::Incomplete, None);
    };
    match exchange(Arc::clone(&ready), code, transaction).await {
        Ok(claims) => match intent {
            Intent::SignIn => {
                sign_in(state, source, &provider, &ready, (claims, replaces, None)).await
            }
            Intent::App { challenge, .. } => {
                let app = Some(challenge);
                sign_in(state, source, &provider, &ready, (claims, None, app)).await
            }
            Intent::Delete(account) => {
                let who = Some((ready.issuer_text().to_owned(), claims.subject));
                (delete(state, source, (account, provider), who).await, None)
            }
        },
        // The provider did not sign the person in again just now (`auth_time`).
        Err(ExchangeError::NotFresh) => {
            let Intent::Delete(account) = intent else {
                return (Outcome::Incomplete, None);
            };
            (delete(state, source, (account, provider), None).await, None)
        }
        Err(ExchangeError::Unreachable(_)) => {
            fail(state, source, &provider, Failure::ProviderError, false).await;
            (Outcome::Unreachable, None)
        }
        Err(ExchangeError::Token) => {
            fail(state, source, &provider, Failure::Token, true).await;
            (Outcome::Incomplete, None)
        }
        Err(ExchangeError::IdToken) => {
            fail(state, source, &provider, Failure::IdToken, true).await;
            (Outcome::Incomplete, None)
        }
    }
}

/// The blocking exchange on its own thread, under the same 10 s as every call.
async fn exchange(
    ready: Arc<Ready>,
    code: String,
    transaction: Transaction,
) -> Result<curvyo_account_core::claims::Claims, ExchangeError> {
    let work = tokio::task::spawn_blocking(move || ready.exchange(&code, &transaction));
    match tokio::time::timeout(CALL_TIMEOUT, work).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) | Err(_) => Err(ExchangeError::Unreachable(
            crate::oidc_http::HttpError::Timeout,
        )),
    }
}

/// Hands the identity of a fresh sign-in (or none, when it was not fresh) to the accounts task,
/// which deletes only for the account's own identity.
async fn delete(
    state: &AppState,
    source: IpAddr,
    (account, provider): (AccountId, ProviderId),
    who: Who,
) -> Outcome {
    let answer = ask(state, |reply| {
        Message::DeleteConfirm(Confirm {
            account,
            provider,
            source,
            who,
            reply,
        })
    })
    .await;
    match answer {
        Some(DeleteAnswer::Deleted) => Outcome::Deleted,
        Some(DeleteAnswer::OtherAccount) => Outcome::OtherAccount,
        Some(DeleteAnswer::NotFresh) => Outcome::NotFresh,
        Some(DeleteAnswer::Failed) => Outcome::Failed,
        None => Outcome::Incomplete,
    }
}

/// Hands verified claims to the accounts task and maps its answer.
async fn sign_in(
    state: &AppState,
    source: IpAddr,
    provider: &ProviderId,
    ready: &Ready,
    (claims, replaces, app): (
        curvyo_account_core::claims::Claims,
        Option<TokenHash>,
        Option<[u8; 32]>,
    ),
) -> (Outcome, Option<Secret>) {
    let Some(config) = state.oidc.config(provider) else {
        return (Outcome::Incomplete, None);
    };
    let sign_in = SignIn {
        provider: provider.clone(),
        issuer: ready.issuer_text().to_owned(),
        filters: Filters {
            email_domain: config.email_domain.clone(),
            allow_group: config.allow_group.clone(),
        },
        claims,
        source,
        replaces,
        app,
    };
    match ask(state, |reply| Message::Verified {
        sign_in: Box::new(sign_in),
        reply,
    })
    .await
    {
        Some(SignInAnswer::Signed(token)) => (Outcome::Ok, Some(token)),
        Some(SignInAnswer::Code(code)) => (Outcome::Code(code), None),
        Some(SignInAnswer::Refused(reference)) => (Outcome::Refused(reference), None),
        Some(SignInAnswer::Incomplete) | None => (Outcome::Incomplete, None),
    }
}

/// The `303` to `<public_url>/#signin=<outcome>&provider=<id>[&ref=<REF>|&wait=<s>]` (for a
/// deletion `#delete=<outcome>&provider=<id>[&wait=<s>]`): keys in that order, only our own
/// words, a configured id, a random reference and a number.
fn redirect(
    state: &AppState,
    (intent, provider): (Intent, Option<&ProviderId>),
    outcome: &Outcome,
    cookies_out: &[String],
) -> Response {
    if let Intent::App {
        port,
        state: app_state,
        ..
    } = intent
    {
        return see_other(&loopback(port, &app_state, provider, outcome), cookies_out);
    }
    let (word, extra) = match outcome {
        Outcome::Ok | Outcome::Code(_) => ("ok", String::new()),
        Outcome::Refused(reference) => ("refused", format!("&ref={reference}")),
        Outcome::Unreachable => ("unreachable", String::new()),
        Outcome::Throttled(wait) => ("throttled", format!("&wait={wait}")),
        Outcome::Incomplete => ("incomplete", String::new()),
        Outcome::Deleted => ("deleted", String::new()),
        Outcome::OtherAccount => ("other-account", String::new()),
        Outcome::NotFresh => ("not-fresh", String::new()),
        Outcome::Failed => ("failed", String::new()),
    };
    let key = match intent {
        Intent::SignIn | Intent::App { .. } => "signin",
        Intent::Delete(_) => "delete",
    };
    let base = state
        .identity
        .1
        .as_ref()
        .map_or_else(String::new, ToString::to_string);
    let provider = provider.map_or("", ProviderId::as_str);
    let location = format!("{base}/#{key}={word}&provider={provider}{extra}");
    see_other(&location, cookies_out)
}

/// The address of the app's listener for how a desktop's sign-in ended.
fn loopback(
    port: u16,
    app_state: &[u8; 32],
    provider: Option<&ProviderId>,
    outcome: &Outcome,
) -> String {
    let outcome = match outcome {
        Outcome::Code(code) => Loopback::Ok(code),
        Outcome::Refused(reference) => Loopback::Refused(*reference),
        Outcome::Unreachable => Loopback::Unreachable,
        Outcome::Throttled(wait) => Loopback::Throttled(*wait),
        _ => Loopback::Incomplete,
    };
    loopback_location(
        port,
        app_state,
        provider.map_or("", ProviderId::as_str),
        &outcome,
    )
}

/// A `303 See Other` to `location`, never cached, with these `Set-Cookie` values.
pub(crate) fn see_other(location: &str, cookies_out: &[String]) -> Response {
    let mut response = (StatusCode::SEE_OTHER, Body::empty()).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = location.parse() {
        headers.insert(LOCATION, value);
    }
    headers.insert(
        CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/json"),
    );
    with_cookies(response, cookies_out)
}
