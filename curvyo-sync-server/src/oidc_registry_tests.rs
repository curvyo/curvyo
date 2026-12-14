//! The registry's slot under a caller that gives up, and the recheck of a start, against a
//! loopback provider that answers its discovery slowly.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::*;
use crate::config_accounts::ClientSecret;

/// A loopback provider: `delay` before the discovery document; `hits` counts the documents served.
fn provider(delay: Duration) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&hits);
    let issuer = base.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (issuer, counted) = (issuer.clone(), Arc::clone(&counted));
            thread::spawn(move || {
                let mut stream = stream.unwrap();
                let mut buffer = [0_u8; 2048];
                let n = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..n]).into_owned();
                let body = if request.contains("openid-configuration") {
                    thread::sleep(delay);
                    counted.fetch_add(1, Ordering::SeqCst);
                    format!(
                        r#"{{"issuer":"{issuer}","authorization_endpoint":"{issuer}/authorize","token_endpoint":"{issuer}/token","jwks_uri":"{issuer}/jwks","response_types_supported":["code"],"subject_types_supported":["public"],"id_token_signing_alg_values_supported":["RS256"]}}"#
                    )
                } else {
                    r#"{"keys":[]}"#.to_owned()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (base, hits)
}

fn registry(issuer: &str) -> (Arc<Registry>, ProviderId) {
    let id = ProviderId::new("kc").unwrap();
    let config = OidcProvider {
        id: id.clone(),
        name: "Keycloak".to_owned(),
        issuer: issuer.to_owned(),
        client_id: "curvyo".to_owned(),
        client_secret: ClientSecret::default(),
        scopes: vec!["openid".to_owned()],
        email_domain: None,
        group_claim: None,
        allow_group: None,
    };
    let public = "https://cloud.example.org".parse::<PublicUrl>().unwrap();
    (
        Registry::new(&[config], Some(&public), Log::new(std::io::sink())),
        id,
    )
}

/// A caller that drops its `ready` while the discovery runs leaves the slot to a later caller, who
/// gets the provider (review R1: the slot stayed `Working` for ever).
#[tokio::test]
async fn a_dropped_ready_does_not_leave_the_provider_stuck() {
    let (issuer, hits) = provider(Duration::from_millis(600));
    let (registry, id) = registry(&issuer);
    let gave_up = tokio::time::timeout(
        Duration::from_millis(150),
        registry.ready(&id, Look::Cached),
    )
    .await;
    assert!(gave_up.is_err(), "the discovery was slower than the caller");
    assert!(registry.ready(&id, Look::Cached).await.is_some());
    assert_eq!(hits.load(Ordering::SeqCst), 1, "one discovery served both");
}

/// A start reads the discovery again; a callback uses the one it has.
#[tokio::test]
async fn a_recheck_reads_again_and_a_cached_look_does_not() {
    let (issuer, hits) = provider(Duration::ZERO);
    let (registry, id) = registry(&issuer);
    assert!(registry.ready(&id, Look::Cached).await.is_some());
    assert!(registry.ready(&id, Look::Cached).await.is_some());
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert!(registry.ready(&id, Look::Recheck).await.is_some());
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}
