//! Tests of the device group against a cloud that requires a login (`specs/yccg-cloud` b2, Frage
//! n3zg: A): a ticket, "Link to my account", the grace and the refusals the group shows.
use std::collections::BTreeMap;

use curvyo_sync_core::{
    ClientFrame, ConnectionId, Gate, Login, MemoryStore, Owner, Relay, RelayOutput,
};
use curvyo_ui_core::cloud_access_text::Who;

use super::*;

const SERVER: &str = "wss://cloud.lan:443";
const ROOM: [u8; 16] = [0x6e; 16];
const ACCOUNT: [u8; 16] = [0xa1; 16];
const START: u64 = 1_800_000_000_000;

fn seeds(n: u8) -> SyncSeeds {
    SyncSeeds {
        identity: [n; 64],
        nonce: [n.wrapping_add(100); 32],
        entropy: [n.wrapping_add(200); 32],
    }
}

fn gate(grace_end_ms: Option<u64>) -> Gate {
    Gate {
        login: grace_end_ms.map_or(Login::Open, |end| Login::Required {
            grace_end: Millis(end),
        }),
        enabled: [Owner(ACCOUNT)].into_iter().collect(),
        ..Gate::default()
    }
}

/// One device and a relay with the hub's ticket redemption.
struct Cloud {
    relay: Relay,
    store: MemoryStore,
    device: DeviceGroupGlue,
    connection: Option<ConnectionId>,
    tickets: BTreeMap<[u8; 32], Owner>,
    now: u64,
    /// How many sockets the device opened.
    connects: usize,
}

impl Cloud {
    fn new(grace_end_ms: Option<u64>, device: DeviceGroupGlue) -> Self {
        Self {
            relay: Relay::new().with_gate(gate(grace_end_ms)),
            store: MemoryStore::new(),
            device,
            connection: None,
            tickets: BTreeMap::new(),
            now: START,
            connects: 0,
        }
    }

    /// A ticket for the account, as `POST /api/ticket` hands it out.
    fn ticket(&mut self, n: u8) -> ([u8; 16], [u8; 32]) {
        self.tickets.insert([n; 32], Owner(ACCOUNT));
        (ACCOUNT, [n; 32])
    }

    fn route(&mut self, out: Vec<RelayOutput>) {
        let out = self.store.settle(out);
        let now = Millis(self.now);
        for output in out {
            match output {
                RelayOutput::Send { connection, frame } if Some(connection) == self.connection => {
                    self.device.received(&frame.encode(), now);
                }
                RelayOutput::Close { connection } if Some(connection) == self.connection => {
                    self.connection = None;
                    self.device.disconnected(now);
                }
                _ => {}
            }
        }
    }

    fn step(&mut self) -> bool {
        let now = Millis(self.now);
        let mut moved = false;
        while let Some(action) = self.device.next_action() {
            moved = true;
            match action {
                TransportAction::Connect(_) => {
                    self.connects += 1;
                    self.connection = Some(self.relay.connect());
                    self.device.connected(now);
                }
                TransportAction::Send(bytes) => {
                    let Some(connection) = self.connection else {
                        continue;
                    };
                    if let Ok(ClientFrame::Ticket { ticket }) = ClientFrame::decode(&bytes) {
                        let owner = self.tickets.remove(&ticket.0);
                        let out = self.relay.ticket(connection, owner, now);
                        self.route(out);
                        continue;
                    }
                    let out = self.relay.receive(connection, &bytes, now, [9; 32]);
                    self.route(out);
                }
                TransportAction::Close => {
                    if let Some(connection) = self.connection.take() {
                        let out = self.relay.disconnect(connection);
                        self.route(out);
                    }
                }
            }
        }
        moved
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 50;
            let out = self.relay.tick(Millis(self.now), 50);
            self.route(out);
            self.device.tick(Millis(self.now));
            while self.step() {}
        }
    }

    fn view(&self) -> serde_json::Value {
        serde_json::from_str(&self.device.view_json(0, &[])).unwrap()
    }

    /// The gate changes under the connected devices, as the operator's switch does.
    fn set_gate(&mut self, grace_end_ms: Option<u64>) {
        let out = self.relay.set_gate(gate(grace_end_ms), Millis(self.now));
        self.route(out);
    }
}

fn group(n: u8) -> DeviceGroupGlue {
    DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(n), 11, Millis(START)).unwrap()
}

/// The device creates its group room on a cloud that does not ask for a login yet.
fn made(grace_end_ms: Option<u64>) -> Cloud {
    let mut cloud = Cloud::new(None, group(1));
    cloud.run(500);
    assert!(cloud.device.is_online());
    cloud.set_gate(grace_end_ms);
    cloud
}

#[test]
fn a_browser_with_a_ticket_links_its_group_and_the_answer_is_taken_once() {
    let mut cloud = Cloud::new(Some(START + 3_600_000), group(1));
    let ticket = cloud.ticket(1);
    cloud.device.prepare(Who::Browser, Some(ticket), None);
    cloud.run(500);
    assert!(cloud.device.is_online());
    assert!(cloud.view()["access"].is_null());
    assert_eq!(cloud.view()["admin"], true);

    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "done");
    assert_eq!(cloud.device.take_link_outcome(), "");
    assert!(cloud.device.is_online(), "the answer is no refusal");
    assert!(cloud.view()["access"].is_null());
}

#[test]
fn a_linked_group_acts_for_the_account_without_a_ticket_after_the_grace() {
    let mut cloud = Cloud::new(Some(START + 3_600_000), group(1));
    let ticket = cloud.ticket(1);
    cloud.device.prepare(Who::Browser, Some(ticket), None);
    cloud.run(500);
    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "done");

    // The grace ends and the connection is dropped: the next one carries no ticket, only the
    // group's name, and is admitted.
    cloud.now = START + 3_700_000;
    cloud.set_gate(Some(START + 3_600_000));
    cloud.device.disconnected(Millis(cloud.now));
    cloud.connection = None;
    cloud.device.prepare(Who::Desktop, None, None);
    cloud.run(3_000);
    assert!(cloud.device.is_online());
    assert_eq!(cloud.device.access_kind(), "");
    assert!(cloud.view()["access"].is_null());
    assert!(cloud.view()["grace"].is_null());
}

#[test]
fn an_unlinked_desktop_sees_the_grace_line_then_the_refusal() {
    let grace_end = START + 60_000;
    let mut cloud = made(Some(grace_end));
    cloud.device.prepare(Who::Desktop, None, None);
    // The connection that was open when the gate changed is told its grace.
    cloud.run(500);
    let grace = cloud.view()["grace"].clone();
    assert_eq!(grace["end"], grace_end / 1000);
    assert!(
        grace["line"]
            .as_str()
            .unwrap()
            .starts_with("Your devices need an account on this cloud from ")
    );
    assert!(
        grace["line"]
            .as_str()
            .unwrap()
            .ends_with("Sign in and choose Link to my account.")
    );
    assert!(
        cloud.device.is_online(),
        "local work and sync go on in the grace"
    );

    cloud.run(70_000);
    assert_eq!(cloud.device.access_kind(), "login-required");
    assert!(!cloud.device.is_online());
    let view = cloud.view();
    assert!(view["grace"].is_null());
    assert_eq!(view["access"]["word"], "Login required");
    assert_eq!(view["rows"][0]["seen"], "Login required");
    assert!(
        view["access"]["line"]
            .as_str()
            .unwrap()
            .contains("Sign in to this cloud and choose Link to my account.")
    );
}

#[test]
fn a_browser_whose_session_ended_says_sign_in_again_with_its_button() {
    let mut cloud = made(Some(START + 1));
    cloud.device.prepare(Who::SessionEnded, None, None);
    cloud.now = START + 10_000;
    cloud.device.disconnected(Millis(cloud.now));
    cloud.connection = None;
    cloud.run(3_000);
    let view = cloud.view();
    assert_eq!(view["access"]["word"], "Sign in again");
    assert_eq!(view["access"]["signInAgain"], true);
    assert_eq!(view["rows"][0]["seen"], "Sign in again");
}

#[test]
fn a_disabled_account_closes_the_linked_group_at_once() {
    let mut cloud = Cloud::new(Some(START + 3_600_000), group(1));
    let ticket = cloud.ticket(1);
    cloud.device.prepare(Who::Desktop, Some(ticket), None);
    cloud.run(500);
    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "done");

    let mut disabled = gate(Some(START + 3_600_000));
    disabled.enabled.clear();
    let out = cloud.relay.set_gate(disabled, Millis(cloud.now));
    cloud.route(out);
    assert_eq!(cloud.device.access_kind(), "account-disabled");
    assert_eq!(cloud.view()["access"]["word"], "Account disabled");
    assert!(
        cloud.view()["access"]["line"]
            .as_str()
            .unwrap()
            .starts_with("The cloud admin disabled the account your devices belong to.")
    );
}

/// b2b UX fix M1: the device group's own room was deleted on the cloud (an account deletion, by
/// the admin, the person or the operator). The device says so, in the 7.5 shape, and never dials
/// the room again; it keeps working locally.
#[test]
fn a_group_room_deleted_on_the_cloud_is_a_state_and_is_never_dialled_again() {
    let mut cloud = made(None);
    assert_eq!(cloud.connects, 1);
    let (_, out) = cloud.relay.delete_room(RoomId(ROOM)).unwrap();
    cloud.route(out);
    assert!(cloud.device.deleted());
    assert!(!cloud.device.is_online());
    let view = cloud.view();
    assert_eq!(view["deleted"], true);
    assert!(view["access"].is_null(), "deleted is no refusal of a login");
    assert_eq!(view["rows"][0]["seen"], "Deleted on the server");
    cloud.run(600_000);
    assert_eq!(cloud.connects, 1, "ten minutes and no new socket");
}

#[test]
fn a_device_that_starts_after_the_deletion_hears_it_once_and_stops() {
    let mut cloud = made(None);
    let (_, out) = cloud.relay.delete_room(RoomId(ROOM)).unwrap();
    cloud.route(out);
    cloud.device = group(1);
    cloud.connection = None;
    cloud.connects = 0;
    cloud.run(600_000);
    assert_eq!(cloud.connects, 1);
    assert!(cloud.device.deleted());
    assert_eq!(cloud.view()["rows"][0]["seen"], "Deleted on the server");
}

/// While the deletion runs the gate has no account yet and the room is not tombstoned: the relay
/// answers `deleted` (not `account-disabled`), and the device shows the same state.
#[test]
fn an_account_being_deleted_is_not_a_disabled_account_to_its_devices() {
    let mut cloud = Cloud::new(Some(START + 3_600_000), group(1));
    let ticket = cloud.ticket(1);
    cloud.device.prepare(Who::Desktop, Some(ticket), None);
    cloud.run(500);
    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "done");

    let mut deleting = gate(Some(START + 3_600_000));
    deleting.enabled.clear();
    deleting.deleting.insert(Owner(ACCOUNT));
    let out = cloud.relay.set_gate(deleting, Millis(cloud.now));
    cloud.route(out);
    assert!(cloud.device.deleted());
    assert_eq!(cloud.device.access_kind(), "");
    assert_eq!(cloud.view()["access"], serde_json::Value::Null);
}

/// A group of this account in another room, as another browser linked it first: the account's one
/// current group link is taken.
fn lost_race() -> Cloud {
    let mut cloud = Cloud::new(Some(START + 3_600_000), group(2));
    let ticket = cloud.ticket(1);
    cloud.device.prepare(Who::Browser, Some(ticket), None);
    cloud.run(500);
    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "done");
    cloud.device.disconnected(Millis(cloud.now));
    if let Some(connection) = cloud.connection.take() {
        let out = cloud.relay.disconnect(connection);
        cloud.route(out);
    }

    let now = Millis(cloud.now);
    cloud.device =
        DeviceGroupGlue::create(SERVER, OTHER_ROOM, "Firefox", &seeds(1), 11, now).unwrap();
    let ticket = cloud.ticket(2);
    cloud.device.prepare(Who::Browser, Some(ticket), None);
    cloud.run(500);
    cloud.device.link_to_account().unwrap();
    cloud.run(200);
    assert_eq!(cloud.device.take_link_outcome(), "linked-account");
    assert!(cloud.device.is_online(), "a refused Link is no refusal");
    cloud
}

const OTHER_ROOM: [u8; 16] = [0x6f; 16];

/// Criterion 133 e: the browser whose `Link` lost deletes the empty group room it just made; the
/// cloud keeps a tombstone of it, no link, and the winner's group.
#[test]
fn the_loser_of_the_founding_race_deletes_its_own_group_room() {
    let mut cloud = lost_race();
    cloud.device.delete_room().unwrap();
    cloud.run(200);
    assert!(cloud.device.deleted());
    assert!(!cloud.device.is_online());
    assert!(cloud.relay.delete_room(RoomId(OTHER_ROOM)).is_none());

    // The room does not come back: a device that dials it hears that it is deleted.
    cloud.device = DeviceGroupGlue::create(
        SERVER,
        OTHER_ROOM,
        "Firefox",
        &seeds(1),
        11,
        Millis(cloud.now),
    )
    .unwrap();
    cloud.connection = None;
    cloud.run(500);
    assert!(cloud.device.deleted());
    // The winner's room is untouched.
    assert!(cloud.relay.delete_room(RoomId(ROOM)).is_some());
}

#[test]
fn offline_the_deletion_is_not_asked() {
    let mut cloud = lost_race();
    cloud.device.disconnected(Millis(cloud.now));
    assert_eq!(cloud.device.delete_room(), Err(SessionError::Offline));
    assert!(!cloud.device.deleted());
    assert!(
        !std::iter::from_fn(|| cloud.device.next_action())
            .any(|action| matches!(action, TransportAction::Send(_))),
        "nothing is sent"
    );
}

/// Only an admin of the group may delete its room, and nothing is sent for another device.
#[test]
fn a_device_that_is_no_admin_deletes_no_group_room() {
    let mut cloud = Cloud::new(None, group(1));
    cloud.run(500);
    let member = IdentityKeys::from_entropy(&[7; 64]).identity();
    cloud
        .device
        .client
        .add_member(member, Role::Member)
        .unwrap();
    cloud.device.pump();
    cloud.run(200);
    let mut joined =
        DeviceGroupGlue::join(SERVER, ROOM, "Firefox", &seeds(7), 12, Millis(cloud.now)).unwrap();
    std::mem::swap(&mut cloud.device, &mut joined);
    cloud.connection = None;
    cloud.run(500);
    assert!(cloud.device.is_online());
    assert_eq!(cloud.device.delete_room(), Err(SessionError::NotAdmin));
    cloud.run(200);
    assert!(!cloud.device.deleted());
    assert!(cloud.relay.delete_room(RoomId(ROOM)).is_some());
}
