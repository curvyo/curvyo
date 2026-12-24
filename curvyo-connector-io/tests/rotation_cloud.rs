//! `specs/yccg-cloud` stage d2c, Rotate credentials' cloud half switched over (plan D2c.5;
//! criterion 80 v, adrs.md §d.2.9): after a LAN rotation the owner's app moves the machine room
//! to the identity in `cloud/next-identity.key` and removes the old one; the relay refuses the
//! old identity, the link dials as the next one, and its first admission makes
//! `next-identity.key` the `identity.key` (a restart dials as it).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::cloud_bench::{Bench, K, OWNER};
use common::cloud_relay::{App, connector_online_member, connector_refusal, identity};
use curvyo_connector_core::{Message, Role};
use curvyo_connector_io::cloud::files;
use curvyo_crypto_core::Identity;
use curvyo_sync_core::RefusalReason;

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The switch-over is done: the next identity online, `identity.key` is it, the old identity
/// refused, and the owner's app reaches the connector under the new identity as an owner.
fn assert_switched(bench: &Bench, next: Identity) {
    let state = bench.state_dir();
    connector_online_member(&bench.cloud, next.member);
    wait_until("next-identity.key is still there", || {
        !state.join("cloud/next-identity.key").exists()
    });
    let (_, keys) = files::load(&state).unwrap().unwrap();
    assert_eq!(keys.identity(), next, "identity.key is the next identity");
    assert_eq!(
        connector_refusal(&bench.cloud, &identity(K)),
        Some(RefusalReason::Removed),
        "the old identity is refused"
    );
    assert!(!bench.cloud.online(identity(K).identity().member));
    let mut app = App::enter_identity(&bench.cloud, identity(OWNER), next).expect("admitted");
    app.open("Marc's browser");
    let welcome = app.wait_for("Welcome", |m| matches!(m, Message::Welcome { .. }));
    assert!(
        matches!(&welcome, Message::Welcome { cloud: Some(c), .. } if c.rotation_next.is_none()),
        "no rotation waits any more: {welcome:?}"
    );
    let told = app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    assert!(
        matches!(
            told,
            Message::Authenticated {
                role: Role::Owner,
                ..
            }
        ),
        "{told:?}"
    );
}

/// Criterion 80 (v), cloud: the old cloud identity is refused by the relay, the link dials as the
/// next identity within 60 s, `next-identity.key` replaced `identity.key` at that admission, the
/// owner's app reaches the connector under its new identity as an owner, and a restart of the
/// connector dials as it.
#[test]
fn cloud_80_the_next_identity_takes_over_and_the_old_one_is_refused() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let next = bench.rotate();
    bench.move_room(next);
    assert_switched(&bench, next);
    let log = bench.file("admin.log");
    let pending = log
        .find("\tcloud\t\trotation-pending\t")
        .unwrap_or_else(|| panic!("{log}"));
    assert!(
        log[pending..].contains("\tcloud\t\tlinked\t"),
        "linked again after the switch-over: {log}"
    );
    let bench = bench.restart();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!bench.cloud.online(identity(K).identity().member));
    connector_online_member(&bench.cloud, next.member);
}

/// Criterion 80 (v): a connector restarted while the rotation waits keeps the next identity, names
/// it in the channel's `Welcome`, and takes it over once the owner's app moves the room.
#[test]
fn cloud_80_a_restart_while_the_rotation_waits_keeps_the_next_identity() {
    let mut bench = Bench::new(false);
    bench.owner_channel();
    let next = bench.rotate();
    let mut bench = bench.restart();
    connector_online_member(&bench.cloud, identity(K).identity().member);
    bench.move_room(next);
    assert_switched(&bench, next);
}
