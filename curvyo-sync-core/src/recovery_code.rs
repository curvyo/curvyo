//! The recovery code's keyring decisions (ADR zway decision 4, note 2026-12-15): what each of its
//! steps writes, as pure functions of replayed keyrings.
//!
//! The caller draws the code, carries the record exchange over a backup connection, opens room
//! sessions as the recovery identity and writes through [`ClientSession`](crate::ClientSession):
//! - **Make / Save:** [`may_make_recovery_code`], then put the record, then
//!   [`recovery_code_admission`] in the group room, then [`reconcile`] as any group device.
//! - **New / Remove:** [`recovery_code_removals`] by
//!   [`remove_members`](crate::ClientSession::remove_members) (removals and one `NewEpoch`), each
//!   old record deleted by [`BackupExchange::delete_with`] with its `backup_write`.
//! - **Leave on the last device:** [`recovery_codes_before_leave`] are removed first.
//! - **Restore:** [`RecoveryCodeRestore`], one step at a time; its keys go with it.

use curvyo_crypto_core::keyring::{Keyring, Role};
use curvyo_crypto_core::{DocumentId, Identity, IdentityKeys, MemberId, RecoveryCode};

use crate::devices::{DeviceAction, Plan, WorkspaceInput, reconcile};
use crate::frame::RefusalReason;
use crate::{BackupExchange, BackupOutcome, normalize_server_address};

/// Why a recovery code step does nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryCodeError {
    /// The group's admin set was restored (ADR 0040 decision 8): a third admin would make both
    /// earlier removals take effect and drop this device too.
    #[error("the device group is frozen")]
    Frozen,
    /// This device is no admin of the group.
    #[error("this device is no admin of the device group")]
    NotAdmin,
    /// No record for this code on this server, or its recovery member was removed or replaced:
    /// one answer for all of them (criterion 31a).
    #[error("this code does not work on this server")]
    NoBackupForCode,
    /// The record names another server (its address as stored).
    #[error("this code belongs to {0}")]
    OtherServer(String),
    /// This browser is in another device group already (`0096` criterion 36).
    #[error("this device is paired already")]
    AlreadyPaired,
    /// The relay sent a record that does not open, or a frame out of order.
    #[error("the record is damaged")]
    Damaged,
    /// The relay refused for another reason (a limit, a login).
    #[error("the relay refused: {0:?}")]
    Refused(RefusalReason),
    /// The connection ended before an answer; the step may be tried again.
    #[error("the connection ended")]
    Failed,
}

/// Whether this device may make or renew the group's code now: it is an admin and the group is
/// not frozen.
///
/// # Errors
/// [`RecoveryCodeError::NotAdmin`], [`RecoveryCodeError::Frozen`].
pub fn may_make_recovery_code(group: &Keyring, me: MemberId) -> Result<(), RecoveryCodeError> {
    if group.role(&me) != Some(Role::Admin) {
        return Err(RecoveryCodeError::NotAdmin);
    }
    if group.admin_set_restored() {
        return Err(RecoveryCodeError::Frozen);
    }
    Ok(())
}

/// The group keyring change that admits a new recovery identity as an admin; `None` when it is
/// a member already (Save pressed again with the same code).
#[must_use]
pub fn recovery_code_admission(group: &Keyring, recovery: Identity) -> Option<DeviceAction> {
    group
        .role(&recovery.member)
        .is_none()
        .then_some(DeviceAction::Add {
            identity: recovery,
            role: Role::Admin,
        })
}

/// The recovery members New or Remove takes out of the group: those that were members when the
/// form opened (`at_open`), still are, and are not `keep` (the code just made). Two devices
/// pressing New at once thus leave both new codes.
#[must_use]
pub fn recovery_code_removals(
    group: &Keyring,
    at_open: &[MemberId],
    keep: Option<MemberId>,
) -> Vec<MemberId> {
    let mut out: Vec<MemberId> = at_open
        .iter()
        .copied()
        .filter(|member| Some(*member) != keep && group.role(member).is_some())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The recovery members to remove before `me` leaves the group: all of them when `me` is the
/// last device (recovery members are not counted as devices), none otherwise.
#[must_use]
pub fn recovery_codes_before_leave(
    group: &Keyring,
    me: MemberId,
    recovery_members: &[MemberId],
) -> Vec<MemberId> {
    let devices = group
        .participants()
        .into_iter()
        .map(|participant| participant.identity.member)
        .filter(|member| *member != me && !recovery_members.contains(member))
        .count();
    if devices > 0 || group.role(&me).is_none() {
        return Vec::new();
    }
    recovery_code_removals(group, recovery_members, None)
}

/// What the recovery identity writes in the workspaces during a restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlans {
    /// One plan per workspace with only the `Add` of the new device.
    pub plans: Vec<Plan>,
    /// Workspaces switched on where the new device is no member and the recovery identity
    /// cannot add it (not a member or not an admin there): another group device adds it.
    pub waiting: Vec<DocumentId>,
}

/// The restore's workspace writes: [`reconcile`] as the recovery identity `recovery` over the
/// group keyring that already lists `device`, keeping only the `Add` of `device`; everything else
/// is left to the group's own devices. Idempotent: a workspace where `device` is a member plans
/// nothing, so a cut-off restore finishes by running it again.
#[must_use]
pub fn restore_plans(
    group: &Keyring,
    workspaces: &[WorkspaceInput<'_>],
    recovery: MemberId,
    device: MemberId,
) -> RestorePlans {
    let mut plans = Vec::new();
    for mut plan in reconcile(group, workspaces, recovery) {
        plan.actions.retain(
            |action| matches!(action, DeviceAction::Add { identity, .. } if identity.member == device),
        );
        if !plan.needs_admin && !plan.actions.is_empty() {
            plan.withheld.clear();
            plan.leave = false;
            plans.push(plan);
        }
    }
    let waiting = workspaces
        .iter()
        .filter(|w| w.on && w.keyring.role(&device).is_none())
        .map(|w| w.keyring.document_id())
        .filter(|id| {
            !plans
                .iter()
                .any(|p| p.target == crate::devices::Target::Workspace(*id))
        })
        .collect();
    RestorePlans { plans, waiting }
}

/// The record a restore read: where the group lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreRecord {
    /// The device group's room.
    pub group_room: DocumentId,
}

/// What a finished restore leaves for the devices list (`mark_recovery_code_used`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreDone {
    /// The recovery member that restored.
    pub recovery: MemberId,
    /// The device it added.
    pub device: MemberId,
}

/// One restore of a browser from a recovery code, as state (criterion 31): read the record,
/// act as the recovery identity, `AddMember` the new device in the group, add it where
/// [`restore_plans`] says, then [`finish`](Self::finish), which drops every key the code gave.
/// The keys live in memory only.
pub struct RecoveryCodeRestore {
    code: RecoveryCode,
    recovery: IdentityKeys,
    device: Identity,
    origin: String,
    paired_group: Option<DocumentId>,
    record: Option<RestoreRecord>,
}

impl RecoveryCodeRestore {
    /// A restore of `device` (the browser's own identity, made first) with `code` on the relay
    /// at `origin`. `paired_group` is the browser's device group if it has one: the same group
    /// finishes a cut-off restore, another one is refused.
    #[must_use]
    pub fn new(
        code: RecoveryCode,
        device: Identity,
        origin: &str,
        paired_group: Option<DocumentId>,
    ) -> Self {
        let recovery = code.keys().identity().clone();
        Self {
            code,
            recovery,
            device,
            origin: normalize_server_address(origin).unwrap_or_else(|| origin.to_owned()),
            paired_group,
            record: None,
        }
    }

    /// Step 1: the backup read of the code's record.
    #[must_use]
    pub fn read_exchange(&self) -> BackupExchange {
        BackupExchange::read_keys(self.code.keys().into_backup())
    }

    /// Step 2: the read's outcome, checked: the record holds this code's identity, names this
    /// server and a group this browser may join.
    ///
    /// # Errors
    /// [`RecoveryCodeError::NoBackupForCode`] for an unknown id or a record of another
    /// identity; `OtherServer`, `AlreadyPaired`, `Damaged`, `Refused`, `Failed`.
    pub fn record_read(
        &mut self,
        outcome: BackupOutcome,
    ) -> Result<RestoreRecord, RecoveryCodeError> {
        let content = match outcome {
            BackupOutcome::Read(content) => content,
            BackupOutcome::Refused(RefusalReason::Unknown) => {
                return Err(RecoveryCodeError::NoBackupForCode);
            }
            BackupOutcome::Refused(reason) => return Err(RecoveryCodeError::Refused(reason)),
            BackupOutcome::Damaged | BackupOutcome::Done => return Err(RecoveryCodeError::Damaged),
            BackupOutcome::Failed => return Err(RecoveryCodeError::Failed),
        };
        self.code
            .keys()
            .check(&content)
            .map_err(|_| RecoveryCodeError::NoBackupForCode)?;
        let server = normalize_server_address(&content.server);
        if server.as_deref() != Some(self.origin.as_str()) {
            return Err(RecoveryCodeError::OtherServer(content.server.clone()));
        }
        if self
            .paired_group
            .is_some_and(|group| group != content.group_room)
        {
            return Err(RecoveryCodeError::AlreadyPaired);
        }
        let record = RestoreRecord {
            group_room: content.group_room,
        };
        self.record = Some(record.clone());
        Ok(record)
    }

    /// The recovery identity, for the sessions the restore opens in its own name.
    #[must_use]
    pub fn recovery_identity(&self) -> &IdentityKeys {
        &self.recovery
    }

    /// The new device.
    #[must_use]
    pub fn device(&self) -> Identity {
        self.device
    }

    /// Step 3: the group keyring change, once the recovery identity's group session has the
    /// keyring; `None` when the device is a member already (finishing a cut-off restore).
    ///
    /// # Errors
    /// [`RecoveryCodeError::NoBackupForCode`] when the recovery identity is no member (the code
    /// was replaced or removed), also before the record was read.
    pub fn group_plan(&self, group: &Keyring) -> Result<Option<DeviceAction>, RecoveryCodeError> {
        let me = self.recovery.identity().member;
        if self.record.is_none() || group.role(&me).is_none() {
            return Err(RecoveryCodeError::NoBackupForCode);
        }
        Ok(
            (group.role(&self.device.member).is_none()).then_some(DeviceAction::Add {
                identity: self.device,
                role: Role::Admin,
            }),
        )
    }

    /// Step 4: [`restore_plans`] as this restore's recovery identity for its device.
    #[must_use]
    pub fn workspace_plans(
        &self,
        group: &Keyring,
        workspaces: &[WorkspaceInput<'_>],
    ) -> RestorePlans {
        restore_plans(
            group,
            workspaces,
            self.recovery.identity().member,
            self.device.member,
        )
    }

    /// Step 5: the restore ends; the code and its keys are dropped (wiped) with it.
    #[must_use]
    pub fn finish(self) -> RestoreDone {
        RestoreDone {
            recovery: self.recovery.identity().member,
            device: self.device.member,
        }
    }
}
