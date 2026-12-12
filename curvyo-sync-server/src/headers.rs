//! The security headers every response carries (ADR 1zr0 decision 3, ADR 49wc decision 4): the
//! content security policy, `nosniff`, `no-referrer`, and HSTS only behind an `https` public URL.

use axum::extract::State;
use axum::http::HeaderValue;
use axum::http::header::{
    CONTENT_SECURITY_POLICY, REFERRER_POLICY, STRICT_TRANSPORT_SECURITY, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::Response;

/// The page may load and connect to its own origin, plus exactly one foreign origin (criterion 3,
/// Frage fhad A, 2026-12-12): `connect-src 'self'` covers `ws://` and `wss://` to the same host;
/// `blob:` there lets the page read back an object URL it made itself (the material test photo's
/// crop), which is no network request; `https://models.curvyo.org` is the AI model host (the
/// `MODEL_HOST` constant of `curvyo-imageai-core`, ADR 0076), so the three AI steps of Adjust can
/// download their model on Run. This crate does not depend on that crate, so the literal is kept
/// here. No other directive names a host. `data:` and `blob:` images and fonts are the editor's
/// own drawings and loaded fonts, never another origin.
pub(crate) const CONTENT_SECURITY_POLICY_VALUE: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; font-src 'self' data: blob:; worker-src 'self'; connect-src 'self' blob: https://models.curvyo.org; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// No type guessing by the browser.
pub(crate) const CONTENT_TYPE_OPTIONS: &str = "nosniff";
/// No address of the cloud in a request to anyone else.
pub(crate) const REFERRER_POLICY_VALUE: &str = "no-referrer";
/// HSTS for one year; never `includeSubDomains` or `preload` (the operator owns the domain).
pub(crate) const STRICT_TRANSPORT_SECURITY_VALUE: &str = "max-age=31536000";

/// Whether the public URL is `https` (HSTS is sent only then).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Https(pub bool);

/// Adds the security headers to `response`.
pub(crate) async fn add(State(Https(https)): State<Https>, mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_SECURITY_POLICY_VALUE),
    );
    headers.insert(
        X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static(CONTENT_TYPE_OPTIONS),
    );
    headers.insert(
        REFERRER_POLICY,
        HeaderValue::from_static(REFERRER_POLICY_VALUE),
    );
    if https {
        headers.insert(
            STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static(STRICT_TRANSPORT_SECURITY_VALUE),
        );
    }
    response
}
