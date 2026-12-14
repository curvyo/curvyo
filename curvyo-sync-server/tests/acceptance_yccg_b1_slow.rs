//! Plan task B1.6, criterion 25, the cases that wait out the ten seconds: nightly
//! (`docs/guides/test-suite.md`; named in `.config/nextest.toml`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use serde_json::json;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::Provider;

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

/// A provider that never answers the token call: the sign-in ends `unreachable` within ten
/// seconds, and works again when the provider answers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hanging_token_endpoint_ends_within_ten_seconds() {
    let provider = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    let mut browser = cloud.browser();
    provider.script(|s| s.token_delay = Duration::from_secs(30));
    let start = browser.start("test").await;
    let target = Browser::authorize(&start).await;
    let began = Instant::now();
    let done = browser.callback(&target).await;
    let took = began.elapsed();
    assert_eq!(done.fragment(), "signin=unreachable&provider=test");
    assert!(
        took >= Duration::from_secs(9) && took < Duration::from_secs(12),
        "{took:?}"
    );
    provider.script(|s| s.token_delay = Duration::ZERO);
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
}

/// A provider that was down at the start is read again by the first sign-in start after ten
/// seconds, and the log says it is reachable again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_provider_that_was_down_at_start_is_read_again_after_ten_seconds() {
    let mut provider = Provider::start().await;
    provider.stop().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    let mut browser = cloud.browser();
    tokio::time::sleep(Duration::from_millis(500)).await;
    provider.restart().await;
    let early = browser.start("test").await;
    assert_eq!(
        (early.status, early.json()),
        (503, json!({"outcome": "unreachable"})),
        "not tried again within ten seconds"
    );
    tokio::time::sleep(Duration::from_millis(10_200)).await;
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    assert!(
        cloud
            .log_text()
            .contains("OpenID provider test: reachable again")
    );
}
