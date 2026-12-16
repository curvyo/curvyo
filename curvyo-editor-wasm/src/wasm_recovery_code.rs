//! The `wasm-bindgen` surface of the recovery code on a device group (ADR zway decision 4,
//! `specs/yccg-cloud` criteria 31 to 33): making, renewing, removing and linking its record.
//! The page carries sockets, entropy and the clock; every rule and byte is Rust's. The restore is
//! in `wasm_recovery_restore.rs`, the words in `wasm_recovery_code_words.rs`.

use curvyo_crypto_core::{
    BackupId, BackupKeys, BackupWriteKey, DocumentId, MemberId, RecoveryCode,
};
use curvyo_document_core::RecoveryCodeEntry;
use curvyo_sync_core::{BackupExchange, ClientFrame, Millis, RecoveryCodeError, TicketBytes};
use curvyo_ui_core::recovery_code_text as texts;
use wasm_bindgen::prelude::*;

use crate::session::{hex, unhex};
use crate::wasm_backup::WasmKeyBackup;
use crate::wasm_devices::WasmDeviceGroup;

pub(crate) fn millis(now: f64) -> Millis {
    // Date.now() is a whole number of milliseconds well inside u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Millis(now.max(0.0) as u64)
}

/// The `Ticket` frame a ticketed backup connection starts with (the ticket is 32 bytes).
#[wasm_bindgen]
#[must_use]
pub fn ticket_frame(ticket: &[u8]) -> Vec<u8> {
    <[u8; 32]>::try_from(ticket).map_or_else(
        |_| Vec::new(),
        |ticket| {
            ClientFrame::Ticket {
                ticket: TicketBytes(ticket),
            }
            .encode()
        },
    )
}

/// The 80 bytes the browser keeps of a passkey record (`id` then the write entropy) so it can
/// link, replace and delete it without asking the passkey; never enough to read it.
#[wasm_bindgen]
#[must_use]
pub fn key_backup_writer_bytes(prf: &[u8]) -> Vec<u8> {
    let Ok(prf) = <[u8; 32]>::try_from(prf) else {
        return Vec::new();
    };
    let keys = BackupKeys::derive(&prf);
    writer_bytes(keys.writer())
}

fn writer_bytes(writer: &BackupWriteKey) -> Vec<u8> {
    let mut out = writer.id().0.to_vec();
    out.extend_from_slice(writer.entropy().as_slice());
    out
}

fn writer_from(bytes: &[u8]) -> Option<BackupWriteKey> {
    let id: [u8; 16] = bytes.get(..16)?.try_into().ok()?;
    let write: [u8; 64] = bytes.get(16..80)?.try_into().ok()?;
    Some(BackupWriteKey::from_parts(BackupId(id), &write))
}

#[wasm_bindgen]
impl WasmKeyBackup {
    /// Links the stored passkey record (`keys`: [`key_backup_writer_bytes`]) to `account` (16
    /// bytes); sent after a `Ticket`.
    #[must_use]
    pub fn link_stored(keys: &[u8], account: &[u8]) -> Option<WasmKeyBackup> {
        Some(Self::from_exchange(BackupExchange::link(
            writer_from(keys)?,
            account.try_into().ok()?,
        )))
    }

    /// Deletes the stored passkey record without the passkey.
    #[must_use]
    pub fn delete_stored(keys: &[u8]) -> Option<WasmKeyBackup> {
        Some(Self::from_exchange(BackupExchange::delete_with(
            writer_from(keys)?,
        )))
    }
}

/// One make, renew or removal of the recovery code, open on the form.
#[wasm_bindgen]
pub struct WasmRecoveryMake {
    code: RecoveryCode,
    at_open: Vec<MemberId>,
}

#[wasm_bindgen]
impl WasmRecoveryMake {
    /// Draws the code from 16 bytes of the OS random source and notes the recovery members
    /// the group has now. `undefined` for entropy of another length.
    #[must_use]
    pub fn open(group: &WasmDeviceGroup, entropy: &[u8]) -> Option<WasmRecoveryMake> {
        let entropy: [u8; 16] = entropy.try_into().ok()?;
        Some(Self {
            code: RecoveryCode::from_entropy(entropy),
            at_open: group.glue.recovery_members(),
        })
    }

    /// The code as shown and copied: 5-5-5-5-6 groups.
    #[must_use]
    pub fn grouped(&self) -> String {
        self.code.grouped().to_string()
    }

    /// Whether `typed` is this code (any grouping, case and separators), in constant time.
    #[must_use]
    pub fn matches(&self, typed: &str) -> bool {
        RecoveryCode::parse(typed).is_ok_and(|typed| typed.ct_eq(&self.code))
    }

    /// Whether a code existed when the form opened (the sentence of New).
    #[must_use]
    pub fn replaces(&self) -> bool {
        !self.at_open.is_empty()
    }

    /// The record's put: sealed with `nonce` (24 bytes) for `group`'s room and server.
    #[must_use]
    pub fn record_put(&self, group: &WasmDeviceGroup, nonce: &[u8]) -> Option<WasmKeyBackup> {
        let keys = self.code.keys();
        let record = keys
            .seal_record(
                DocumentId(unhex(&group.room())?),
                &group.server(),
                nonce.try_into().ok()?,
            )
            .ok()?;
        Some(WasmKeyBackup::from_exchange(BackupExchange::put_sealed(
            keys.backup().writer().clone(),
            record,
        )))
    }

    /// The link of this code's record to `account`, sent after a `Ticket`.
    #[must_use]
    pub fn record_link(&self, account: &[u8]) -> Option<WasmKeyBackup> {
        Some(WasmKeyBackup::from_exchange(BackupExchange::link(
            self.code.keys().backup().writer().clone(),
            account.try_into().ok()?,
        )))
    }

    /// Admits the recovery identity as an admin with its devices-list entry, `now` as the day
    /// it was made: `""`, or the sentence why not (nothing is written then).
    pub fn admit(&self, group: &mut WasmDeviceGroup, now: f64) -> String {
        let keys = self.code.keys();
        let writer = keys.backup().writer();
        let entry = RecoveryCodeEntry {
            made: Some(millis(now).unix_seconds()),
            used: None,
            used_for: None,
            backup_id: Some(writer.id().0),
            backup_write: Some(*writer.entropy()),
        };
        match group.glue.admit_recovery(keys.identity().identity(), entry) {
            Ok(()) => String::new(),
            Err(_) => texts::NOT_CONNECTED.to_owned(),
        }
    }

    /// New: takes out the codes that existed when the form opened, but not this one.
    pub fn remove_old(&self, group: &mut WasmDeviceGroup) -> String {
        let keep = self.code.keys().identity().identity().member;
        match group.glue.remove_recovery(&self.at_open, Some(keep)) {
            Ok(_) => String::new(),
            Err(_) => texts::NOT_CONNECTED.to_owned(),
        }
    }
}

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// Why this device cannot make a recovery code now: `""`, `not-admin` or `frozen`.
    #[must_use]
    pub fn recovery_refusal(&self) -> String {
        match self.glue.may_make_recovery_code() {
            Ok(()) => String::new(),
            Err(RecoveryCodeError::Frozen) => "frozen".to_owned(),
            Err(_) => "not-admin".to_owned(),
        }
    }

    /// Remove: takes out every recovery code (member, list entry; the records are queued for
    /// [`take_record_delete`](Self::take_record_delete)). `""` or the sentence why not.
    pub fn recovery_remove(&mut self) -> String {
        let all = self.glue.recovery_members();
        match self.glue.remove_recovery(&all, None) {
            Ok(_) => String::new(),
            Err(_) => texts::NOT_CONNECTED.to_owned(),
        }
    }

    /// Leave on the last device: takes the code out first. `""` (also when none exists) or
    /// the sentence why the device must not leave.
    pub fn recovery_remove_before_leave(&mut self) -> String {
        match self.glue.remove_recovery_before_leave() {
            Ok(_) => String::new(),
            Err(_) => texts::REMOVE_BEFORE_LEAVE_FAILED.to_owned(),
        }
    }

    /// Whether the group's changes all reached the relay (the list and the keyring).
    #[must_use]
    pub fn recovery_settled(&self) -> bool {
        self.glue.settled()
    }

    /// The deletion of the next removed code's record, once; sent after a `Ticket`.
    pub fn take_record_delete(&mut self) -> Option<WasmKeyBackup> {
        self.glue
            .take_record_delete()
            .map(|writer| WasmKeyBackup::from_exchange(BackupExchange::delete_with(writer)))
    }

    /// How many recovery records the list holds the write key of (to link).
    #[must_use]
    pub fn recovery_record_count(&self) -> u32 {
        u32::try_from(self.glue.recovery_writers().len()).unwrap_or(u32::MAX)
    }

    /// The link of the `index`th recovery record to `account`.
    #[must_use]
    pub fn recovery_record_link(&self, index: u32, account: &[u8]) -> Option<WasmKeyBackup> {
        let writer = self
            .glue
            .recovery_writers()
            .into_iter()
            .nth(usize::try_from(index).ok()?)?;
        Some(WasmKeyBackup::from_exchange(BackupExchange::link(
            writer,
            account.try_into().ok()?,
        )))
    }

    /// The id (hex) of the `index`th recovery record, for the once-per-session memory.
    #[must_use]
    pub fn recovery_record_id(&self, index: u32) -> String {
        self.glue
            .recovery_writers()
            .into_iter()
            .nth(usize::try_from(index).unwrap_or(usize::MAX))
            .map(|writer| hex(&writer.id().0))
            .unwrap_or_default()
    }
}
