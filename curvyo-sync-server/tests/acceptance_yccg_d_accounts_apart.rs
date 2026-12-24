//! yccg-cloud criterion 91 (plan D2c.7): two makers with their own accounts on one cloud see and
//! reach nothing of each other's connector. In process: a real server on a loopback port with the
//! `OpenID` test provider of these tests; the connectors and apps are raw protocol 6 connections
//! (`support/raw_room.rs`), which say exactly what a connector and an app send.
//!
//! Checked: the other account's devices are not admitted to a connector's machine room; a channel
//! to the other account's connector is answered exactly as one to a member that never connected
//! and reaches nothing; each connector is told only its own owner's name; each account counts only
//! its own room; the own app's channel does reach its connector (the control).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{
    ChannelReason, ClientFrame, LinkKind, LinkOutcome, RefusalReason, RelayFrame, RoomId,
};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};

const ROOM_A: RoomId = RoomId([0xa1; 16]);
const ROOM_B: RoomId = RoomId([0xb1; 16]);

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

/// A connector's room for `browser`'s account: the connector founds the room with itself and the
/// app as admins, links it as `machine` and sends `Serving`. Returns the connector's connection
/// and the `Owner` names it was sent.
async fn connector_room(
    url: &str,
    browser: &mut Browser,
    connector: &IdentityKeys,
    app: &IdentityKeys,
    room: RoomId,
) -> (Raw, Vec<String>) {
    let (first, account) = ticket(browser).await;
    let mut raw = Raw::create(url, Some(first), connector, &[app], room).await;
    assert!(raw.admitted().await, "the connector enters its new room");
    raw.link(connector, room, account, LinkKind::Machine).await;
    let done = raw
        .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
        .await;
    assert!(
        matches!(
            done,
            Some(RelayFrame::LinkDone {
                outcome: LinkOutcome::Done
            })
        ),
        "{done:?}"
    );
    raw.send(&ClientFrame::Serving).await;
    let names = owner_names(&mut raw).await;
    (raw, names)
}

/// The `Owner` names a connection was sent, up to its next `Pong`.
async fn owner_names(raw: &mut Raw) -> Vec<String> {
    raw.send(&ClientFrame::Ping).await;
    let mut names = Vec::new();
    while let Some(frame) = raw.next().await {
        match frame {
            RelayFrame::Owner { name } => names.push(name),
            RelayFrame::Pong => break,
            _ => {}
        }
    }
    names
}

/// Opens channel `channel` to `target` and returns how the relay answers it before the next `Pong`
/// (`None`: the channel was not ended, so it went somewhere).
async fn open_channel(raw: &mut Raw, channel: u32, target: &IdentityKeys) -> Option<ChannelReason> {
    raw.send(&ClientFrame::ChannelOpen {
        channel,
        target: target.identity().member,
        handshake: vec![0x01, 0x02, 0x03],
    })
    .await;
    raw.send(&ClientFrame::Ping).await;
    let mut reason = None;
    while let Some(frame) = raw.next().await {
        match frame {
            RelayFrame::ChannelEnded {
                channel: c,
                reason: r,
            } if c == channel => reason = Some(r),
            RelayFrame::Pong => break,
            _ => {}
        }
    }
    reason
}

/// Whether `raw` was offered a channel before the answer to a `Ping`.
async fn was_offered_a_channel(raw: &mut Raw) -> bool {
    raw.send(&ClientFrame::Ping).await;
    let mut offered = false;
    while let Some(frame) = raw.next().await {
        match frame {
            RelayFrame::ChannelIncoming { .. } => offered = true,
            RelayFrame::Pong => break,
            _ => {}
        }
    }
    offered
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cloud_91_two_accounts_see_and_reach_nothing_of_each_others_connector() {
    let provider = Provider::start().await;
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
        .unwrap();
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], "", settings).await;
    let url = format!("ws://{}/", cloud.addr);

    let (connector_a, app_a) = (identity(31), identity(32));
    let (connector_b, app_b) = (identity(41), identity(42));
    let never = identity(77);

    let mut alice = signin_as(&cloud, &provider, "alice-sub", "Alice Maker").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "Bob Maker").await;
    let (mut k_a, names_a) = connector_room(&url, &mut alice, &connector_a, &app_a, ROOM_A).await;
    let (mut k_b, names_b) = connector_room(&url, &mut bob, &connector_b, &app_b, ROOM_B).await;

    // Each connector is told its own owner's name only.
    assert!(
        !names_a.is_empty() && names_a.iter().all(|n| n.contains("Alice")),
        "connector A: {names_a:?}"
    );
    assert!(
        !names_b.is_empty() && names_b.iter().all(|n| n.contains("Bob")),
        "connector B: {names_b:?}"
    );

    // Neither Bob's app nor Bob's connector, with Bob's ticket, enters Alice's connector room:
    // anything but a keyring entry is refused exactly as in a room that does not exist.
    let mut answers = Vec::new();
    for (who, room) in [
        (&app_b, ROOM_A),
        (&connector_b, ROOM_A),
        (&app_b, RoomId([0xc1; 16])),
    ] {
        let (bob_ticket, _) = ticket(&mut bob).await;
        let mut intruder = Raw::open(&url, Some(bob_ticket), who, room).await;
        intruder.send(&ClientFrame::Ping).await;
        answers.push(intruder.next().await);
    }
    assert_eq!(
        answers[0],
        Some(RelayFrame::Refused {
            reason: RefusalReason::NotAMember
        })
    );
    assert_eq!(answers[0], answers[1]);
    assert_eq!(
        answers[0], answers[2],
        "a machine room is told from no room"
    );

    // From his own room, Bob's app opens a channel to Alice's connector: the answer is exactly the
    // answer for a member that never connected, and Alice's connector is offered nothing.
    let (bob_ticket, _) = ticket(&mut bob).await;
    let mut bob_app = Raw::open(&url, Some(bob_ticket), &app_b, ROOM_B).await;
    assert!(bob_app.admitted().await);
    let to_alice = open_channel(&mut bob_app, 1, &connector_a).await;
    let to_never = open_channel(&mut bob_app, 2, &never).await;
    assert_eq!(to_alice, Some(ChannelReason::Offline));
    assert_eq!(to_alice, to_never, "the answers tell the two apart");
    assert!(!was_offered_a_channel(&mut k_a).await);

    // The control: Alice's own app reaches her connector, and Bob's connector stays untouched.
    let (alice_ticket, _) = ticket(&mut alice).await;
    let mut alice_app = Raw::open(&url, Some(alice_ticket), &app_a, ROOM_A).await;
    assert!(alice_app.admitted().await);
    assert_eq!(open_channel(&mut alice_app, 1, &connector_a).await, None);
    assert!(was_offered_a_channel(&mut k_a).await);
    assert!(!was_offered_a_channel(&mut k_b).await);

    // Each account counts its own room only.
    for browser in [&mut alice, &mut bob] {
        let reply = browser.send("GET", "/api/account", &[], "").await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert_eq!(reply.json()["rooms"], 1, "{}", reply.body);
    }
}
