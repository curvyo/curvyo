//! The exact text of the two cookies of sign-in (ADR k68q note 2026-12-14 decision 5): the
//! transaction cookie of a sign-in under way, the session cookie.

use axum::http::HeaderMap;
use axum::http::header::COOKIE;
use curvyo_account_core::SESSION_ABSOLUTE;
use curvyo_account_core::transaction::TRANSACTION_LIFETIME;

/// The cookie that names the sign-in under way; `Lax`, because the provider's redirect to the
/// callback is a cross-site top-level navigation.
pub(crate) const TRANSACTION_COOKIE: &str = "__Host-curvyo-oidc";
/// The cookie that names the session; `Strict`.
pub(crate) const SESSION_COOKIE: &str = "__Host-curvyo-session";

/// The `Set-Cookie` value that stores the transaction `value` for the transaction's lifetime.
pub(crate) fn transaction_set(value: &str) -> String {
    format!(
        "{TRANSACTION_COOKIE}={value}; Path=/; Max-Age={}; Secure; HttpOnly; SameSite=Lax",
        TRANSACTION_LIFETIME.0
    )
}

/// The `Set-Cookie` value that removes the transaction cookie.
pub(crate) fn transaction_clear() -> String {
    format!("{TRANSACTION_COOKIE}=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax")
}

/// The `Set-Cookie` value that stores the session `value` for the absolute session lifetime.
pub(crate) fn session_set(value: &str) -> String {
    format!(
        "{SESSION_COOKIE}={value}; Path=/; Max-Age={}; Secure; HttpOnly; SameSite=Strict",
        SESSION_ABSOLUTE.0
    )
}

/// The `Set-Cookie` value that removes the session cookie.
pub(crate) fn session_clear() -> String {
    format!("{SESSION_COOKIE}=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Strict")
}

/// The value of the cookie `name` in the request's `Cookie` headers: the first one of that name.
pub(crate) fn read(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    /// The exact text of the four cookies a browser is sent (criterion 26, security document §7).
    #[test]
    fn the_cookies_are_exactly_these() {
        let v = "a".repeat(43);
        assert_eq!(
            transaction_set(&v),
            format!("__Host-curvyo-oidc={v}; Path=/; Max-Age=600; Secure; HttpOnly; SameSite=Lax")
        );
        assert_eq!(
            session_set(&v),
            format!(
                "__Host-curvyo-session={v}; Path=/; Max-Age=2592000; Secure; HttpOnly; SameSite=Strict"
            )
        );
        assert_eq!(
            transaction_clear(),
            "__Host-curvyo-oidc=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax"
        );
        assert_eq!(
            session_clear(),
            "__Host-curvyo-session=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Strict"
        );
    }

    #[test]
    fn a_cookie_is_found_by_its_whole_name_in_any_header() {
        let mut headers = HeaderMap::new();
        headers.append(
            COOKIE,
            HeaderValue::from_static("x=1; __Host-curvyo-oidc=abc"),
        );
        headers.append(
            COOKIE,
            HeaderValue::from_static("a__Host-curvyo-session=zzz"),
        );
        assert_eq!(read(&headers, TRANSACTION_COOKIE).as_deref(), Some("abc"));
        assert_eq!(read(&headers, SESSION_COOKIE), None);
    }
}
