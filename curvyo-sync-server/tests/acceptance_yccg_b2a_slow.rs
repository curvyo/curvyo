//! Plan task B2.2, the bounded accounts inbox (debt S5): while the accounts task is busy for ten
//! seconds, routes that need it fill its inbox and the next ones answer 503 `busy`; nightly
//! (`docs/guides/test-suite.md`; named in `.config/nextest.toml`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use curvyo_sync_server::{Config, Log, Server};
use support::admin_cli::line;
use support::oidc_cloud::{PUBLIC, http};
use support::oidc_provider::{CLIENT_ID, CLIENT_SECRET};
use tokio::net::TcpListener;

/// A cookie of the form of a session token (43 characters); it names no session.
const COOKIE: &str = "__Host-curvyo-session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
/// More than the 1,024 the inbox holds.
const REQUESTS: usize = 1_300;

/// The accounts task waits ten seconds for a provider that never answers; 1,300 requests for
/// `/api/me` meanwhile: the first 1,024 wait their turn, the rest are 503 with `Retry-After: 1`
/// at once, and the route answers again when the task is free.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_full_accounts_inbox_answers_503_busy_and_recovers() {
    let hang = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", hang.local_addr().unwrap());
    // Accepts and says nothing: discovery waits for its own timeout.
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = hang.accept().await {
            held.push(stream);
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(dir.path().join("secret"), CLIENT_SECRET).unwrap();
    let config = dir.path().join("cloud.toml");
    std::fs::write(
        &config,
        format!(
            "public_url = \"{PUBLIC}\"\n[[oidc]]\nid = \"kc\"\nname = \"Test kc\"\nissuer = \"{issuer}\"\nclient_id = \"{CLIENT_ID}\"\nclient_secret_file = \"{}\"\n",
            dir.path().join("secret").display()
        ),
    )
    .unwrap();
    let config = Config::from_args_and_env(
        [
            "--config".to_owned(),
            config.display().to_string(),
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            data.display().to_string(),
        ],
        |_| None,
    )
    .unwrap();
    let server = Server::start(&config, Log::new(std::io::sink()))
        .await
        .unwrap();
    let addr = server.local_addr();

    // Turning login on reads the provider: the accounts task is busy for its ten seconds.
    let began = Instant::now();
    let turning_on = {
        let data = data.clone();
        tokio::spawn(async move {
            line(
                &data,
                r#"{"command":"settings-set","key":"login","value":"optional"}"#,
            )
            .await
        })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut requests = Vec::new();
    for _ in 0..REQUESTS {
        requests.push(tokio::spawn(async move {
            http(addr, "GET", "/api/me", &[("Cookie", COOKIE)], "").await
        }));
    }
    let (mut waited, mut busy) = (0, 0);
    for pending in requests {
        let reply = pending.await.unwrap();
        match reply.status {
            200 => waited += 1,
            503 => {
                busy += 1;
                assert_eq!(reply.header("retry-after"), Some("1"));
                assert_eq!(reply.json(), serde_json::json!({"error": "busy"}));
                assert_eq!(reply.header("cache-control"), Some("no-store"));
            }
            other => panic!("status {other}: {}", reply.body),
        }
    }
    assert!(busy >= 100, "{busy} of {REQUESTS} answered 503");
    assert!(waited >= 1_000, "{waited} waited for their turn");
    assert_eq!(waited + busy, REQUESTS);
    let answer = turning_on.await.unwrap();
    assert!(answer.contains(r#""login":"optional""#), "{answer}");
    assert!(
        began.elapsed() >= Duration::from_secs(9),
        "{:?}",
        began.elapsed()
    );
    let free = http(addr, "GET", "/api/me", &[("Cookie", COOKIE)], "").await;
    assert_eq!(free.status, 200, "the route answers again");
    server.shutdown().await.unwrap();
}
