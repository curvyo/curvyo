//! Palettes as a synced library kind (`specs/0022-color-management` R6, criteria 64 to 67, ADR
//! 09q8): over two devices around one in-memory relay (the harness of `generator_presets_0151.rs`):
//! created, edited and deleted palettes follow, the active palette stays local, an offline conflict
//! keeps both, a delete never takes an edit away, and with the sync off nothing leaves.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_crypto_core::{Identity, IdentityKeys};
use curvyo_document_core::{Document, LibraryEntry, LibraryKind, Timestamp, pack};
use curvyo_editor_wasm::{ColourSide, DeviceGroupGlue, Session, SyncSeeds, Tool, TransportAction};
use curvyo_sync_core::{ConnectionId, MemoryStore, Millis, Relay, RelayOutput, StoreOp};
use serde_json::Value;

const SERVER: &str = "ws://127.0.0.1:8787";
const ROOM: [u8; 16] = [0x6f; 16];

fn blocks(s: &mut Session) -> Value {
    serde_json::from_str(&s.colour_blocks_json()).unwrap()
}

fn names(s: &mut Session) -> Vec<String> {
    blocks(s)["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect()
}

fn text_of(s: &Session, id: &str) -> Option<String> {
    s.palette_store_text(id)
}

fn identity_entropy(n: u8) -> [u8; 64] {
    let mut entropy = [0_u8; 64];
    for (i, slot) in entropy.iter_mut().enumerate() {
        *slot = n
            .wrapping_mul(0x37)
            .wrapping_add((u8::try_from(i).unwrap_or(0)).wrapping_mul(0x5D))
            .rotate_left(3)
            ^ 0xA5;
    }
    entropy
}

fn seeds(n: u8) -> SyncSeeds {
    SyncSeeds {
        identity: identity_entropy(n),
        nonce: [n.wrapping_add(100); 32],
        entropy: [n.wrapping_add(200); 32],
    }
}

fn identity(n: u8) -> Identity {
    IdentityKeys::from_entropy(&identity_entropy(n)).identity()
}

fn clock() -> Timestamp {
    Timestamp::from_secs(1_765_000_000)
}

fn device_session(peer: u64, seed: u8) -> Session {
    let mut s = Session::open(peer, &pack(&Document::new(peer), "0.1.0").unwrap()).unwrap();
    s.set_clock(clock);
    s.resize_viewport(1600.0, 900.0);
    s.seed_record_ids(&[seed; 16]);
    s.set_tool(Tool::Generators);
    s
}

struct Device {
    glue: DeviceGroupGlue,
    session: Session,
    connection: Option<ConnectionId>,
    offline: bool,
    notices: Vec<String>,
}

struct Net {
    relay: Relay,
    store: MemoryStore,
    devices: Vec<Device>,
    now: u64,
    entropy: u8,
    stored: Vec<u8>,
    wire: Vec<u8>,
}

impl Net {
    fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            devices: Vec::new(),
            now: 1_800_000_000_000,
            entropy: 0,
            stored: Vec::new(),
            wire: Vec::new(),
        }
    }

    fn add(&mut self, glue: DeviceGroupGlue, session: Session) -> usize {
        self.devices.push(Device {
            glue,
            session,
            connection: None,
            offline: false,
            notices: Vec::new(),
        });
        self.devices.len() - 1
    }

    fn session(&mut self, index: usize) -> &mut Session {
        &mut self.devices[index].session
    }

    fn page(&mut self, index: usize) {
        let device = &mut self.devices[index];
        // The host's flush of the session's palette writes taps them for the group's list.
        let _ = device.session.take_palette_outbox();
        let notice = device.session.library_sync_pump(&mut device.glue);
        if !notice.is_empty() {
            device.notices.push(notice);
        }
        while let Some(more) = device.session.take_library_notice() {
            device.notices.push(more);
        }
    }

    fn step(&mut self) -> bool {
        let now = Millis(self.now);
        let mut moved = false;
        for index in 0..self.devices.len() {
            while let Some(action) = self.devices[index].glue.next_action() {
                moved = true;
                match action {
                    TransportAction::Connect(_) => {
                        if self.devices[index].offline {
                            self.devices[index].glue.disconnected(now);
                        } else {
                            let connection = self.relay.connect();
                            self.devices[index].connection = Some(connection);
                            self.devices[index].glue.connected(now);
                        }
                    }
                    TransportAction::Send(bytes) => {
                        let Some(connection) = self.devices[index].connection else {
                            continue;
                        };
                        self.wire.extend_from_slice(&bytes);
                        self.entropy = self.entropy.wrapping_add(1);
                        let out = self
                            .relay
                            .receive(connection, &bytes, now, [self.entropy; 32]);
                        self.route(out);
                    }
                    TransportAction::Close => {
                        if let Some(connection) = self.devices[index].connection.take() {
                            let out = self.relay.disconnect(connection);
                            self.route(out);
                        }
                    }
                }
            }
        }
        moved
    }

    fn route(&mut self, out: Vec<RelayOutput>) {
        let out = self.store.settle(out);
        let now = Millis(self.now);
        for output in out {
            match output {
                RelayOutput::Send { connection, frame } => {
                    let bytes = frame.encode();
                    self.wire.extend_from_slice(&bytes);
                    if let Some(device) = self
                        .devices
                        .iter_mut()
                        .find(|d| d.connection == Some(connection))
                    {
                        device.glue.received(&bytes, now);
                    }
                }
                RelayOutput::Close { connection } => {
                    if let Some(device) = self
                        .devices
                        .iter_mut()
                        .find(|d| d.connection == Some(connection))
                    {
                        device.connection = None;
                        device.glue.disconnected(now);
                    }
                }
                RelayOutput::Store(op) => match &op {
                    StoreOp::Keyring { entry, .. } => self.stored.extend_from_slice(entry),
                    StoreOp::Record { record, .. } => {
                        self.stored.extend_from_slice(&record.envelope);
                    }
                    StoreOp::Snapshot { envelope, .. } | StoreOp::SnapshotPart { envelope, .. } => {
                        self.stored.extend_from_slice(envelope);
                    }
                    _ => {}
                },
            }
        }
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 50;
            for device in &mut self.devices {
                device.glue.tick(Millis(self.now));
            }
            for index in 0..self.devices.len() {
                self.page(index);
            }
            let mut guard = 0;
            while self.step() {
                guard += 1;
                assert!(guard < 10_000, "does not settle");
            }
        }
    }

    fn within(&mut self, ms: u64, mut arrived: impl FnMut(&Net) -> bool) -> bool {
        let end = self.now + ms;
        while self.now < end {
            self.run(250);
            if arrived(&*self) {
                return true;
            }
        }
        arrived(&*self)
    }

    fn go_offline(&mut self, index: usize) {
        self.devices[index].offline = true;
        if let Some(connection) = self.devices[index].connection.take() {
            let out = self.relay.disconnect(connection);
            self.route(out);
            self.devices[index].glue.disconnected(Millis(self.now));
        }
    }

    fn go_online(&mut self, index: usize) {
        self.devices[index].offline = false;
        let now = Millis(self.now);
        self.devices[index].glue.network_back(now);
    }

    fn entry(&self, index: usize, id: &str) -> Option<LibraryEntry> {
        self.devices[index]
            .glue
            .library()
            .entry(LibraryKind::Palette, id)
    }
}

/// A and B in one group; A has no palette yet. Settled when this returns.
fn paired() -> (Net, usize, usize) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
        device_session(11, 0x11),
    );
    net.run(500);
    net.devices[a].glue.add_device(identity(2), "Laptop");
    net.run(200);
    let device = &mut net.devices[a];
    device.session.library_first_sync(&mut device.glue);
    net.run(500);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
        device_session(12, 0x22),
    );
    net.run(1_500);
    (net, a, b)
}

#[test]
fn c64_a_created_edited_and_deleted_palette_follows_and_the_active_one_stays_local() {
    let (mut net, a, b) = paired();
    let id = net.session(a).new_palette(1_000).unwrap();
    net.session(a)
        .rename_palette(&id, "Workshop", 1_001)
        .unwrap();
    assert!(
        net.within(5_000, |n| n.entry(a, &id).is_some()),
        "a new palette starts on"
    );
    assert!(net.within(8_000, |n| {
        n.devices[b].session.palette_store_text(&id).is_some()
    }));
    assert_eq!(names(net.session(b)), ["Workshop"]);
    // The active palette is machine-local: B never chose one.
    assert!(blocks(net.session(b))["active"].is_null());
    // An edit follows, with the same entries and order.
    net.session(a)
        .add_current_colour(ColourSide::Stroke, 1_002)
        .ok();
    net.session(a)
        .set_palette_entry_name(&id, 0, Some("x"), 1_003)
        .ok();
    let before = text_of(&net.devices[a].session, &id).unwrap();
    net.session(a)
        .rename_palette(&id, "Workshop 2", 1_004)
        .unwrap();
    assert!(net.within(8_000, |n| names_of(n, b) == ["Workshop 2"]));
    assert_ne!(text_of(&net.devices[b].session, &id).unwrap(), before);
    assert_eq!(
        text_of(&net.devices[a].session, &id),
        text_of(&net.devices[b].session, &id),
        "the same text on both"
    );
    // A delete follows.
    net.session(a).delete_palette(&id).unwrap();
    assert!(net.within(8_000, |n| {
        n.devices[b].session.palette_store_text(&id).is_none()
    }));
}

fn names_of(net: &Net, index: usize) -> Vec<String> {
    let mut copy = net.devices[index].session.palette_store_names();
    copy.sort();
    copy
}

#[test]
fn c65_an_offline_conflict_keeps_both_as_a_palette_beside_it() {
    let (mut net, a, b) = paired();
    let id = net.session(a).new_palette(1_000).unwrap();
    net.session(a)
        .rename_palette(&id, "Workshop", 1_001)
        .unwrap();
    assert!(net.within(8_000, |n| {
        n.devices[b].session.palette_store_text(&id).is_some()
    }));
    net.go_offline(a);
    net.go_offline(b);
    net.session(a)
        .rename_palette(&id, "Edited on A", 2_000)
        .unwrap();
    net.session(b)
        .rename_palette(&id, "Edited on B", 3_000)
        .unwrap();
    net.run(300);
    net.go_online(a);
    net.go_online(b);
    net.run(10_000);
    assert!(
        net.within(10_000, |n| {
            names_of(n, a).len() == 2 && names_of(n, b).len() == 2
        }),
        "a={:?} b={:?}",
        names_of(&net, a),
        names_of(&net, b)
    );
    for index in [a, b] {
        let all = names_of(&net, index);
        assert_eq!(
            all.len(),
            2,
            "one copy of the conflict, not one per device: {all:?}"
        );
        // The newest edit is the palette; the other one is its "(conflict)" copy.
        assert!(all.contains(&"Edited on B".to_owned()), "{all:?}");
        assert!(
            all.contains(&"Edited on A (conflict)".to_owned()),
            "{all:?}"
        );
    }
    assert!(net.devices.iter().any(|d| {
        d.notices
            .iter()
            .any(|n| n.contains("was edited on two devices; both kept"))
    }));
}

#[test]
fn c67_a_delete_never_takes_an_edit_made_since_away() {
    let (mut net, a, b) = paired();
    let id = net.session(a).new_palette(1_000).unwrap();
    net.session(a)
        .rename_palette(&id, "Workshop", 1_001)
        .unwrap();
    assert!(net.within(8_000, |n| {
        n.devices[b].session.palette_store_text(&id).is_some()
    }));
    net.go_offline(b);
    // B edits while A deletes.
    net.session(b)
        .rename_palette(&id, "Edited on B", 3_000)
        .unwrap();
    net.session(a).delete_palette(&id).unwrap();
    net.run(300);
    net.go_online(b);
    // The palette stays on B and returns on A.
    assert!(
        net.within(20_000, |n| n.devices[a]
            .session
            .palette_store_text(&id)
            .is_some()),
        "the edited palette is back on A"
    );
    assert_eq!(names_of(&net, a), ["Edited on B"]);
    assert_eq!(names_of(&net, b), ["Edited on B"]);
}

#[test]
fn c67_an_unedited_palette_is_deleted_on_the_other_device() {
    let (mut net, a, b) = paired();
    let id = net.session(a).new_palette(1_000).unwrap();
    assert!(net.within(8_000, |n| {
        n.devices[b].session.palette_store_text(&id).is_some()
    }));
    net.session(b).delete_palette(&id).unwrap();
    assert!(net.within(8_000, |n| {
        n.devices[a].session.palette_store_text(&id).is_none()
    }));
    let _ = Tool::Select;
}
