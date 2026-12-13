//! The room quota over real sockets (plan task Q2, criterion 11): a quota read from
//! `accounts/accounts.json` is in force at start and survives a restart; with no file the
//! default is in force and start writes nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use curvyo_account_core::{Bytes, InstanceSettings, SettingKey};
use curvyo_document_core::Document;
use curvyo_sync_core::{NackReason, RecordKind, RoomId, SessionEvent};
use curvyo_sync_server::{ACCOUNTS_DIR, save_settings};
use support::{Captured, Device, run_until, start};

const ROOM: RoomId = RoomId([0x91; 16]);
const ONE_MB: u64 = 1_000_000;

fn full(device: &Device) -> usize {
    device
        .events
        .iter()
        .filter(|e| {
            matches!(
                e,
                SessionEvent::NotStored {
                    reason: NackReason::Full,
                    ..
                }
            )
        })
        .count()
}

async fn online(device: &mut Device) {
    assert!(
        run_until(&mut [device], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
}

/// A push of 600,000 bytes lands under a 1,000,000 byte quota, the next one is refused `full`
/// and not stored; after a restart on the same directory the quota is still in force; raising
/// it in the file and restarting lets the refused push land.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quota_from_the_file_is_in_force_and_survives_a_restart() {
    let data = tempfile::tempdir().unwrap();
    let settings = InstanceSettings::default()
        .with(SettingKey::RoomQuota, Some(Bytes(ONE_MB)))
        .unwrap();
    save_settings(data.path(), &settings).unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let addr = server.local_addr();
    let url = format!("ws://{addr}/");
    let mut a = Device::share(1, &url, ROOM, Document::new(100));
    online(&mut a).await;
    a.session.push(RecordKind::Asset, vec![7; 600_000]).unwrap();
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| {
            d[0].events
                .iter()
                .any(|e| matches!(e, SessionEvent::Acked { .. }))
        })
        .await
        .is_some()
    );
    a.session.push(RecordKind::Asset, vec![8; 600_000]).unwrap();
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| full(d[0]) > 0)
            .await
            .is_some(),
        "the second push does not fit"
    );
    server.shutdown().await.unwrap();
    let text = String::from_utf8(log.bytes()).unwrap();
    assert!(
        text.contains("room quota 1000000 bytes, total quota off"),
        "{text}"
    );

    // The same quota after a restart: the refused push is still refused.
    let server = start(addr, data.path(), &log).await;
    // The held push is not sent again at once: the device is told the quota instead.
    let usage = |d: &Device| {
        d.events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    SessionEvent::Usage {
                        quota: 1_000_000,
                        ..
                    }
                )
            })
            .count()
    };
    let seen = usage(&a);
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(15), |d| {
            d[0].is_online() && usage(d[0]) > seen
        })
        .await
        .is_some(),
        "the quota is in force again after the restart"
    );
    server.shutdown().await.unwrap();

    // The admin raises it; the push lands once the server has read the file.
    let raised = settings
        .with(SettingKey::RoomQuota, Some(Bytes(5 * ONE_MB)))
        .unwrap();
    save_settings(data.path(), &raised).unwrap();
    let server = start(addr, data.path(), &log).await;
    let acked = |d: &Device| {
        d.events
            .iter()
            .filter(|e| matches!(e, SessionEvent::Acked { .. }))
            .count()
    };
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(15), |d| acked(d[0]) >= 2)
            .await
            .is_some(),
        "the refused push lands under the raised quota, without re-pairing"
    );
    server.shutdown().await.unwrap();
}

/// No file: the default quota of 2 GB is in force and the start creates no `accounts`
/// directory (the file is created at the first settings change).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_file_the_default_applies_and_nothing_is_written() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    server.shutdown().await.unwrap();
    let text = String::from_utf8(log.bytes()).unwrap();
    assert!(
        text.contains("room quota 2000000000 bytes, total quota off"),
        "{text}"
    );
    assert!(!data.path().join(ACCOUNTS_DIR).exists());
}
