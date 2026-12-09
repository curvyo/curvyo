//! Criterion 126 (R-SYS-014, ADR 7xv5), the session's side: for every way a synced workspace's
//! link can start, a plain non-loopback address (typed, in an invite link, or stored in a
//! marker) yields no connect action, so the page opens no socket and no name is looked up. Each
//! test is driven through the same `Session` entry the app's wasm binding calls and names its
//! entry point; each has a loopback control that does connect, so a silent change of the helper
//! cannot make the tests pass by connecting to nothing.

use curvyo_document_core::{Document, WorkspaceRoomRecord, pack};
use curvyo_sync_core::Millis;
use curvyo_ui_core::share_text::JoinRefusal;

use super::sync::TransportAction;
use super::sync_test_support::{Kept, Net, SERVER, kept, reopen, seeds};
use super::workspace_sync_tests::{WORKSPACE, p, shared_workspace};
use super::{MarkerFiles, Session};

const PLAIN: &str = "ws://192.168.1.20:8787";
/// No connect action at all.
const NONE: [&str; 0] = [];
const PLAIN_ENCODED: &str = "ws%3A%2F%2F192.168.1.20%3A8787";
const LOOPBACK_ENCODED: &str = "ws%3A%2F%2F127.0.0.1%3A8787";

/// Every address the session asks the page to connect to, until it asks for nothing more.
fn connects(session: &mut Session) -> Vec<String> {
    std::iter::from_fn(|| session.sync_next_action())
        .filter_map(|action| match action {
            TransportAction::Connect(address) => Some(address),
            _ => None,
        })
        .collect()
}

/// Entry: share the open workspace (`WasmSession::share_workspace`).
#[test]
fn c126_entry_share_workspace_on_a_plain_address_never_connects() {
    for (server, expected) in [(PLAIN, 0), (SERVER, 1)] {
        let mut builder =
            crate::WorkspaceShareBuilder::new(WORKSPACE, 0xa1, 1_800_000_000, [4; 16]);
        let left = pack(&Document::new(0x0b), "test").unwrap();
        builder
            .add_document(&p("Left.curvyo"), &left, [0x22; 16])
            .unwrap();
        let (prepared, _) = builder.finish([6; 16]);
        let mut session = Session::new(0xa1);
        session
            .share_workspace(
                server,
                "Anna",
                "Box job",
                prepared,
                &seeds(1, 0),
                Millis(1_800_000_000_000),
            )
            .unwrap();
        assert_eq!(connects(&mut session).len(), expected, "{server}");
    }
}

/// Entry: arrive in a synced workspace as a device of the group
/// (`WasmSession::join_synced_workspace`).
#[test]
fn c126_entry_join_synced_workspace_on_a_plain_address_is_refused() {
    let mut net = Net::new();
    let now = net.now;
    let b = net.add(Session::new(0xb4));
    assert!(
        !net.s(b)
            .join_synced_workspace(PLAIN, WORKSPACE, "Box job", "Ben", &seeds(2, 0), now)
    );
    assert_eq!(connects(net.s(b)), NONE);
    assert!(!net.s(b).has_workspace_link());
    assert!(
        net.s(b)
            .join_synced_workspace(SERVER, WORKSPACE, "Box job", "Ben", &seeds(2, 0), now)
    );
    assert_eq!(connects(net.s(b)).len(), 1);
}

/// Entry: join by an invite link (`WasmSession::join_workspace`): a plain server in the link is
/// refused with the rule's own refusal before the link is read any further.
#[test]
fn c126_entry_invite_link_join_with_a_plain_server_is_refused() {
    let (mut net, a, _) = shared_workspace();
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    assert!(link.contains(LOOPBACK_ENCODED), "{link}");
    let plain_link = link.replace(LOOPBACK_ENCODED, PLAIN_ENCODED);
    let b = net.add(Session::new(0xb2));
    assert_eq!(
        net.s(b)
            .join_workspace(&plain_link, "Ben", "Box job", &seeds(2, 0), now),
        Err(JoinRefusal::NotEncrypted)
    );
    assert_eq!(connects(net.s(b)), NONE);
    assert!(
        net.s(b)
            .join_workspace(&link, "Ben", "Box job", &seeds(2, 0), now)
            .is_ok()
    );
    assert_eq!(connects(net.s(b)).len(), 1);
}

/// What A keeps on disk for its shared workspace, with the marker's `share.json` naming `server`.
fn marker_on(stored: &Kept, server: &str) -> Kept {
    let (file, marker, keys) = stored;
    let mut record = WorkspaceRoomRecord::from_bytes(&marker.share_json).unwrap();
    record.server = server.to_owned();
    let marker = MarkerFiles {
        share_json: record.to_bytes().unwrap(),
        keyring_log: marker.keyring_log.clone(),
        list: marker.list.clone(),
    };
    (file.clone(), marker, keys.clone())
}

/// Entry: a workspace opened from its folder, which is also the background sync of a workspace
/// that is not open (`WasmSession::resume_workspace`): a stored plain address is not rewritten
/// and not dialled.
#[test]
fn c126_entry_a_stored_plain_workspace_address_is_never_dialled() {
    let (mut net, a, _) = shared_workspace();
    let stored = kept(&mut net, a);
    let plain = marker_on(&stored, PLAIN);
    let mut resumed = reopen(&net, 0xa9, plain, "Anna", &seeds(1, 1));
    assert_eq!(
        connects(&mut resumed),
        NONE,
        "no connect for a stored plain address"
    );
    // Not rewritten: the session still names the plain address, which the tab shows as such.
    let view: serde_json::Value = serde_json::from_str(&resumed.share_view_json()).unwrap();
    assert_eq!(view["server"], PLAIN);
    // Every later trigger stays silent: the clock, a network that comes back, a lost socket.
    let now = net.now;
    resumed.sync_network_back(now);
    resumed.sync_tick(Millis(now.0 + 60_000));
    resumed.sync_disconnected(Millis(now.0 + 61_000));
    assert_eq!(connects(&mut resumed), NONE);
    // The control: the same marker on the loopback address connects.
    let loopback = marker_on(&stored, SERVER);
    let mut resumed = reopen(&net, 0xaa, loopback, "Anna", &seeds(1, 1));
    assert_eq!(connects(&mut resumed).len(), 1);
}

/// Entry: "Change address..." moves a workspace (`WasmSession::set_workspace_server`): a plain
/// address is refused and connects nowhere, an encrypted one connects once.
#[test]
fn c126_entry_changing_a_workspace_address_refuses_plain_and_connects_once_to_wss() {
    let (mut net, a, _) = shared_workspace();
    let stored = kept(&mut net, a);
    let plain = marker_on(&stored, PLAIN);
    let mut resumed = reopen(&net, 0xa9, plain, "Anna", &seeds(1, 1));
    assert_eq!(connects(&mut resumed), NONE);
    let now = net.now;
    assert!(!resumed.set_workspace_server("ws://10.0.0.7:8787", now));
    assert!(!resumed.set_workspace_server("http://relay.example", now));
    assert_eq!(connects(&mut resumed), NONE);
    assert!(resumed.set_workspace_server("wss://relay.example", now));
    assert_eq!(connects(&mut resumed), ["wss://relay.example:443/"]);
}
