//! Slice a3, N2 (criteria 5 and 130): the cloud announces itself through Avahi only with a
//! `public_url`, at the public URL's port, with exactly the four TXT records; without D-Bus or
//! Avahi one `advertise-unavailable` line and the server runs on. A real `dbus-daemon` on a
//! private socket carries a fake Avahi; no real Avahi runs.

#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(target_os = "linux")]

#[path = "support/dbus_bus.rs"]
mod dbus_bus;
mod support;

use std::path::Path;
use std::time::Duration;

use curvyo_sync_server::{Bus, Config, Log, Server};
use dbus_bus::{FakeAvahi, PrivateBus};
use support::Captured;

async fn start(data: &Path, bus: Bus, settings: &[(&str, &str)], log: &Captured) -> Server {
    let settings: Vec<(String, String)> = settings
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let config = Config::from_args_and_env(
        [
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            data.to_str().unwrap().to_owned(),
        ],
        move |key| {
            settings
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        },
    )
    .unwrap();
    Server::start_on(&config, Log::new(log.clone()), bus)
        .await
        .unwrap()
}

fn log_text(log: &Captured) -> String {
    String::from_utf8(log.bytes()).unwrap()
}

/// Waits (off the async threads) until the fake saw a call starting with `prefix`.
async fn wait_for(fake: &std::sync::Arc<FakeAvahi>, prefix: &'static str) -> Vec<String> {
    let fake = std::sync::Arc::clone(fake);
    tokio::task::spawn_blocking(move || fake.wait_for(prefix))
        .await
        .unwrap()
}

/// With a public URL: one service of type `_curvyo-cloud._tcp` at the public URL's port, the four
/// TXT records in order and nothing else; freed before shutdown returns.
#[tokio::test(flavor = "multi_thread")]
async fn a_public_url_is_announced_with_exactly_four_records() {
    let bus = PrivateBus::start();
    let fake = std::sync::Arc::new(FakeAvahi::start(&bus));
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan:8443"),
            ("CURVYO_SYNC_NAME", "Workshop"),
        ],
        &log,
    )
    .await;
    let calls = wait_for(&fake, "Commit").await;
    let adds: Vec<_> = calls
        .iter()
        .filter(|c| c.starts_with("AddService"))
        .collect();
    assert_eq!(
        adds,
        [
            "AddService Workshop|_curvyo-cloud._tcp|8443|txtvers=1,proto=6,name=Workshop,url=https://cloud.lan:8443"
        ]
    );
    let text = log_text(&log);
    assert!(
        text.contains(
            "discovery: announcing _curvyo-cloud._tcp as \\\"Workshop\\\" at https://cloud.lan:8443 \
             (port 8443)"
        ),
        "{text}"
    );
    server.shutdown().await.unwrap();
    assert_eq!(fake.calls().last().unwrap(), "Free");
    assert!(!log_text(&log).contains("advertise-unavailable"));
}

/// The port is the public URL's (443 when it names none), never the server's own, and the name
/// defaults to the URL's host, never the machine's.
#[tokio::test(flavor = "multi_thread")]
async fn the_port_is_the_public_urls_and_the_name_its_host() {
    let bus = PrivateBus::start();
    let fake = std::sync::Arc::new(FakeAvahi::start(&bus));
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan")],
        &log,
    )
    .await;
    let calls = wait_for(&fake, "Commit").await;
    let add = calls.iter().find(|c| c.starts_with("AddService")).unwrap();
    assert_eq!(
        add,
        "AddService cloud.lan|_curvyo-cloud._tcp|443|txtvers=1,proto=6,name=cloud.lan,url=https://cloud.lan"
    );
    assert_ne!(server.local_addr().port(), 443);
    assert!(!add.contains(&server.local_addr().port().to_string()));
    server.shutdown().await.unwrap();
}

/// A long name is cut to what a TXT string and a DNS label allow; the instance label is at most 63
/// bytes and the `name` record at most 255 with its key.
#[tokio::test(flavor = "multi_thread")]
async fn a_long_name_is_capped() {
    let bus = PrivateBus::start();
    let fake = std::sync::Arc::new(FakeAvahi::start(&bus));
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    // 64 characters of two bytes each is 128 bytes: over a label, under a TXT string.
    let name = "é".repeat(64);
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan"),
            ("CURVYO_SYNC_NAME", name.as_str()),
        ],
        &log,
    )
    .await;
    let calls = wait_for(&fake, "Commit").await;
    let add = calls.iter().find(|c| c.starts_with("AddService")).unwrap();
    let (label, rest) = add["AddService ".len()..].split_once('|').unwrap();
    assert!(label.len() <= 63, "{} bytes", label.len());
    assert!(name.starts_with(label));
    let txt_name = rest.split(',').find(|t| t.starts_with("name=")).unwrap();
    assert_eq!(txt_name, format!("name={name}"));
    server.shutdown().await.unwrap();
}

/// No public URL: nothing is announced and the fake sees no call at all, not even the plain port.
#[tokio::test(flavor = "multi_thread")]
async fn without_a_public_url_nothing_is_announced() {
    let bus = PrivateBus::start();
    let fake = FakeAvahi::start(&bus);
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(dir.path(), Bus::Address(bus.address.clone()), &[], &log).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(log_text(&log).contains("No public URL set: login and discovery are off."));
    server.shutdown().await.unwrap();
}

/// `discovery = false` announces nothing even with a public URL, and the start line says so.
#[tokio::test(flavor = "multi_thread")]
async fn discovery_off_announces_nothing() {
    let bus = PrivateBus::start();
    let fake = FakeAvahi::start(&bus);
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
        &log,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(log_text(&log).contains("discovery off: this cloud is not announced"));
    server.shutdown().await.unwrap();
}

/// A loopback `http://` public URL announces nothing (a loopback address is useless to another
/// machine), and the start line says why.
#[tokio::test(flavor = "multi_thread")]
async fn a_loopback_public_url_announces_nothing() {
    let bus = PrivateBus::start();
    let fake = FakeAvahi::start(&bus);
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[("CURVYO_SYNC_PUBLIC_URL", "http://localhost:8787")],
        &log,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(log_text(&log).contains("public URL is this computer only: nothing is announced"));
    server.shutdown().await.unwrap();
}

/// No Avahi on the bus: one `advertise-unavailable` line, never the daemon started, no retry, and
/// the server keeps serving.
#[tokio::test(flavor = "multi_thread")]
async fn no_avahi_is_one_line_and_the_server_runs_on() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address(bus.address.clone()),
        &[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan")],
        &log,
    )
    .await;
    let until = std::time::Instant::now() + Duration::from_secs(15);
    while !log_text(&log).contains("advertise-unavailable") {
        assert!(std::time::Instant::now() < until, "no line");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let text = log_text(&log);
    assert_eq!(text.matches("advertise-unavailable").count(), 1, "{text}");
    assert!(
        text.contains("event=advertise-unavailable msg=\"Avahi is not running\""),
        "{text}"
    );
    assert!(!bus.activated.exists(), "the bus was asked to start Avahi");
    let (status, _) = support::http_get(server.local_addr(), "/healthz").await;
    assert_eq!(status, 200);
    server.shutdown().await.unwrap();

    // No bus at all.
    let dir = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start(
        dir.path(),
        Bus::Address("unix:path=/nonexistent/bus".into()),
        &[("CURVYO_SYNC_PUBLIC_URL", "https://cloud.lan")],
        &log,
    )
    .await;
    let until = std::time::Instant::now() + Duration::from_secs(15);
    while !log_text(&log).contains("event=advertise-unavailable msg=\"no D-Bus") {
        assert!(std::time::Instant::now() < until, "{}", log_text(&log));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    server.shutdown().await.unwrap();
}
