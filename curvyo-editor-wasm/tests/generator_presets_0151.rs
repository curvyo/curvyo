//! Slice 3 of `specs/0151-generator-ui-polish` (criteria 19 to 30, ADR 0105): generator presets
//! saved from the pending and the placed block, applied, renamed, updated and deleted, placed
//! from the Library without arming, never in a document; synced only when their toggle is on,
//! over two devices around one in-memory relay (the harness of `acceptance_0116_tester.rs`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_crypto_core::{Identity, IdentityKeys};
use curvyo_document_core::{Document, LibraryEntry, LibraryKind, Point, Timestamp, pack};
use curvyo_editor_wasm::{DeviceGroupGlue, Session, SyncSeeds, Tool, TransportAction};
use curvyo_sync_core::{ConnectionId, MemoryStore, Millis, Relay, RelayOutput, StoreOp};
use serde_json::{Value, json};
use std::fmt::Write as _;

const BOX: &str = "curvyo.generators/box";
const GEAR: &str = "curvyo.generators/gear";
const QR: &str = "curvyo.codes/qr";
const MARKER: &str = "ZQX-CODE-7731";
const SERVER: &str = "ws://127.0.0.1:8787";
const ROOM: [u8; 16] = [0x6f; 16];
const NOW: u64 = 1_765_000_000_000;

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 900.0);
    s.seed_record_ids(&[0x5a; 16]);
    s.set_tool(Tool::Generators);
    s
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn panel(s: &Session) -> Value {
    json_of(&s.generated_panel_json())
}

fn presets(s: &Session) -> Value {
    json_of(&s.generator_presets_json())
}

fn value(block: &Value, key: &str) -> Value {
    block["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))["value"]["value"]
        .clone()
}

fn set(s: &mut Session, key: &str, value: &str) {
    let answer = json_of(&s.set_generated_value(key, value));
    assert!(answer.get("error").is_none(), "{answer}");
}

fn save(s: &mut Session, name: Option<&str>, keep: bool) -> String {
    let answer = json_of(&s.save_generator_preset(name, keep, NOW));
    answer["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"))
        .to_owned()
}

fn newest_name(s: &mut Session) -> String {
    let rows: Value = json_of(&s.history_rows_json(0, 1));
    rows[0]["name"].as_str().unwrap().to_owned()
}

fn saved_bytes(s: &Session) -> Vec<u8> {
    s.pack("0.1.0").unwrap()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The host writes of the session as `(op, id, text)`.
fn writes(s: &mut Session) -> Vec<Value> {
    serde_json::from_str(&s.take_generator_preset_writes_json()).unwrap()
}

/// Criteria 19 and 24: Save as preset from the pending block stores every block value under the
/// automatic name, no document step, the document unchanged and not dirty; the host gets one
/// record write; the row names the preset.
#[test]
fn c19_save_from_the_pending_block_is_no_step_and_no_document_change() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    set(&mut s, "teeth", "12");
    let dirty = s.is_dirty();
    let id = save(&mut s, None, true);
    assert_eq!(s.undo_len(), 0, "no undo step");
    assert_eq!(s.is_dirty(), dirty, "the document is not marked changed");
    let row = presets(&s);
    assert_eq!(row["label"], "Gear preset");
    assert_eq!(row["applied"], id.as_str());
    assert_eq!(row["rows"].as_array().unwrap().len(), 1);
    assert!(
        row["rows"][0]["line"]
            .as_str()
            .unwrap()
            .contains("Teeth 12")
    );
    let taken = writes(&mut s);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0]["op"], "write");
    assert_eq!(taken[0]["id"], id.as_str());
    assert!(taken[0]["text"].as_str().unwrap().contains("\"teeth\""));
    // A second automatic name, and a taken name refused with the reason.
    let second = json_of(&s.save_generator_preset(None, true, NOW));
    assert_eq!(second["name"], "Gear preset 2");
    let taken = json_of(&s.save_generator_preset(Some("Gear preset"), true, NOW));
    assert_eq!(taken["error"], "A preset of that name exists.");
    // An edit makes the row read "Custom" again.
    set(&mut s, "teeth", "13");
    assert_eq!(presets(&s)["label"], "Custom");
    assert_eq!(presets(&s)["applied"], Value::Null);
}

/// Criteria 19 and 21: Save from a placed object, then apply a preset to the pending object
/// (values and ghost, no step, remembered) and to a placed object (one step "Apply preset").
#[test]
fn c21_apply_to_pending_and_to_placed() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    set(&mut s, "teeth", "40");
    let forty = save(&mut s, Some("Forty"), true);
    set(&mut s, "teeth", "18");
    s.pointer_hover(Point::new(400.0, 300.0), false, false);
    let ghost_18 = s.draw_list().triangle_count();
    // Pending: the values become the preset's in the same frame, no step.
    let answer = json_of(&s.apply_generator_preset(&forty));
    assert_eq!(answer["notice"], "");
    assert_eq!(value(&panel(&s), "teeth"), json!(40));
    assert_ne!(
        s.draw_list().triangle_count(),
        ghost_18,
        "the ghost redraws"
    );
    assert_eq!(s.undo_len(), 0);
    assert_eq!(presets(&s)["label"], "Forty");
    // Placing uses them; the next pending object starts from them (remembered).
    assert!(s.place_generated(400.0, 300.0));
    assert_eq!(value(&panel(&s), "teeth"), json!(40));
    // Placed: change it, then apply as one step.
    set(&mut s, "teeth", "22");
    let steps = s.undo_len();
    let placed_preset = save(&mut s, Some("Twenty-two"), true);
    assert_eq!(
        s.undo_len(),
        steps,
        "saving from a placed object is no step"
    );
    set(&mut s, "teeth", "30");
    let answer = json_of(&s.apply_generator_preset(&forty));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(s.undo_len(), steps + 2);
    assert_eq!(newest_name(&mut s), "Apply preset");
    assert_eq!(value(&panel(&s), "teeth"), json!(40));
    s.undo();
    assert_eq!(value(&panel(&s), "teeth"), json!(30));
    // A later edit does not change the stored preset.
    let _ = s.apply_generator_preset(&placed_preset);
    set(&mut s, "teeth", "99");
    let row = presets(&s);
    let stored = row["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == placed_preset.as_str())
        .unwrap()["line"]
        .clone();
    assert!(stored.as_str().unwrap().contains("Teeth 22"), "{stored}");
}

/// Criterion 23: rename, update (unknown keys survive), delete; the placed object stays.
#[test]
fn c23_rename_update_delete() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    let id = save(&mut s, None, true);
    let renamed = json_of(&s.rename_generator_preset(&id, "  Small gear ", NOW + 1));
    assert_eq!(renamed["name"], "Small gear");
    let other = save(&mut s, Some("Other"), true);
    let refused = json_of(&s.rename_generator_preset(&other, "Small gear", NOW + 2));
    assert_eq!(refused["error"], "A preset of that name exists.");
    set(&mut s, "teeth", "50");
    let _ = writes(&mut s);
    assert_eq!(
        json_of(&s.update_generator_preset(&id, true, NOW + 3)),
        json!({})
    );
    let text = writes(&mut s)[0]["text"].as_str().unwrap().to_owned();
    assert!(text.contains("\"count\": 50"), "{text}");
    // Place from it, delete it: the object keeps its values.
    let _ = s.apply_generator_preset(&id);
    assert!(s.place_generated(300.0, 300.0));
    assert!(s.delete_generator_preset(&id));
    assert_eq!(writes(&mut s).last().unwrap()["op"], "remove");
    assert_eq!(value(&panel(&s), "teeth"), json!(50));
    assert!(!s.delete_generator_preset(&id));
}

/// Criteria 20 and 22: the Library's Generators set lists a tile per kind with its presets;
/// placing from a preset row places one object with its values, one step, and ends in Select
/// with no segment armed (customer 2026-11-28).
#[test]
fn c20_c22_the_library_set_lists_and_places_without_arming() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    set(&mut s, "teeth", "33");
    let id = save(&mut s, Some("Thirty-three"), true);
    // Placing from the Library while a segment is armed ends in Select too (customer 2026-11-28).
    s.toggle_generator_kind(BOX);
    let set_json = json_of(&s.library_generators_json());
    let tiles = set_json.as_array().unwrap();
    let gear = tiles.iter().find(|t| t["kind"] == GEAR).unwrap();
    assert_eq!(gear["presets"][0]["name"], "Thirty-three");
    assert!(
        tiles
            .iter()
            .any(|t| t["kind"] == BOX && t["presets"] == json!([]))
    );
    let path_box = tiles
        .iter()
        .find(|t| t["kind"] == "curvyo.generators/path-box")
        .unwrap();
    assert_eq!(path_box["disabled"], "Select one closed shape first.");
    assert_eq!(s.place_from_library(GEAR, Some(&id), None), "");
    assert_eq!(s.undo_len(), 1);
    assert_eq!(newest_name(&mut s), "Add gear");
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(s.generator_kind(), "", "no segment armed");
    assert_eq!(s.tool(), Tool::Select, "it ends in Select");
    assert_eq!(value(&panel(&s), "teeth"), json!(33));
    assert_eq!(
        s.place_from_library("curvyo.generators/path-box", None, None),
        "Select one closed shape first."
    );
}

/// Criteria 20 and 24: records of an unknown kind, a newer format or a damaged text are listed
/// disabled with their reason, kept verbatim, deletable.
#[test]
fn c20_c24_unknown_newer_and_damaged_records_are_listed_disabled() {
    let mut s = session();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-ui-core/tests/fixtures/generator_presets");
    let read = |name: &str| std::fs::read_to_string(fixtures.join(name)).unwrap();
    let listed = json!([
        {"name": "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f.json", "text": read("unknown_kind_v1.json")},
        {"name": "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c.json", "text": read("damaged.json")},
        {"name": "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875.json", "text": read("newer_format_v2.json")
            .replace("6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f", "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875")},
    ]);
    s.load_generator_presets_json(&listed.to_string());
    let set_json = json_of(&s.library_generators_json());
    let unavailable = set_json
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["kind"] == "")
        .unwrap();
    let reasons: Vec<&str> = unavailable["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["disabled"].as_str().unwrap())
        .collect();
    assert_eq!(
        reasons,
        [
            "Cannot be read",
            "Needs a newer Curvyo",
            "Generator not available"
        ]
    );
    s.toggle_generator_kind(GEAR);
    assert_eq!(presets(&s)["rows"], json!([]), "no block lists them");
    assert_eq!(
        json_of(&s.apply_generator_preset("5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875"))["error"],
        "The preset cannot be applied."
    );
    assert!(s.delete_generator_preset("0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c"));
}

/// Criteria 24 and 28: a QR preset with its content, applied and placed, then the document
/// saved: neither the preset's name nor anything of its record is in the saved bytes; a preset
/// saved without content keeps the target's content.
#[test]
fn c24_c28_no_preset_text_in_a_saved_document_and_content_rules() {
    let mut s = session();
    s.toggle_generator_kind(QR);
    set(&mut s, "content", &json!(MARKER).to_string());
    let with = save(&mut s, Some("ZQX-NAME-4412"), true);
    let without = save(&mut s, Some("No content"), false);
    let row = presets(&s);
    assert_eq!(row["content"], true, "Keep the content is offered");
    let flags: Vec<bool> = row["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["content"].as_bool().unwrap())
        .collect();
    assert_eq!(flags, [false, true]);
    set(&mut s, "content", &json!("target text").to_string());
    let _ = s.apply_generator_preset(&without);
    assert_eq!(value(&panel(&s), "content"), json!("target text"));
    let _ = s.apply_generator_preset(&with);
    assert_eq!(value(&panel(&s), "content"), json!(MARKER));
    set(&mut s, "content", &json!("placed text").to_string());
    assert!(s.place_generated(300.0, 300.0));
    // The container is compressed: scan the raw bytes and the reopened document's plain view
    // and objects, with the placed object's own content as the control that the scan reads.
    let bytes = saved_bytes(&s);
    let reopened = curvyo_document_core::unpack(9, &bytes).unwrap();
    let mut text = String::from_utf8(reopened.export_json().unwrap()).unwrap();
    for object in reopened.read_objects().objects.iter() {
        let _ = write!(text, "{object:?}{:?}", reopened.generated(object.id()));
    }
    assert!(
        text.contains("placed text"),
        "the control: the scan sees document content"
    );
    for marker in [
        "ZQX-NAME-4412",
        "No content",
        MARKER,
        with.as_str(),
        without.as_str(),
    ] {
        assert!(!text.contains(marker), "{marker} is in the document");
        assert!(
            !contains(&bytes, marker.as_bytes()),
            "{marker} is in the bytes"
        );
    }
}

// --- Sync (criteria 25 to 28) -------------------------------------------------------------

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
        let _ = device.session.take_generator_preset_writes_json();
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
            .entry(LibraryKind::GeneratorPreset, id)
    }

    fn names(&self, index: usize) -> Vec<String> {
        let set = json_of(&self.devices[index].session.library_generators_json());
        set.as_array()
            .unwrap()
            .iter()
            .flat_map(|tile| tile["presets"].as_array().unwrap().clone())
            .map(|p| p["name"].as_str().unwrap().to_owned())
            .collect()
    }

    fn switch(&mut self, index: usize, id: &str, on: bool) -> bool {
        let device = &mut self.devices[index];
        device
            .session
            .library_switch(&mut device.glue, LibraryKind::GeneratorPreset, id, on)
    }
}

/// A holds the group with a gear preset P1 (content-free) saved before pairing, its first sync
/// confirmed; B joined. Settled when this returns.
fn paired() -> (Net, usize, usize, String) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
        device_session(11, 0x11),
    );
    net.run(500);
    net.devices[a].glue.add_device(identity(2), "Laptop");
    net.run(200);
    net.session(a).toggle_generator_kind(QR);
    let content = json!(MARKER).to_string();
    let _ = net.session(a).set_generated_value("content", &content);
    let p1 = save(net.session(a), Some("ZQX-PRESET-5520"), true);
    let device = &mut net.devices[a];
    assert_eq!(
        device.session.library_first_sync(&mut device.glue),
        0,
        "the first sync never switches presets on"
    );
    net.run(500);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
        device_session(12, 0x22),
    );
    net.run(1_500);
    (net, a, b, p1)
}

/// Criteria 25 and 28: a preset is off by default and has no stream entry, also after the
/// first sync and after an edit; nothing of it reaches the server or the wire.
#[test]
fn c25_c28_off_by_default_no_stream_entry_and_nothing_on_the_server() {
    let (mut net, a, b, p1) = paired();
    // A save after the first sync, and an edit of the old one.
    net.session(a).toggle_generator_kind(GEAR);
    let p2 = save(net.session(a), Some("ZQX-LATER-6631"), true);
    let _ = net
        .session(a)
        .rename_generator_preset(&p1, "ZQX-RENAMED-1", NOW + 9);
    net.run(2_000);
    assert_eq!(net.entry(a, &p1), None, "no entry, not even a marker");
    assert_eq!(net.entry(a, &p2), None);
    assert_eq!(net.names(b), Vec::<String>::new());
    let view = json_of(&net.devices[a].glue.library_view_json());
    assert_eq!(view["generator_presets"], json!([]));
    for marker in [
        MARKER,
        "ZQX-LATER-6631",
        "ZQX-RENAMED-1",
        p1.as_str(),
        p2.as_str(),
    ] {
        assert!(
            !contains(&net.stored, marker.as_bytes()),
            "server: {marker}"
        );
        assert!(!contains(&net.wire, marker.as_bytes()), "wire: {marker}");
    }
}

/// Criteria 26 and 28: switched on, P1 reaches B within 30 s with the same values and the
/// arrival notice; a rename reaches B within 2 s; the server holds only ciphertext.
#[test]
fn c26_switched_on_a_preset_transfers_and_follows_edits() {
    let (mut net, a, b, p1) = paired();
    assert!(net.switch(a, &p1, true));
    assert!(net.within(30_000, |net| net.names(b) == ["ZQX-PRESET-5520"]));
    assert!(
        net.devices[b]
            .notices
            .iter()
            .any(|n| n == "Generator preset ZQX-PRESET-5520 arrived."),
        "{:?}",
        net.devices[b].notices
    );
    assert!(net.entry(b, &p1).unwrap().sync, "an arrival is on");
    // B applies it: the same values (content included).
    net.session(b).toggle_generator_kind(QR);
    let _ = net.session(b).apply_generator_preset(&p1);
    assert_eq!(
        value(&panel(&net.devices[b].session), "content"),
        json!(MARKER)
    );
    let _ = net
        .session(a)
        .rename_generator_preset(&p1, "Renamed on A", NOW + 10);
    assert!(net.within(2_000, |net| net.names(b) == ["Renamed on A"]));
    assert!(!contains(&net.stored, MARKER.as_bytes()), "only ciphertext");
    assert!(!contains(&net.wire, MARKER.as_bytes()));
}

/// Criterion 27: the same preset edited on A and B offline: the newer `modified` wins on both,
/// the loser stays a visible local preset "<name> (from your devices)", toggle off; switching
/// off keeps B's copy; deleting a synced preset deletes it on every device.
#[test]
fn c27_conflict_switch_off_and_delete() {
    let (mut net, a, b, p1) = paired();
    assert!(net.switch(a, &p1, true));
    assert!(net.within(30_000, |net| net.names(b).len() == 1));
    net.go_offline(a);
    net.go_offline(b);
    let _ = net
        .session(a)
        .rename_generator_preset(&p1, "Edited on A", NOW + 100);
    let _ = net
        .session(b)
        .rename_generator_preset(&p1, "Edited on B", NOW + 200);
    net.run(500);
    net.go_online(a);
    net.go_online(b);
    assert!(net.within(30_000, |net| {
        let mut on_a = net.names(a);
        let mut on_b = net.names(b);
        on_a.sort();
        on_b.sort();
        on_a.contains(&"Edited on B".to_owned())
            && on_b.contains(&"Edited on B".to_owned())
            && on_a.contains(&"Edited on A (from your devices)".to_owned())
    }));
    assert!(
        net.devices[a]
            .notices
            .iter()
            .any(|n| n == "Preset Edited on A was edited on two devices; both kept."),
        "{:?}",
        net.devices[a].notices
    );
    assert_eq!(
        net.names(b),
        ["Edited on B"],
        "nothing duplicates in the stream"
    );
    // Switch-off: B keeps its copy.
    assert!(!net.switch(a, &p1, false));
    net.run(1_000);
    assert_eq!(net.names(b), ["Edited on B"]);
    // Switched on again, then deleted on A: gone on B too.
    assert!(net.switch(a, &p1, true));
    net.run(1_000);
    assert!(net.session(a).delete_generator_preset(&p1));
    assert!(net.within(5_000, |net| net.names(b).is_empty()));
}

/// `0151` slice 4 item 2 (UX notes P9 "drawn from the kind's default ghost"): every kind with an
/// outline of its own has a tile drawing; a Box from path has none; an unknown kind has none.
#[test]
fn p9_a_tile_is_drawn_from_the_kinds_default_ghost() {
    let s = session();
    for kind in [BOX, GEAR, QR, "curvyo.generators/rounded-box"] {
        let ghost = json_of(&s.library_generator_ghost_json(kind));
        assert!(ghost["d"].as_str().unwrap().starts_with('M'), "{kind}");
        assert!(ghost["width"].as_f64().unwrap() > 1.0, "{kind}");
        assert!(ghost["height"].as_f64().unwrap() > 1.0, "{kind}");
    }
    assert_eq!(
        s.library_generator_ghost_json("curvyo.generators/path-box"),
        ""
    );
    assert_eq!(s.library_generator_ghost_json("curvyo.future/spring"), "");
}
