//! The `wasm-bindgen` surface of a browser restoring its devices from a recovery code
//! (`specs/yccg-cloud` criterion 31): the record read, then the rooms behind one transport port.

use curvyo_crypto_core::DocumentId;
use curvyo_sync_core::{RecoveryCodeError, RefusalReason};
use curvyo_ui_core::cloud_access_text::Who;
use curvyo_ui_core::devices_text as devices_texts;
use curvyo_ui_core::recovery_code_text as texts;
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

use crate::recovery_restore_glue::{RecoveryRestoreGlue, Stage};
use crate::session::{TransportAction, hex, unhex};
use crate::wasm_devices::cloud_arguments;
use crate::wasm_recovery_code::millis;
use crate::wasm_sync::SyncAction;

/// A browser restoring its devices from a recovery code.
#[wasm_bindgen]
pub struct WasmRecoveryRestore {
    glue: RecoveryRestoreGlue,
}

#[wasm_bindgen]
impl WasmRecoveryRestore {
    /// A restore with the typed `code` of this browser's `identity` (the 64 secret bytes the
    /// page keeps, as `WasmDeviceGroup.join` takes them) named `label` on `server`;
    /// `paired_room` is the browser's group room (hex) or empty. `pool` is 64 random bytes.
    /// `undefined` for a text that is no code or a bad argument. The code, the identity and the
    /// pool arrive as copies in wasm memory that this call owns and wipes before it returns
    /// (architect follow-up b4a F1); the page zero-fills its own byte arrays.
    #[must_use]
    #[allow(clippy::too_many_arguments)] // The host's bytes cross as flat arguments (ADR 0001 §5).
    #[allow(clippy::needless_pass_by_value)] // Owned, so the copies can be wiped.
    pub fn open(
        code: String,
        identity: Vec<u8>,
        label: &str,
        server: &str,
        paired_room: &str,
        pool: Vec<u8>,
        peer: u64,
        now: f64,
    ) -> Option<WasmRecoveryRestore> {
        let code = Zeroizing::new(code);
        let identity = Zeroizing::new(identity);
        let pool = Zeroizing::new(pool);
        let identity = Zeroizing::new(<[u8; 64]>::try_from(identity.as_slice()).ok()?);
        let pool: [u8; 64] = pool.as_slice().try_into().ok()?;
        let server = curvyo_sync_core::normalize_server_address(server)?;
        curvyo_sync_core::check_encrypted(&server).ok()?;
        let paired = unhex::<16>(paired_room).map(DocumentId);
        RecoveryRestoreGlue::new(
            &code,
            &identity,
            label,
            &server,
            paired,
            pool,
            peer,
            millis(now),
        )
        .ok()
        .map(|glue| Self { glue })
    }

    /// The read's first frame.
    #[must_use]
    pub fn first_frame(&self) -> Vec<u8> {
        self.glue.read_first_frame()
    }

    /// One frame of the read; the answer to send.
    pub fn receive(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        self.glue.read_receive(bytes)
    }

    /// The read's socket ended.
    pub fn closed(&mut self) {
        self.glue.read_closed();
    }

    /// Whether the read ended.
    #[must_use]
    pub fn finished(&self) -> bool {
        self.glue.read_finished()
    }

    /// The read's end as JSON: `{"kind":"ok"}` or `{"kind": <error kind>, "text"}`.
    pub fn take_outcome(&mut self) -> String {
        self.glue.read_done();
        match self.glue.error() {
            None => serde_json::json!({ "kind": "ok" }).to_string(),
            Some(error) => {
                let kind = error_kind(error);
                serde_json::json!({ "kind": kind, "text": restore_text(kind) }).to_string()
            }
        }
    }

    /// `reading`, `group`, `workspaces`, `done` or `failed`.
    #[must_use]
    pub fn stage(&self) -> String {
        match self.glue.stage() {
            Stage::Reading => "reading",
            Stage::Group => "group",
            Stage::Workspaces => "workspaces",
            Stage::Done => "done",
            Stage::Failed => "failed",
        }
        .to_owned()
    }

    /// Why the restore failed, as a kind word; empty while it did not.
    #[must_use]
    pub fn error_kind(&self) -> String {
        self.glue
            .error()
            .map(error_kind)
            .unwrap_or_default()
            .to_owned()
    }

    /// The sentence for the failure, empty while there is none.
    #[must_use]
    pub fn error_text(&self) -> String {
        self.glue
            .error()
            .map(|error| restore_text(error_kind(error)).to_owned())
            .unwrap_or_default()
    }

    /// Workspaces left without this browser once the restore is `done`.
    #[must_use]
    pub fn waiting(&self) -> u32 {
        u32::try_from(self.glue.waiting()).unwrap_or(u32::MAX)
    }

    /// The group room (hex) this browser joins, once the record was read.
    #[must_use]
    pub fn group_room(&self) -> String {
        self.glue
            .group_room()
            .map(|room| hex(&room.0))
            .unwrap_or_default()
    }

    /// Bumped whenever the stage changes.
    #[must_use]
    pub fn revision(&self) -> u32 {
        self.glue.revision()
    }

    /// The page gives up: the keys go now, the workspaces left count as waiting.
    pub fn give_up(&mut self) {
        self.glue.give_up();
    }

    /// What the next connection presents (as the device group's `sync_prepare`).
    pub fn sync_prepare(&mut self, who: &str, account: &[u8], ticket: &[u8], link: &str) {
        let (who, ticket, _): (Who, _, _) = cloud_arguments(who, account, ticket, link);
        self.glue.prepare(who, ticket);
    }

    /// The next transport action.
    pub fn sync_next_action(&mut self) -> Option<SyncAction> {
        self.glue.next_action().map(|action| match action {
            TransportAction::Connect(address) => SyncAction {
                kind: "connect".to_owned(),
                address,
                bytes: Vec::new(),
            },
            TransportAction::Send(bytes) => SyncAction {
                kind: "send".to_owned(),
                address: String::new(),
                bytes,
            },
            TransportAction::Close => SyncAction {
                kind: "close".to_owned(),
                address: String::new(),
                bytes: Vec::new(),
            },
        })
    }

    /// The socket opened.
    pub fn sync_connected(&mut self, now: f64) {
        self.glue.connected(millis(now));
    }

    /// The socket closed or did not open.
    pub fn sync_disconnected(&mut self, now: f64) {
        self.glue.disconnected(millis(now));
    }

    /// A message arrived.
    pub fn sync_received(&mut self, bytes: &[u8], now: f64) {
        self.glue.received(bytes, millis(now));
    }

    /// The timer.
    pub fn sync_tick(&mut self, now: f64) {
        self.glue.tick(millis(now));
    }

    /// The network is back.
    pub fn sync_network_back(&mut self, now: f64) {
        self.glue.network_back(millis(now));
    }
}

fn error_kind(error: &RecoveryCodeError) -> &'static str {
    match error {
        RecoveryCodeError::NoBackupForCode
        | RecoveryCodeError::OtherServer(_)
        | RecoveryCodeError::NotAdmin
        | RecoveryCodeError::Frozen => "no-backup",
        RecoveryCodeError::AlreadyPaired => "in-group",
        RecoveryCodeError::Damaged => "damaged",
        RecoveryCodeError::Refused(RefusalReason::LoginRequired) => "login-required",
        RecoveryCodeError::Refused(RefusalReason::AccountDisabled) => "account-disabled",
        RecoveryCodeError::Refused(_) | RecoveryCodeError::Failed => "failed",
    }
}

pub(crate) fn restore_text(kind: &str) -> &'static str {
    match kind {
        "no-backup" => texts::NO_BACKUP_FOR_CODE,
        "in-group" => texts::IN_GROUP,
        "damaged" => texts::CODE_DAMAGED,
        "login-required" => texts::LOGIN_FIRST,
        "account-disabled" => devices_texts::NOT_CONNECTED,
        "timeout" => texts::RESTORE_TIMEOUT,
        _ => texts::NOT_CONNECTED,
    }
}
