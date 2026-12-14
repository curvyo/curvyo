//! Cloud b1 review M3: a server process started with login off and a reachable provider turns
//! login on at once and names no provider as unreachable.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use support::oidc_cloud::PUBLIC;
use support::oidc_provider::{CLIENT_ID, CLIENT_SECRET, Provider};

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-sync-server");

/// The first `admin settings set login optional` after a start with login off reads the provider
/// within a second and says nothing about it being unreachable.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn turning_login_on_after_a_start_with_login_off_reads_the_provider_at_once() {
    let provider = Provider::start().await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::write(dir.path().join("secret"), CLIENT_SECRET).unwrap();
    let config = dir.path().join("cloud.toml");
    std::fs::write(
        &config,
        format!(
            "public_url = \"{PUBLIC}\"\n[[oidc]]\nid = \"kc\"\nname = \"Test kc\"\nissuer = \"{}\"\nclient_id = \"{CLIENT_ID}\"\nclient_secret_file = \"{}\"\n",
            provider.issuer(),
            dir.path().join("secret").display()
        ),
    )
    .unwrap();
    let mut server = Command::new(BIN)
        .arg("--config")
        .arg(&config)
        .args(["--listen", "127.0.0.1:0", "--data"])
        .arg(&data)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = server.stdout.take().unwrap();
    let text = tokio::task::spawn_blocking(move || {
        let mut lines = BufReader::new(stdout).lines();
        let mut seen = String::new();
        // The start prints `listening on` first; the settings line follows.
        for line in lines.by_ref() {
            let line = line.unwrap();
            seen.push_str(&line);
            seen.push('\n');
            if line.contains("login off") {
                break;
            }
        }
        // Keep draining so the server never blocks on a full pipe.
        std::thread::spawn(move || lines.for_each(drop));
        seen
    })
    .await
    .unwrap();
    assert!(text.contains("login off"), "{text}");
    let began = Instant::now();
    let out = tokio::task::spawn_blocking(move || {
        Command::new(BIN)
            .args(["admin", "settings", "set", "login", "optional", "--data"])
            .arg(&data)
            .output()
            .unwrap()
    })
    .await
    .unwrap();
    let took = began.elapsed();
    let _ = server.kill();
    let _ = server.wait();
    let reply = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{reply}");
    assert!(took < Duration::from_secs(2), "{took:?}: {reply}");
    assert!(!reply.contains("cannot be reached"), "{reply}");
}
