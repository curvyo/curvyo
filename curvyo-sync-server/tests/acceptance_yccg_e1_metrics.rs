//! yccg-cloud criterion 98 (plan E1.3, adrs.md §e.3): the metrics endpoint is off by default, on
//! its own listener behind a bearer token, answers the seven families with fixed label words, and
//! counts one rate refusal, one full room and one failed sign-in each by one. In process, with
//! the `OpenID` test provider of these tests.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::Duration;

use curvyo_account_core::{Bytes, InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_document_core::Document;
use curvyo_sync_core::{
    ClientFrame, NackReason, PROTOCOL_VERSION, RecordKind, RefusalReason, RelayFrame, RoomId,
    SessionEvent,
};
use futures_util::{SinkExt, StreamExt};
use support::oidc_cloud::{Cloud, Entry, http};
use support::oidc_provider::{Provider, Who};
use support::{Device, run_until};
use tokio_tungstenite::tungstenite::Message;

const ROOM: RoomId = RoomId([0x98; 16]);
const TOKEN: &str = "scrape-token-e1m3-0123456789";
const NAME: &str = "MetricsMarkerName-e1m3";

async fn scrape(addr: SocketAddr, token: Option<&str>) -> (u16, String) {
    let bearer = token.map(|t| format!("Bearer {t}"));
    let headers: Vec<(&str, &str)> = bearer
        .as_deref()
        .map(|b| vec![("Authorization", b)])
        .unwrap_or_default();
    let reply = http(addr, "GET", "/metrics", &headers, "").await;
    (reply.status, reply.body)
}

/// The value of the sample `series` (name and labels exactly).
fn sample(text: &str, series: &str) -> u64 {
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{series} ")))
        .unwrap_or_else(|| panic!("no {series} in\n{text}"))
        .parse()
        .unwrap()
}

async fn cloud(metrics: Option<&str>) -> (Provider, Cloud, tempfile::TempDir) {
    let provider = Provider::start().await;
    provider.script(|s| s.who = Who::new("metrics-sub", NAME));
    let files = tempfile::tempdir().unwrap();
    let token = files.path().join("token");
    std::fs::write(&token, format!("{TOKEN}\n")).unwrap();
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(0),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(0),
        )
        .unwrap()
        .with(SettingKey::RoomQuota, Some(Bytes(1_000_000)))
        .unwrap();
    let mut config = String::from(
        "public_url = \"https://cloud.test\"\ntrusted_proxies = [\"127.0.0.1/32\"]\ndiscovery = false\n[limits]\nunauthenticated_per_source = 2\n",
    );
    if let Some(listen) = metrics {
        let _ = write!(
            config,
            "[metrics]\nlisten = \"{listen}\"\ntoken_file = \"{}\"\n",
            token.display()
        );
    }
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], &config, settings).await;
    (provider, cloud, files)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e1_98_metrics_are_off_by_default() {
    let (_provider, mut cloud, _files) = cloud(None).await;
    assert_eq!(cloud.server.as_ref().unwrap().metrics_addr(), None);
    // The relay port does not answer it either.
    let reply = http(cloud.addr, "GET", "/metrics", &[], "").await;
    assert_ne!(reply.status, 200);
    cloud.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e1_98_the_token_the_seven_families_and_one_count_per_cause() {
    let (_provider, mut cloud, _files) = cloud(Some("127.0.0.1:0")).await;
    let at = cloud.server.as_ref().unwrap().metrics_addr().unwrap();
    assert_ne!(at.port(), cloud.addr.port());
    assert!(
        cloud
            .log_text()
            .contains(&format!("event=metrics address={at} "))
    );

    for token in [
        None,
        Some("wrong-token-e1m3-0123456789"),
        Some(&TOKEN[..10]),
    ] {
        let (status, body) = scrape(at, token).await;
        assert_eq!(status, 401, "{token:?}");
        assert!(body.is_empty(), "{body}");
    }
    let (status, before) = scrape(at, Some(TOKEN)).await;
    assert_eq!(status, 200);
    let families: Vec<&str> = before
        .lines()
        .filter_map(|l| l.strip_prefix("# TYPE "))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        families,
        [
            "curvyo_connections",
            "curvyo_rooms",
            "curvyo_stored_bytes",
            "curvyo_refusals_total",
            "curvyo_nacks_total",
            "curvyo_logins_total",
            "curvyo_build_info"
        ]
    );

    // One sign-in, then one failed callback.
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let failed = browser
        .send("GET", "/api/oidc/callback?state=x&code=y", &[], "")
        .await;
    assert!(failed.status >= 300);

    // One full room: a device's second large record does not fit the 1 MB quota.
    let url = format!("ws://{}/", cloud.addr);
    let mut device = Device::share(1, &url, ROOM, Document::new(100));
    assert!(
        run_until(&mut [&mut device], Duration::from_secs(10), |d| d[0]
            .is_online())
        .await
        .is_some()
    );
    device
        .session
        .push(RecordKind::Asset, vec![7; 600_000])
        .unwrap();
    device
        .session
        .push(RecordKind::Asset, vec![8; 600_000])
        .unwrap();
    assert!(
        run_until(&mut [&mut device], Duration::from_secs(10), |d| {
            d[0].events.iter().any(|e| {
                matches!(
                    e,
                    SessionEvent::NotStored {
                        reason: NackReason::Full,
                        ..
                    }
                )
            })
        })
        .await
        .is_some()
    );

    // One rate refusal: a third unadmitted connection from one address (the limit is 2).
    let (first, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    let (second, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    let (mut third, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    third
        .send(Message::Binary(
            ClientFrame::Hello {
                protocol: PROTOCOL_VERSION,
                room: RoomId([0x10; 16]),
                since_seq: 0,
                identity: support::identity(8).identity().member,
            }
            .encode()
            .into(),
        ))
        .await
        .unwrap();
    let refused = tokio::time::timeout(Duration::from_secs(5), third.next())
        .await
        .unwrap();
    let Some(Ok(Message::Binary(bytes))) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        RelayFrame::decode(&bytes).unwrap(),
        RelayFrame::Refused {
            reason: RefusalReason::Rate
        }
    );

    let (_, after) = scrape(at, Some(TOKEN)).await;
    let rose = |series: &str| sample(&after, series) - sample(&before, series);
    assert_eq!(rose("curvyo_refusals_total{reason=\"rate\"}"), 1);
    assert_eq!(rose("curvyo_nacks_total{reason=\"full\"}"), 1);
    assert_eq!(rose("curvyo_logins_total{result=\"ok\"}"), 1);
    assert_eq!(rose("curvyo_logins_total{result=\"refused\"}"), 1);
    assert_eq!(sample(&after, "curvyo_rooms"), 1);
    assert!(sample(&after, "curvyo_stored_bytes") >= 600_000);
    assert!(sample(&after, "curvyo_connections{kind=\"room\"}") >= 3);
    assert_eq!(
        sample(
            &after,
            &format!(
                "curvyo_build_info{{version=\"{}\"}}",
                env!("CARGO_PKG_VERSION")
            )
        ),
        1
    );
    let room_hex = hex(&ROOM.0);
    for needle in [NAME, "metrics-sub", &room_hex[..8], "127.0.0.1", TOKEN] {
        assert!(!after.contains(needle), "{needle} in\n{after}");
    }
    drop((first, second, third));
    cloud.stop().await;
}

/// Criterion 98 (iv) and 129: a non-loopback `metrics.listen` is used as it is, without a warning.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e1_98_an_explicit_wildcard_address_starts_without_a_warning() {
    let (_provider, mut cloud, _files) = cloud(Some("0.0.0.0:0")).await;
    let at = cloud.server.as_ref().unwrap().metrics_addr().unwrap();
    assert!(at.ip().is_unspecified(), "{at}");
    let log = cloud.log_text();
    assert!(
        !log.lines()
            .any(|l| l.contains("event=metrics") && !l.contains("level=info")),
        "{log}"
    );
    assert!(
        !log.lines()
            .any(|l| l.contains("level=warn") || l.contains("level=error")),
        "{log}"
    );
    let local: SocketAddr = format!("127.0.0.1:{}", at.port()).parse().unwrap();
    assert_eq!(scrape(local, Some(TOKEN)).await.0, 200);
    cloud.stop().await;
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
