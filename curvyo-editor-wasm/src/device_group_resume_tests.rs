//! c1 fix round 6 (UX pass 6, N26): a devices-list change written to the group's files but not
//! yet acknowledged by the room (a summary held by the 15 s window, a push without its `Ack`)
//! goes out after a reload; otherwise every later change of that device waits for it on every
//! other device, for good. And My devices never says "In sync" while a list change waits.

use curvyo_document_core::{ByteCount, UnixMillis, WorkspaceSummary};
use curvyo_sync_core::Millis;

use super::DeviceGroupGlue;
use super::tests::{Net, ROOM, SERVER, identity, seeds};
use crate::session::{DeviceFacts, OwnState, SyncSeeds};

const WS: [u8; 16] = [0x41; 16];
const OTHER: [u8; 16] = [0x42; 16];

fn summary(modified: i64, bytes: u64) -> WorkspaceSummary {
    WorkspaceSummary {
        modified: Some(UnixMillis::new(modified)),
        bytes: Some(ByteCount(bytes)),
        documents: Some(1),
    }
}

/// Two devices of one group, both online, the summary window quiet.
fn pair() -> (Net, usize, usize) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    net.run(500);
    net.devices[a].0.add_device(identity(2), "Laptop");
    net.run(200);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
    );
    net.run(1_000);
    net.devices[a].0.switch_workspace(WS, "Box job", true);
    net.devices[a].0.switch_workspace(OTHER, "Lid kit", true);
    net.run(20_000);
    (net, a, b)
}

/// The page's reload of `device`: the files it wrote last, a new session with a new Loro peer and
/// fresh seeds, the stored acknowledged version handed back as `useDevices` does.
fn reload(net: &mut Net, device: usize, peer: u64) {
    let glue = &mut net.devices[device].0;
    let files = glue.take_files_when(true).unwrap();
    let keys = glue
        .client
        .epoch_keys()
        .into_iter()
        .map(|(n, k)| (n, *k.as_bytes()))
        .collect();
    let keyring = curvyo_crypto_core::keyring::encode_log(&glue.client.keyring_entries()).unwrap();
    if let Some(connection) = net.devices[device].1.take() {
        let _ = net.relay.disconnect(connection);
    }
    let fresh = SyncSeeds {
        identity: seeds(1).identity,
        nonce: [u8::try_from(peer % 200).unwrap(); 32],
        entropy: [7; 32],
    };
    let mut resumed = DeviceGroupGlue::resume(
        SERVER,
        ROOM,
        &keyring,
        &files.list,
        &files.library,
        files.server_seq,
        keys,
        &fresh,
        peer,
        Millis(net.now),
    )
    .unwrap();
    resumed.set_acknowledged(&files.synced_version);
    net.devices[device].0 = resumed;
}

fn shown(net: &Net, device: usize, id: [u8; 16]) -> Option<WorkspaceSummary> {
    net.devices[device].0.list().summary(&id)
}

/// N26: a summary held by the window when the page reloads went into `devices.loro` but never
/// to the room. The resumed session counted it as sent, so its later changes, which build on
/// it, waited on every other device for good. Now the change goes out after the reload, and so
/// does everything after it.
#[test]
fn a_summary_held_at_a_reload_goes_out_and_later_changes_arrive() {
    let (mut net, a, b) = pair();
    let now = Millis(net.now);
    assert!(net.devices[a].0.write_summary(WS, &summary(1, 10), now));
    net.run(300);
    assert_eq!(
        shown(&net, b, WS),
        Some(summary(1, 10)),
        "the first one goes out at once"
    );
    assert!(
        net.devices[a]
            .0
            .write_summary(WS, &summary(2, 20), Millis(net.now))
    );
    net.run(300);
    assert_eq!(
        shown(&net, b, WS),
        Some(summary(1, 10)),
        "held by the window"
    );

    reload(&mut net, a, 21);
    net.run(1_000);
    assert!(net.devices[a].0.is_online());
    assert!(
        net.devices[a]
            .0
            .write_summary(OTHER, &summary(3, 30), Millis(net.now))
    );
    net.devices[a].0.set_own_label("Desktop 2");
    net.run(1_000);
    assert_eq!(
        shown(&net, b, WS),
        Some(summary(2, 20)),
        "the held summary arrived"
    );
    assert_eq!(
        shown(&net, b, OTHER),
        Some(summary(3, 30)),
        "the later change too"
    );
    assert_eq!(
        net.devices[b]
            .0
            .list()
            .label(&net.devices[a].0.me().0)
            .as_deref(),
        Some("Desktop 2")
    );
    assert!(net.devices[a].0.list_acked());
}

/// N26: a list change pushed and not yet acknowledged when the page reloads (the outbox is
/// memory only) goes out again from the stored acknowledged version.
#[test]
fn a_list_change_unanswered_at_a_reload_goes_out_again() {
    let (mut net, a, b) = pair();
    let connection = net.devices[a].1.take().unwrap();
    let _ = net.relay.disconnect(connection);
    net.devices[a].0.disconnected(Millis(net.now));
    net.devices[a].0.switch_workspace(WS, "Box job", false);
    reload(&mut net, a, 22);
    net.run(1_000);
    net.devices[a].0.switch_workspace(OTHER, "Lid kit 2", true);
    net.run(1_000);
    let names: Vec<_> = net.devices[b]
        .0
        .list()
        .workspaces()
        .into_iter()
        .map(|w| (w.name, w.on))
        .collect();
    assert!(names.contains(&("Box job".to_owned(), false)), "{names:?}");
    assert!(names.contains(&("Lid kit 2".to_owned(), true)), "{names:?}");
}

/// N26: My devices' own line says what the group room still waits for: a list change not yet
/// acknowledged is "Syncing" while online and "Offline, 1 change waiting" while not, never
/// "In sync".
#[test]
fn the_own_line_is_not_in_sync_while_a_list_change_waits() {
    let (mut net, a, _b) = pair();
    let facts = [DeviceFacts {
        id: crate::session::hex(&WS),
        name: "Box job".to_owned(),
        state: OwnState::InSync,
        ..DeviceFacts::default()
    }];
    let own = |net: &Net| -> String {
        let view: serde_json::Value =
            serde_json::from_str(&net.devices[a].0.view_json(0, &facts)).unwrap();
        view["rows"][0]["seen"].as_str().unwrap().to_owned()
    };
    assert_eq!(own(&net), "In sync");
    let connection = net.devices[a].1.take().unwrap();
    let _ = net.relay.disconnect(connection);
    net.devices[a].0.disconnected(Millis(net.now));
    net.devices[a].0.switch_workspace(WS, "Box job 2", true);
    assert_eq!(own(&net), "Offline, 1 change waiting");
    net.devices[a].0.online = true;
    assert_eq!(own(&net), "Syncing 0 of 1 documents");
}
