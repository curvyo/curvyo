//! The writes of Make, New and Remove on the device group's recovery member (ADR zway decision 4,
//! `ux-notes.md` 17.2 and 17.3): a group admin that is not a device, with its own devices-list
//! entry.

use curvyo_crypto_core::{BackupId, BackupWriteKey, Identity, MemberId};
use curvyo_document_core::RecoveryCodeEntry;
use curvyo_sync_core::{
    RecoveryCodeError, SessionError, may_make_recovery_code, recovery_code_admission,
    recovery_code_removals, recovery_codes_before_leave,
};
use curvyo_ui_core::cloud_access_text::day_text;
use curvyo_ui_core::devices_text as device_texts;
use curvyo_ui_core::recovery_code_text as texts;

use super::DeviceGroupGlue;
use crate::session::hex;

/// One Recovery code row of My devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryRow {
    /// The recovery member.
    pub member: MemberId,
    /// Line 2: "Made 15 Dec 2026" or "Used 16 Dec 2026 for Firefox".
    pub line: String,
    /// The row's accessible name.
    pub name: String,
}

impl DeviceGroupGlue {
    /// Every member the list marks as a recovery code, member of the keyring or not.
    pub(super) fn recovery_listed(&self) -> Vec<MemberId> {
        self.list
            .recovery_codes()
            .into_iter()
            .map(|entry| MemberId(entry.member))
            .collect()
    }

    /// Remembers every listed recovery code, so that its admission and removal are never told as a
    /// device's, also once its list entry is gone.
    pub(super) fn note_codes(&mut self) {
        for code in self.recovery_listed() {
            if !self.codes_seen.contains(&code) {
                self.codes_seen.push(code);
            }
        }
    }

    /// Tells the added members whose list entry arrived: a recovery code is no device, any other
    /// one is named by its entry.
    pub(super) fn settle_added(&mut self) {
        let waiting = std::mem::take(&mut self.pending_added);
        for member in waiting {
            if self.codes_seen.contains(&member) {
                continue;
            }
            if self.list.device(&member.0).is_none() {
                self.pending_added.push(member);
                continue;
            }
            let label = self.label_of(&member);
            self.notices
                .push_back(device_texts::device_added_notice(&label));
        }
    }

    /// The recovery codes that are members of the group now.
    #[must_use]
    pub fn recovery_members(&self) -> Vec<MemberId> {
        let Some(keyring) = self.client.keyring() else {
            return Vec::new();
        };
        self.recovery_listed()
            .into_iter()
            .filter(|member| keyring.role(member).is_some())
            .collect()
    }

    /// The rows under the device list, days in the zone `offset_minutes` east of UTC.
    #[must_use]
    pub fn recovery_rows(&self, offset_minutes: i32) -> Vec<RecoveryRow> {
        let day = |seconds: u64| {
            let shifted = i64::try_from(seconds).unwrap_or(0) + i64::from(offset_minutes) * 60;
            day_text(u64::try_from(shifted).unwrap_or(0))
        };
        let members = self.recovery_members();
        self.list
            .recovery_codes()
            .into_iter()
            .filter(|entry| members.contains(&MemberId(entry.member)))
            .map(|entry| {
                let code = entry.recovery_code.unwrap_or_default();
                let made = code.made.map(&day).unwrap_or_default();
                let used = code.used.map(&day).map(|used_day| {
                    let device = code
                        .used_for
                        .and_then(|member| self.list.label(&member))
                        .unwrap_or_else(|| curvyo_ui_core::devices_text::UNNAMED_DEVICE.to_owned());
                    (used_day, device)
                });
                let line = match &used {
                    Some((used_day, device)) => texts::used_line(used_day, device),
                    None => texts::made_line(&made),
                };
                let name =
                    texts::row_name(&made, used.as_ref().map(|(d, n)| (d.as_str(), n.as_str())));
                RecoveryRow {
                    member: MemberId(entry.member),
                    line,
                    name,
                }
            })
            .collect()
    }

    /// Whether this device may make or renew the code now.
    ///
    /// # Errors
    /// `NotAdmin`, `Frozen` (also before the keyring is known: `NotAdmin`).
    pub fn may_make_recovery_code(&self) -> Result<(), RecoveryCodeError> {
        let keyring = self.client.keyring().ok_or(RecoveryCodeError::NotAdmin)?;
        may_make_recovery_code(keyring, self.client.me())
    }

    /// Admits the recovery identity as an admin with its list entry (Make or Save again with the
    /// same code: nothing is written twice).
    ///
    /// # Errors
    /// `Offline` (nothing written), `NotAdmin`, `NotAMember`.
    pub fn admit_recovery(
        &mut self,
        identity: Identity,
        entry: RecoveryCodeEntry,
    ) -> Result<(), SessionError> {
        let keyring = self.client.keyring().ok_or(SessionError::NotAMember)?;
        if let Some(action) = recovery_code_admission(keyring, identity) {
            let curvyo_sync_core::DeviceAction::Add { identity, role } = action else {
                return Ok(());
            };
            self.client.add_member(identity, role)?;
        }
        let _ = self
            .list
            .set_recovery_code(identity.member.0, texts::ROW_LABEL, entry);
        self.note_codes();
        self.files_changed = true;
        self.export_list();
        self.bump();
        self.pump();
        Ok(())
    }

    /// The recovery members to take out after a new code `keep` was saved (`keep` `None`: all of
    /// them, Remove), those that were members when the form opened (`at_open`). Their records
    /// are queued for [`take_record_delete`](Self::take_record_delete) and their list entries
    /// dropped; one `NewEpoch` follows the removals.
    ///
    /// # Errors
    /// `Offline` (nothing written), `NotAdmin`.
    pub fn remove_recovery(
        &mut self,
        at_open: &[MemberId],
        keep: Option<MemberId>,
    ) -> Result<usize, SessionError> {
        let keyring = self.client.keyring().ok_or(SessionError::NotAMember)?;
        let members = recovery_code_removals(keyring, at_open, keep);
        self.take_out(&members)
    }

    /// The recovery codes to take out before this device leaves as the last one.
    ///
    /// # Errors
    /// As [`remove_recovery`](Self::remove_recovery).
    pub fn remove_recovery_before_leave(&mut self) -> Result<usize, SessionError> {
        let listed = self.recovery_listed();
        let keyring = self.client.keyring().ok_or(SessionError::NotAMember)?;
        let members = recovery_codes_before_leave(keyring, self.client.me(), &listed);
        self.take_out(&members)
    }

    fn take_out(&mut self, members: &[MemberId]) -> Result<usize, SessionError> {
        if members.is_empty() {
            return Ok(0);
        }
        let writers: Vec<BackupWriteKey> = members
            .iter()
            .filter_map(|member| {
                let code = self.list.device(&member.0)?.recovery_code?;
                Some(BackupWriteKey::from_parts(
                    BackupId(code.backup_id?),
                    &code.backup_write?,
                ))
            })
            .collect();
        self.note_codes();
        self.client.remove_members(members)?;
        for member in members {
            let _ = self.list.remove_device(&member.0);
        }
        self.recovery_deletes.extend(writers);
        self.files_changed = true;
        self.export_list();
        self.bump();
        self.pump();
        Ok(members.len())
    }

    /// The next record of a removed recovery code to delete (a [`BackupExchange`] with its write
    /// key), once.
    ///
    /// [`BackupExchange`]: curvyo_sync_core::BackupExchange
    pub fn take_record_delete(&mut self) -> Option<BackupWriteKey> {
        self.recovery_deletes.pop()
    }

    /// The write keys of the listed recovery records, for linking them to the signed-in account.
    #[must_use]
    pub fn recovery_writers(&self) -> Vec<BackupWriteKey> {
        self.list
            .recovery_codes()
            .into_iter()
            .filter_map(|entry| {
                let code = entry.recovery_code?;
                Some(BackupWriteKey::from_parts(
                    BackupId(code.backup_id?),
                    &code.backup_write?,
                ))
            })
            .collect()
    }

    /// Records that a restore with the recovery member `recovery` added `device` at `now` (Unix
    /// seconds): the devices list's "Used ... for ..." (criterion 31).
    pub fn mark_recovery_used(&mut self, recovery: MemberId, device: MemberId, now: u64) {
        let _ = self.list.mark_recovery_code_used(recovery.0, now, device.0);
        self.files_changed = true;
        self.export_list();
        self.bump();
        self.pump();
    }

    /// Whether every write of this session reached the relay and was acknowledged.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.client.waiting() == 0 && self.list_acked()
    }

    /// The listed recovery entry of `member` as hex, for tests and the view.
    #[must_use]
    pub fn recovery_hex(&self) -> Vec<String> {
        self.recovery_members().iter().map(|m| hex(&m.0)).collect()
    }
}
