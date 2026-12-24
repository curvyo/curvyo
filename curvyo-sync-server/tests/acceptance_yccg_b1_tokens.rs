//! Plan task B1.6, criteria 22 and 25 (decision 8): one case per bad `ID` token and per check, each
//! against a fresh cloud and test provider. Every refusal ends `incomplete`, stores nothing and
//! audits `id-token`; named after the `OpenID` Foundation's RP tests where one exists.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::sync::Arc;

use serde_json::{Value, json};
use support::oidc_cloud::{Cloud, Entry};
use support::oidc_provider::{CLIENT_ID, CLIENT_SECRET, Provider, Script};
use support::oidc_tokens::{Key, Signing};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";

type Mutator = Arc<dyn Fn(&mut Value) + Send + Sync>;

/// A script step that sets the claim `name` to `value`.
fn set(name: &'static str, value: Value) -> Mutator {
    Arc::new(move |c| c[name] = value.clone())
}

/// A script step that removes the claim `name`.
fn remove(name: &'static str) -> Mutator {
    Arc::new(move |c| {
        c.as_object_mut().unwrap().remove(name);
    })
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Signs in once against a provider scripted by `script`; the fragment, with the cloud kept.
async fn attempt(script: impl FnOnce(&mut Script)) -> (String, Cloud, Provider) {
    let provider = Provider::start().await;
    provider.script(script);
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    let fragment = cloud.browser().signin("test").await.fragment();
    (fragment, cloud, provider)
}

async fn refused(name: &str, script: impl FnOnce(&mut Script)) {
    let (fragment, cloud, _provider) = attempt(script).await;
    assert_eq!(fragment, "signin=incomplete&provider=test", "{name}");
    let audit = cloud.audit();
    // A token that does not even parse (a missing `sub`) fails at the token response: both count.
    assert!(
        audit.contains(" event=signin-failed provider=test source=127.0.0.1 reason=id-token\n")
            || audit.contains(" event=signin-failed provider=test source=127.0.0.1 reason=token\n"),
        "{name}: {audit}"
    );
    assert!(!audit.contains("event=signin "), "{name}");
    assert!(
        !cloud.accounts_file().contains("subject-1"),
        "{name}: an account was made"
    );
    let mut browser = cloud.browser();
    assert_eq!(browser.me().await["signed_in"], json!(false), "{name}");
}

async fn accepted(name: &str, script: impl FnOnce(&mut Script)) {
    let (fragment, ..) = attempt(script).await;
    assert_eq!(fragment, "signin=ok&provider=test", "{name}");
}

fn with_keys(script: &mut Script, keys: &[(&str, Key)]) {
    script.keys = keys
        .iter()
        .map(|(kid, key)| ((*kid).to_owned(), *key))
        .collect();
}

fn signing(alg: &str, key: Option<Key>, kid: Option<&str>) -> Signing {
    Signing {
        alg: alg.to_owned(),
        key,
        kid: kid.map(str::to_owned),
        secret: None,
        corrupt: false,
    }
}

/// The algorithms: only RS256 and ES256 are used, and only with a valid signature.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_signature_algorithms() {
    accepted("es256 valid", |s| {
        with_keys(s, &[("e", Key::P256)]);
        s.signing = signing("ES256", Some(Key::P256), Some("e"));
    })
    .await;
    refused("rp-id_token-sig-none", |s| {
        s.signing = signing("none", None, None);
    })
    .await;
    refused("rp-id_token-bad-sig-rs256", |s| s.signing.corrupt = true).await;
    refused("rp-id_token-bad-sig-es256", |s| {
        with_keys(s, &[("e", Key::P256)]);
        s.signing = signing("ES256", Some(Key::P256), Some("e"));
        s.signing.corrupt = true;
    })
    .await;
    refused("hs256 with the client secret", |s| {
        s.signing = signing("HS256", None, None);
        s.signing.secret = Some(CLIENT_SECRET.to_owned());
    })
    .await;
    refused("rs384", |s| {
        s.signing = signing("RS384", Some(Key::RsaA), Some("a"));
    })
    .await;
    refused("ps256", |s| {
        s.signing = signing("PS256", Some(Key::RsaA), Some("a"));
    })
    .await;
    refused("es384", |s| {
        with_keys(s, &[("p384", Key::P384)]);
        s.signing = signing("ES384", Some(Key::P384), Some("p384"));
    })
    .await;
}

/// `rp-id_token-kid-absent-*`: without a `kid` the one key of a one-key set is used, never a
/// guess among several.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_kid() {
    accepted("kid-absent-single-jwks", |s| s.signing.kid = None).await;
    refused("kid-absent-multiple-jwks", |s| {
        with_keys(s, &[("a", Key::RsaA), ("b", Key::RsaB)]);
        s.signing.kid = None;
    })
    .await;
}

/// The key set is fetched again for an unknown `kid`, once; the next unknown `kid` within five
/// minutes is refused without a fetch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_kid_is_fetched_for_once_and_then_not_for_five_minutes() {
    let provider = Provider::start().await;
    let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
    // Every start reads the discovery again (and with it the key set); what the rule below
    // limits are the fetches for an unknown `kid`: the key set's fetches less the discoveries'.
    let for_unknown_kid =
        || provider.hits("/jwks") - provider.hits("/.well-known/openid-configuration");
    assert_eq!(for_unknown_kid(), 0, "the discovery read the key set");
    let mut browser = cloud.browser();
    provider.script(|s| {
        with_keys(s, &[("a", Key::RsaA), ("b", Key::RsaB)]);
        s.signing = signing("RS256", Some(Key::RsaB), Some("b"));
    });
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    assert_eq!(
        for_unknown_kid(),
        0,
        "the start's discovery already read the new key"
    );
    provider.script(|s| s.signing = signing("RS256", Some(Key::RsaB), Some("c")));
    for _ in 0..2 {
        assert_eq!(
            browser.signin("test").await.fragment(),
            "signin=incomplete&provider=test"
        );
    }
    assert_eq!(for_unknown_kid(), 1, "no more fetches within five minutes");
}

/// What a discovery case changes about the provider.
type DiscoveryCase = Box<dyn FnOnce(&mut Script)>;

/// The claims: issuer, audience, authorised party, nonce, times, subject.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_claims() {
    let cases: Vec<(&str, Mutator)> = vec![
        (
            "rp-id_token-issuer-mismatch",
            set("iss", json!("https://other.example")),
        ),
        ("rp-id_token-aud", set("aud", json!("someone-else"))),
        (
            "an untrusted extra audience",
            set("aud", json!([CLIENT_ID, "other-client"])),
        ),
        ("a wrong azp", set("azp", json!("other-client"))),
        ("rp-nonce-invalid", set("nonce", json!("not-the-nonce"))),
        ("a missing nonce", remove("nonce")),
        (
            "rp-id_token-iat 11 minutes old",
            set("iat", json!(now() - 660)),
        ),
        (
            "rp-id_token-iat 2 minutes ahead",
            set("iat", json!(now() + 120)),
        ),
        ("an expired exp", set("exp", json!(now() - 10))),
        ("rp-id_token-sub missing", remove("sub")),
        (
            "a sub of 256 characters",
            set("sub", json!("x".repeat(256))),
        ),
        (
            "a sub with a control character",
            set("sub", json!("a\u{7}b")),
        ),
    ];
    for (name, change) in cases {
        refused(name, |s| s.claims = Some(change)).await;
    }
    refused("a second issuer's valid token", |s| {
        s.claims = Some(set("iss", json!("https://second.example")));
        s.signing = signing("RS256", Some(Key::RsaB), Some("b"));
    })
    .await;
    accepted("an iat 30 seconds ahead is inside the window", |s| {
        s.claims = Some(set("iat", json!(now() + 30)));
    })
    .await;
}

/// Decision 8: the transport rule. A discovery document that names another issuer, or a plain
/// non-loopback endpoint, makes the provider unusable: the start line says why, a start is 503.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_discovery_document_that_cannot_be_trusted() {
    for (name, expected, script) in [
        (
            "issuer",
            "it names the issuer https://other.example, not http://127.0.0.1:",
            Box::new(|s: &mut Script| {
                s.issuer_in_document = Some("https://other.example".to_owned());
            }) as DiscoveryCase,
        ),
        (
            "plain endpoint",
            "it names an endpoint that is not https",
            Box::new(|s: &mut Script| {
                s.authorization_endpoint = Some("http://id.example.org/authorize".to_owned());
            }),
        ),
        (
            "status",
            "not an OpenID discovery document",
            Box::new(|s: &mut Script| {
                s.discovery_status = 404;
            }),
        ),
    ] {
        let provider = Provider::start().await;
        provider.script(script);
        let cloud = Cloud::start(&[Entry::new("test", &provider)], ADMIN).await;
        let mut browser = cloud.browser();
        let start = browser.start("test").await;
        assert_eq!(
            (start.status, start.json()),
            (503, json!({"outcome": "unreachable"})),
            "{name}"
        );
        let log = cloud.log_text();
        let line = log
            .lines()
            .find(|l| l.contains("OpenID provider test: cannot read its discovery document at "))
            .unwrap_or_else(|| panic!("{name}: {log}"));
        assert!(line.contains(expected), "{name}: {line}");
        assert!(
            line.ends_with("); sign-in with it fails until it answers\""),
            "{line}"
        );
        assert!(!log.contains("OpenID provider test: ready"));
    }
}
