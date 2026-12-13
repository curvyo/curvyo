//! The proxy harness (`specs/yccg-cloud` W5, ADR 49wc decision 8, criteria 2 and 109). In the
//! gate it runs against a stand-in proxy in front of an in-process server; against a real proxy
//! (nginx, traefik, Caddy, the Kubernetes example) it runs in the nightly workflow
//! `proxy-examples.yml`, given `CURVYO_PROXY_ENTRIES` and `CURVYO_PROXY_HOST`; without them the
//! `real_proxy_` tests have nothing to run and return.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "proxy/mod.rs"]
mod proxy;

use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::time::Duration;

use curvyo_sync_core::RoomId;
use curvyo_sync_server::{Config, Log, Server};
use proxy::{Entry, LARGEST_RECORD};

/// The 10-minute session of criterion 2 behind a real proxy.
const IDLE_SESSION: Duration = Duration::from_secs(10 * 60);

async fn start(data: &Path, settings: &[(&str, &str)]) -> Server {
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
    Server::start(&config, Log::new(std::io::sink()))
        .await
        .unwrap()
}

/// Two entries through the stand-in proxy, from `127.0.0.2` and `127.0.0.3`.
fn through(proxy: SocketAddr) -> [Entry; 2] {
    ["127.0.0.2", "127.0.0.3"].map(|source| Entry {
        connect: proxy,
        bind: Some(source.parse::<IpAddr>().unwrap()),
        host: "cloud.test".to_owned(),
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_web_app_loads_through_the_stand_in_with_its_headers() {
    let top = tempfile::tempdir().unwrap();
    let web = top.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html>").unwrap();
    let data = tempfile::tempdir().unwrap();
    let server = start(
        data.path(),
        &[
            ("CURVYO_SYNC_WEB", web.to_str().unwrap()),
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.test"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
            ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1/32"),
        ],
    )
    .await;
    let [entry, _] = through(proxy::stand_in(server.local_addr()).await);
    let (status, headers, body) = entry.get("/").await;
    assert_eq!(status, 200);
    assert_eq!(body, b"<!doctype html>");
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    assert!(header("content-security-policy").is_some_and(|v| v.contains("connect-src 'self'")));
    assert_eq!(
        header("strict-transport-security").as_deref(),
        Some("max-age=31536000")
    );
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_record_crosses_the_stand_in_to_a_second_connection() {
    let data = tempfile::tempdir().unwrap();
    let server = start(
        data.path(),
        &[("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.1/32")],
    )
    .await;
    let [first, second] = through(proxy::stand_in(server.local_addr()).await);
    proxy::relay_a_record(&first, &second, RoomId([0xa2; 16]), 4 << 20).await;
    server.shutdown().await.unwrap();
}

/// Criterion 109 through the stand-in: with the proxy listed, 16 idle sockets from one client
/// address fill only that address's budget; with no proxy listed every client is the proxy and
/// the second address is refused too.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_forwarded_address_tells_two_clients_apart_only_from_a_listed_proxy() {
    for (trusted, apart) in [("127.0.0.1/32", true), ("", false)] {
        let data = tempfile::tempdir().unwrap();
        let server = start(data.path(), &[("CURVYO_SYNC_TRUSTED_PROXIES", trusted)]).await;
        let [crowded, other] = through(proxy::stand_in(server.local_addr()).await);
        assert_eq!(
            proxy::sources_are_told_apart(&crowded, &other, 16).await,
            apart,
            "trusted_proxies = {trusted:?}"
        );
        server.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn real_proxy_loads_the_web_app_with_hsts() {
    let Some([entry, _]) = proxy::real_entries() else {
        return;
    };
    let (status, headers, _) = entry.get("/").await;
    assert_eq!(status, 200);
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    assert!(header("content-security-policy").is_some_and(|v| v.contains("connect-src 'self'")));
    assert_eq!(
        header("strict-transport-security").as_deref(),
        Some("max-age=31536000")
    );
    assert!(header("set-cookie").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn real_proxy_relays_a_message_just_under_the_limit() {
    let Some([first, second]) = proxy::real_entries() else {
        return;
    };
    proxy::relay_a_record(&first, &second, RoomId([0xa3; 16]), LARGEST_RECORD).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn real_proxy_keeps_an_idle_session_for_ten_minutes() {
    let Some([first, second]) = proxy::real_entries() else {
        return;
    };
    proxy::stay_online(&first, &second, RoomId([0xa4; 16]), IDLE_SESSION).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn real_proxy_forwards_the_client_address() {
    let Some([crowded, other]) = proxy::real_entries() else {
        return;
    };
    assert!(proxy::sources_are_told_apart(&crowded, &other, 16).await);
}
