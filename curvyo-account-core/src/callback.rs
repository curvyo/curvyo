//! The checks of a sign-in callback that are ours rather than the library's: the `error`
//! parameter, the `state`, the `iss` parameter, the `iat` window and the `sub` form.

use crate::ids::Secret;
use crate::time::{Seconds, UnixTime};

/// An ID token may be issued at most this long after now (ADR k68q decision 8 item 5).
pub const IAT_FUTURE: Seconds = Seconds(60);
/// An ID token may have been issued at most this long before now.
pub const IAT_PAST: Seconds = Seconds(600);
/// The sign-in that confirms an account's deletion happened at most this long ago (ADR k68q note
/// 2026-12-14 (b2), decision 8 item 6); `auth_time` may not lie more than [`IAT_FUTURE`] ahead.
pub const AUTH_TIME_MAX_AGE: Seconds = Seconds(300);
/// The longest `sub`, in characters.
pub const SUBJECT_MAX: usize = 255;

/// Why a callback is refused before the token is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CallbackError {
    /// The provider answered with an `error` parameter.
    #[error("the provider ended the sign-in with an error")]
    ProviderError,
    /// The `state` is not the one sent.
    #[error("the state is not the one sent")]
    State,
    /// The `iss` parameter is not the issuer, or the provider announced it and sent none.
    #[error("the iss parameter is not the issuer")]
    Issuer,
}

/// What the callback's query held.
#[derive(Debug, Clone, Copy)]
pub struct Query<'a> {
    /// The `error` parameter, if any.
    pub error: Option<&'a str>,
    /// The `state` parameter; missing counts as empty.
    pub state: &'a str,
    /// The `iss` parameter (RFC 9207), if any.
    pub iss: Option<&'a str>,
}

/// Checks the query of a callback against the transaction's `state`, the configured `issuer` and
/// whether the provider announced RFC 9207 (`iss` then must be present). An `error` parameter
/// ends the sign-in first; `state` is compared by digest.
///
/// # Errors
/// See [`CallbackError`].
pub fn check_query(
    query: &Query<'_>,
    state: &Secret,
    issuer: &str,
    iss_announced: bool,
) -> Result<(), CallbackError> {
    if query.error.is_some() {
        return Err(CallbackError::ProviderError);
    }
    if !state.matches_text(query.state) {
        return Err(CallbackError::State);
    }
    match query.iss {
        Some(iss) if iss != issuer => Err(CallbackError::Issuer),
        None if iss_announced => Err(CallbackError::Issuer),
        _ => Ok(()),
    }
}

/// Whether an `iat` (Unix seconds, may be negative) lies in `[now - IAT_PAST, now + IAT_FUTURE]`.
#[must_use]
pub fn iat_ok(iat: i64, now: UnixTime) -> bool {
    let now = i64::try_from(now.0).unwrap_or(i64::MAX);
    let past = i64::try_from(IAT_PAST.0).unwrap_or(i64::MAX);
    let future = i64::try_from(IAT_FUTURE.0).unwrap_or(i64::MAX);
    iat >= now.saturating_sub(past) && iat <= now.saturating_add(future)
}

/// Whether an ID token's `auth_time` (Unix seconds, `None` when the claim is missing) lies in
/// `[now - AUTH_TIME_MAX_AGE, now + IAT_FUTURE]`: the person signed in at the provider just now.
/// A missing claim is not fresh.
#[must_use]
pub fn auth_time_ok(auth_time: Option<i64>, now: UnixTime) -> bool {
    let Some(auth_time) = auth_time else {
        return false;
    };
    let now = i64::try_from(now.0).unwrap_or(i64::MAX);
    let past = i64::try_from(AUTH_TIME_MAX_AGE.0).unwrap_or(i64::MAX);
    let future = i64::try_from(IAT_FUTURE.0).unwrap_or(i64::MAX);
    auth_time >= now.saturating_sub(past) && auth_time <= now.saturating_add(future)
}

/// Whether a `sub` is 1 to 255 characters without a control character (C0, DEL, C1).
#[must_use]
pub fn subject_ok(subject: &str) -> bool {
    let count = subject.chars().count();
    (1..=SUBJECT_MAX).contains(&count) && !subject.chars().any(char::is_control)
}
