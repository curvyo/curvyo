//! The room probe's `wasm-bindgen` surface (ADR 7xv5 decision 4): the page opens a socket to the
//! typed `wss://` address through `openRelaySocket`, carries the frames and reads the verdict.
//! The probe's rules are `curvyo_sync_core::RoomProbe`'s; this file only moves bytes.

use std::collections::VecDeque;

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{ProbeVerdict, RoomId, RoomProbe};
use wasm_bindgen::prelude::*;

use crate::session::unhex;

/// One probe of one server for one room.
#[wasm_bindgen]
pub struct WasmRoomProbe {
    probe: RoomProbe,
    outbox: VecDeque<Vec<u8>>,
}

#[wasm_bindgen]
impl WasmRoomProbe {
    /// A probe for `room` (hex) with this device's `identity` (64 bytes) and the `keyring.log` it
    /// stores for the room; `undefined` for a bad argument or a log without a genesis.
    #[must_use]
    pub fn create(room: &str, identity: &[u8], keyring_log: &[u8]) -> Option<WasmRoomProbe> {
        let identity: [u8; 64] = identity.try_into().ok()?;
        let probe = RoomProbe::new(
            RoomId(unhex(room)?),
            IdentityKeys::from_entropy(&identity),
            keyring_log,
        )
        .ok()?;
        Some(Self {
            probe,
            outbox: VecDeque::new(),
        })
    }

    /// The first message, once the socket is open.
    #[must_use]
    pub fn first_frame(&self) -> Vec<u8> {
        self.probe.first_frame()
    }

    /// One received message; what to send in answer comes out of `take_frame`.
    pub fn receive(&mut self, bytes: &[u8]) {
        self.outbox.extend(self.probe.receive(bytes));
    }

    /// The next message to send, `undefined` when there is none.
    pub fn take_frame(&mut self) -> Option<Vec<u8>> {
        self.outbox.pop_front()
    }

    /// Whether the page must open a new socket and send `first_frame` again (a relay older than
    /// protocol 5 refused the first `Hello`); `true` once.
    pub fn take_restart(&mut self) -> bool {
        self.probe.take_restart()
    }

    /// The socket closed or did not open.
    pub fn closed(&mut self) {
        self.probe.closed();
    }

    /// `same-cloud`, `not-held`, `removed`, `not-curvyo` or `unanswered`; empty while the probe
    /// still waits (the 30 s limit is the page's).
    #[must_use]
    pub fn verdict(&self) -> String {
        match self.probe.verdict() {
            None => "",
            Some(ProbeVerdict::SameCloud) => "same-cloud",
            Some(ProbeVerdict::NotHeld) => "not-held",
            Some(ProbeVerdict::Removed) => "removed",
            Some(ProbeVerdict::NotCurvyo) => "not-curvyo",
            Some(ProbeVerdict::Unanswered) => "unanswered",
        }
        .to_owned()
    }
}
