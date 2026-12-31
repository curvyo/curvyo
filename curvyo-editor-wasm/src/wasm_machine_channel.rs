//! The `wasm-bindgen` surface of the app's way to a connector through the cloud (`specs/yccg-cloud`
//! plan D3.1): the machine room session with its channel, the enrolment's joiner and the job's
//! messages. Pass-throughs to [`crate::machine_room`] and [`crate::machine_enrol`]; the page owns
//! the sockets (`openRelaySocket`), the clock and the entropy.
//!
//! Every call returns its events as one JSON array; the bytes for the socket wait in an outbox
//! the page drains with `next_send`.

use std::collections::VecDeque;

use curvyo_connector_core::Message;
use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{EntryHash, Role};
use curvyo_sync_core::{Millis, RefusalReason, RoomId, normalize_server_address};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::machine_enrol::{EnrolEvent, FoundingEntropy, MachineEnrol};
use crate::machine_room::{MachineRoom, RoomEvent, RoomPin};
use crate::session::hex;

fn millis(now: f64) -> Millis {
    // Date.now() is a whole number of milliseconds well inside u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Millis(now.max(0.0) as u64)
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

fn hash_of(text: &str) -> Option<EntryHash> {
    unhex(text)
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .map(EntryHash)
}

/// The pin of a room from the devices list's genesis and the stored heads; a head that is not
/// 64 hex is dropped (a store the page cleared only resets the rollback check to first use).
fn room_pin(genesis_hex: &str, heads_json: &str) -> RoomPin {
    let heads: Vec<String> = serde_json::from_str(heads_json).unwrap_or_default();
    RoomPin {
        genesis: hash_of(genesis_hex),
        heads: heads.iter().filter_map(|h| hash_of(h)).collect(),
    }
}

fn identity(bytes: &[u8]) -> Option<IdentityKeys> {
    let seed: [u8; 64] = bytes.try_into().ok()?;
    Some(IdentityKeys::from_entropy(&seed))
}

/// The relay's refusal as a word (`removed`, `account-disabled`, `deleted`, `protocol`, ...).
fn refusal_word(reason: RefusalReason) -> String {
    let debug = format!("{reason:?}");
    let mut word = String::new();
    for (i, c) in debug.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            word.push('-');
        }
        word.push(c.to_ascii_lowercase());
    }
    word
}

fn room_event(event: RoomEvent, outbox: &mut VecDeque<Vec<u8>>) -> Option<Value> {
    Some(match event {
        RoomEvent::Send(bytes) => {
            outbox.push_back(bytes);
            return None;
        }
        RoomEvent::Admitted => json!({ "kind": "admitted" }),
        RoomEvent::Refused(reason) => json!({ "kind": "refused", "reason": refusal_word(reason) }),
        RoomEvent::Owner(name) => json!({ "kind": "owner", "name": name }),
        RoomEvent::Record(record) => json!({
            "kind": "record",
            "name": record.name,
            "fingerprint": record.connector.fingerprint(),
            "lanSpki": record.lan_spki_sha256.map(|h| hex(&h)),
        }),
        RoomEvent::RecordStored => json!({ "kind": "stored" }),
        RoomEvent::ChannelReady => json!({ "kind": "ready" }),
        RoomEvent::Message(text) => json!({ "kind": "message", "text": text }),
        RoomEvent::ChannelEnded(word) => json!({ "kind": "ended", "word": word.word() }),
        RoomEvent::Heads(heads) => json!({ "kind": "heads", "heads": heads }),
    })
}

/// One machine room connection and its channel to the connector.
#[wasm_bindgen]
pub struct WasmMachineRoom {
    room: MachineRoom,
    outbox: VecDeque<Vec<u8>>,
}

impl WasmMachineRoom {
    fn events(&mut self, events: Vec<RoomEvent>) -> String {
        let shown: Vec<Value> = events
            .into_iter()
            .filter_map(|e| room_event(e, &mut self.outbox))
            .collect();
        Value::Array(shown).to_string()
    }

    fn wrap(room: MachineRoom, events: Vec<RoomEvent>) -> Self {
        let mut me = Self {
            room,
            outbox: VecDeque::new(),
        };
        let _ = me.events(events);
        me
    }
}

#[wasm_bindgen]
impl WasmMachineRoom {
    /// A connection of the device `identity` (64 bytes of seed) to the machine room `room` (16
    /// bytes) on the cloud `url`, named `client_name` inside the channel; `genesis_hex` is the
    /// room's pin from the devices list (64 hex; empty for an entry without one, which opens no
    /// channel) and `heads_json` the heads this device accepted last (a JSON array of 64 hex,
    /// from the last `heads` event). `None` for bytes of another length or an address that is
    /// not one. The `Hello` waits in the outbox.
    #[must_use]
    pub fn connect(
        identity_seed: &[u8],
        room: &[u8],
        url: &str,
        client_name: &str,
        genesis_hex: &str,
        heads_json: &str,
        now: f64,
    ) -> Option<WasmMachineRoom> {
        let keys = identity(identity_seed)?;
        let room = RoomId(room.try_into().ok()?);
        let url = normalize_server_address(url)?;
        let pin = room_pin(genesis_hex, heads_json);
        let (room, events) = MachineRoom::start(keys, room, &url, client_name, pin, millis(now));
        Some(Self::wrap(room, events))
    }

    /// Links the room to the account `account` (16 bytes) as `machine` once admitted as an
    /// admin; the page sends that account's ticket frame before the outbox (UX review S1).
    pub fn link_to_account(&mut self, account: &[u8]) {
        if let Ok(account) = <[u8; 16]>::try_from(account) {
            self.room.link_to_account(account);
        }
    }

    /// The next bytes for the socket, oldest first.
    pub fn next_send(&mut self) -> Option<Vec<u8>> {
        self.outbox.pop_front()
    }

    /// One message from the socket; the events as JSON.
    pub fn receive(&mut self, bytes: &[u8], now: f64) -> String {
        let events = self.room.receive(bytes, millis(now));
        self.events(events)
    }

    /// Opens the channel to the connector with 32 bytes of fresh entropy.
    pub fn open_channel(&mut self, now: f64, entropy: &[u8]) -> String {
        let Ok(ephemeral) = <[u8; 32]>::try_from(entropy) else {
            return "[]".into();
        };
        let events = self.room.open_channel(millis(now), ephemeral);
        self.events(events)
    }

    /// One connector frame (its JSON text) into the channel; `priority` for Stop and Pause.
    pub fn send_message(&mut self, text: &str, priority: bool) -> String {
        let events = self.room.send_message(text, priority);
        self.events(events)
    }

    /// The connector is behind this device's keyring (`KeyringBehind`, criterion 75): the
    /// `KeyringEntries` frame with every entry this device holds.
    pub fn send_keyring_entries(&mut self) -> String {
        let message = Message::KeyringEntries {
            entries: self.room.entries_hex(),
        };
        let Ok(text) = curvyo_connector_core::encode(&message) else {
            return "[]".into();
        };
        let events = self.room.send_message(&text, false);
        self.events(events)
    }

    /// An owner's switch-over after a rotation (criterion 80 v): `next_hex` the connector's
    /// next identity as `Welcome.cloud.rotation_next` carries it (128 hex), `lan_spki_hex` its
    /// TLS key hash (64 hex, empty for none), 24 bytes of fresh nonce. Nothing for a member or
    /// text that is not such hex.
    pub fn move_connector(&mut self, next_hex: &str, lan_spki_hex: &str, nonce: &[u8]) -> String {
        let next = unhex(next_hex)
            .and_then(|b| <[u8; 64]>::try_from(b).ok())
            .map(|b| curvyo_crypto_core::Identity::from_bytes(&b));
        let lan = if lan_spki_hex.is_empty() {
            Some(None)
        } else {
            unhex(lan_spki_hex)
                .and_then(|b| <[u8; 32]>::try_from(b).ok())
                .map(Some)
        };
        let (Some(next), Some(lan), Ok(nonce)) = (next, lan, <[u8; 24]>::try_from(nonce)) else {
            return "[]".into();
        };
        let events = self.room.move_connector(next, lan, nonce);
        self.events(events)
    }

    /// Closes the channel.
    pub fn close_channel(&mut self) -> String {
        let events = self.room.close_channel();
        self.events(events)
    }

    /// The passing time.
    pub fn tick(&mut self, now: f64) -> String {
        let events = self.room.tick(millis(now));
        self.events(events)
    }

    /// Whether the relay admitted this device.
    #[must_use]
    pub fn admitted(&self) -> bool {
        self.room.is_admitted()
    }

    /// Whether a channel is open or opening.
    #[must_use]
    pub fn has_channel(&self) -> bool {
        self.room.has_channel()
    }

    /// Whether the channel is authenticated.
    #[must_use]
    pub fn channel_ready(&self) -> bool {
        self.room.channel_ready()
    }

    /// This device's role in the room: `owner`, `member` or empty (not in the keyring).
    #[must_use]
    pub fn role(&self) -> String {
        match self.room.role() {
            Some(Role::Admin) => "owner".into(),
            Some(_) => "member".into(),
            None => String::new(),
        }
    }

    /// Whether the record's connector is still in the room (it left: "Enrolled elsewhere").
    #[must_use]
    pub fn connector_in_room(&self) -> bool {
        self.room.connector_in_room()
    }
}

/// One enrolment from the code to the welcome.
#[wasm_bindgen]
pub struct WasmMachineEnrol {
    enrol: MachineEnrol,
    outbox: VecDeque<Vec<u8>>,
    close: bool,
    /// The founded room, its epoch 0 key (overwritten on drop) and its genesis hash.
    founded: Option<(RoomId, zeroize::Zeroizing<[u8; 32]>, EntryHash)>,
}

impl WasmMachineEnrol {
    fn events(&mut self, events: Vec<EnrolEvent>) -> String {
        let mut shown = Vec::new();
        for event in events {
            shown.push(match event {
                EnrolEvent::Send(bytes) => {
                    self.outbox.push_back(bytes);
                    continue;
                }
                EnrolEvent::Close => {
                    self.close = true;
                    continue;
                }
                EnrolEvent::Compare {
                    name,
                    fingerprint,
                    words,
                } => json!({ "kind": "compare", "name": name, "fingerprint": fingerprint, "words": words }),
                EnrolEvent::WrongCode { tries_left } => {
                    json!({ "kind": "wrongCode", "triesLeft": tries_left })
                }
                EnrolEvent::Enrolled => json!({ "kind": "enrolled" }),
                EnrolEvent::Failed(word) => json!({ "kind": "failed", "word": word }),
            });
        }
        Value::Array(shown).to_string()
    }
}

#[wasm_bindgen]
impl WasmMachineEnrol {
    /// Joins `code` on the cloud `server` as the device `identity_seed` named `label`, with 32
    /// bytes of fresh entropy; `None` for a code or address that is not one.
    #[must_use]
    pub fn join(
        server: &str,
        code: &str,
        identity_seed: &[u8],
        label: &str,
        entropy: &[u8],
    ) -> Option<WasmMachineEnrol> {
        let keys = identity(identity_seed)?;
        let entropy: [u8; 32] = entropy.try_into().ok()?;
        let (enrol, events) = MachineEnrol::join(server, code, keys, label, entropy)?;
        let mut me = Self {
            enrol,
            outbox: VecDeque::new(),
            close: false,
            founded: None,
        };
        let _ = me.events(events);
        Some(me)
    }

    /// The connector's slot the code names (the page counts wrong codes per slot).
    #[must_use]
    pub fn slot(&self) -> u16 {
        self.enrol.slot()
    }

    /// The wrong codes this device typed for this slot before this try.
    pub fn count_wrong_before(&mut self, wrong: u8) {
        self.enrol.count_wrong_before(wrong);
    }

    /// The next bytes for the pairing socket.
    pub fn next_send(&mut self) -> Option<Vec<u8>> {
        self.outbox.pop_front()
    }

    /// Whether the pairing socket is to be closed (after the outbox is drained).
    #[must_use]
    pub fn wants_close(&self) -> bool {
        self.close
    }

    /// One message of the pairing socket.
    pub fn receive(&mut self, bytes: &[u8]) -> String {
        let events = self.enrol.receive(bytes);
        self.events(events)
    }

    /// The pairing socket closed.
    pub fn closed(&mut self) -> String {
        let events = self.enrol.closed();
        self.events(events)
    }

    /// Words differ, Escape or Close.
    pub fn cancel(&mut self) -> String {
        let events = self.enrol.cancel();
        self.events(events)
    }

    /// The maker pressed Pair: founds the machine room with 104 bytes of fresh entropy (room 16,
    /// epoch key 32, wrap 32, nonce 24) and returns the room session that writes it on its own
    /// socket to `url` as `client_name`; `None` before the comparison.
    pub fn pair(
        &mut self,
        entropy: &[u8],
        identity_seed: &[u8],
        url: &str,
        client_name: &str,
        now: f64,
    ) -> Option<WasmMachineRoom> {
        if entropy.len() != 104 {
            return None;
        }
        let entropy = FoundingEntropy {
            room: entropy[..16].try_into().ok()?,
            epoch_key: entropy[16..48].try_into().ok()?,
            wrap: entropy[48..80].try_into().ok()?,
            nonce: entropy[80..104].try_into().ok()?,
        };
        let keys = identity(identity_seed)?;
        let url = normalize_server_address(url)?;
        let founded = self.enrol.pair(&entropy)?;
        let genesis = founded.founding.genesis.try_hash().ok()?;
        self.founded = Some((founded.room, founded.epoch_key.clone(), genesis));
        let (room, events) = MachineRoom::found(
            keys,
            founded.room,
            &url,
            client_name,
            founded.founding,
            millis(now),
        );
        Some(WasmMachineRoom::wrap(room, events))
    }

    /// The founded room's id as 32 hex characters (empty before Pair).
    #[must_use]
    pub fn room_hex(&self) -> String {
        self.founded
            .as_ref()
            .map(|(room, _, _)| hex(&room.0))
            .unwrap_or_default()
    }

    /// The founded room's genesis entry hash as 64 hex characters, the pin the devices list
    /// keeps for it (empty before Pair).
    #[must_use]
    pub fn genesis_hex(&self) -> String {
        self.founded
            .as_ref()
            .map(|(_, _, genesis)| hex(&genesis.0))
            .unwrap_or_default()
    }

    /// The founded room's epoch 0 key, for this device's key store (empty before Pair).
    #[must_use]
    pub fn epoch_key(&self) -> Vec<u8> {
        self.founded
            .as_ref()
            .map(|(_, key, _)| key.to_vec())
            .unwrap_or_default()
    }

    /// The founded room took the record: the welcome goes to the connector.
    pub fn welcome(&mut self) -> String {
        let events = self.enrol.welcome();
        self.events(events)
    }
}

/// The messages that send `text` as the job `job_id` (a UUID) called `name` through a channel,
/// as a JSON array of their texts ([`crate::machine_job::job_texts`]); `tools_json` is a
/// canonical job's tool table, absent for any other job.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)] // wasm-bindgen takes an optional string by value
pub fn machine_job_messages(
    job_id: &str,
    name: &str,
    text: &str,
    dialect: &str,
    mode: &str,
    step_um: Option<u32>,
    tools_json: Option<String>,
) -> String {
    crate::machine_job::job_texts(
        job_id,
        name,
        text,
        dialect,
        mode,
        step_um,
        tools_json.as_deref().unwrap_or(""),
    )
}

/// What Send job... does with a picked file (`specs/bkdk` S1b-C30, S1b-C31): JSON `{"kind":
/// "plain"}`, `{"kind":"canonical"}` or `{"kind":"refused","text":...}`; `canonical` is the
/// connector's `formats.canonical` of the machine in `Machines` as a JSON array, absent when it named none.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)] // wasm-bindgen takes an optional string by value
pub fn machine_file_check(text: &str, canonical: Option<String>) -> String {
    crate::machine_job::file_check(text, canonical.as_deref().unwrap_or(""))
}
