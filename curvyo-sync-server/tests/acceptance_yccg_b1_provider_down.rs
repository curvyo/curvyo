//! Plan task B1.6, criterion 25: a provider that is down or failing at start or at the token call
//! ends the sign-in as `unreachable` quickly, costs the person nothing against the throttle, and
//! sign-in works again once the provider answers, without a restart of the cloud.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use serde_json::json;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::Provider;

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

/// Down at the start: the line says so, a start is 503 at once and a start within ten seconds is
/// not retried; the provider's own address is in the line, nothing else.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_provider_that_is_down_at_start_is_named_and_a_start_is_503() {
    let mut provider = Provider::start().await;
    provider.stop().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let log = cloud.log_text();
    assert!(
        log.contains(&format!(
            "OpenID provider test: cannot read its discovery document at {} (connection refused); sign-in with it fails until it answers",
            provider.issuer()
        )),
        "{log}"
    );
    let mut browser = cloud.browser();
    let began = Instant::now();
    let start = browser.start("test").await;
    assert_eq!(
        (start.status, start.json()),
        (503, json!({"outcome": "unreachable"}))
    );
    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(start.all("set-cookie"), [] as [&str; 0]);
    assert_eq!(browser.me().await["signed_in"], json!(false));
}

/// Down at the token call: `unreachable` at once, the person's address is not counted, and a new
/// sign-in works after the provider is back, with no restart of the cloud.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_provider_that_goes_down_at_the_token_call_and_comes_back() {
    let mut provider = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    let mut browser = cloud.browser();
    let start = browser.start("test").await;
    let target = Browser::authorize(&start).await;
    provider.stop().await;
    let began = Instant::now();
    let done = browser.callback(&target).await;
    assert_eq!(done.fragment(), "signin=unreachable&provider=test");
    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(browser.me().await["signed_in"], json!(false));
    let audit = cloud.audit();
    assert!(
        audit.contains(
            " event=signin-failed provider=test source=127.0.0.1 reason=provider-error\n"
        ),
        "{audit}"
    );

    provider.restart().await;
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    assert_eq!(browser.me().await["signed_in"], json!(true));
}

/// A 5xx of the token endpoint is the provider's failure (`unreachable`); a 4xx is a refusal of
/// the code (`incomplete`, counted).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_token_endpoint_failing_on_its_side_or_refusing() {
    let provider = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    let mut browser = cloud.browser();
    provider.script(|s| s.token_status = Some(503));
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=unreachable&provider=test"
    );
    provider.script(|s| s.token_status = Some(400));
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=incomplete&provider=test"
    );
    provider.script(|s| s.token_status = None);
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let audit = cloud.audit();
    assert!(audit.contains("reason=token\n"), "{audit}");
}
