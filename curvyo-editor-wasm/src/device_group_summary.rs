//! The device group's workspace summaries and the questions New workspace asks of the group
//! (`specs/yccg-cloud` c1, `ux-notes.md` 18.10 answers A1, A2, A5 and A7): the summary is
//! committed to the local devices list at once and only its export is held; New workspace is
//! greyed for a frozen group and for the refused states; "another key holder" is read from the
//! group keyring.

use std::collections::BTreeSet;

use curvyo_document_core::{DocumentVersion, SummaryExport, UnixMillis, WorkspaceSummary};
use curvyo_sync_core::{Millis, check_encrypted};
use curvyo_ui_core::cloud_access_text::{
    ACCOUNT_DISABLED_WORD, Access, REQUIRES_LOGIN_REASON, SIGN_IN_AGAIN_WORD, Who,
};
use curvyo_ui_core::cloud_list_text::{FROZEN_REASON, NEEDS_NEWER_REASON};
use curvyo_ui_core::devices_text::NOT_CONNECTED;
use curvyo_ui_core::devices_text::{BROWSER_CANNOT_START, BROWSER_NEEDS_TLS, BROWSER_OTHER_TAB};

use super::DeviceGroupGlue;

/// What the group keeps of the summary writes: the export window, the list version of the
/// writes that wait for it, and the workspaces whose first summary this run wrote.
#[derive(Debug, Default)]
pub(super) struct SummaryState {
    export: SummaryExport,
    /// The list version right after a summary write whose export waits for the window's end;
    /// the list holds nothing else unsent while it is the current version.
    hold: Option<DocumentVersion>,
    first: BTreeSet<[u8; 16]>,
}

fn at(now: Millis) -> UnixMillis {
    UnixMillis::new(i64::try_from(now.0).unwrap_or(i64::MAX))
}

/// The cloud's refusal as the reason of a greyed New workspace (ux-notes 18.4).
fn refusal_reason(access: Access, who: Who) -> &'static str {
    match (access, who) {
        (Access::LoginRequired, Who::SessionEnded) => SIGN_IN_AGAIN_WORD,
        (Access::LoginRequired, _) => REQUIRES_LOGIN_REASON,
        (Access::AccountDisabled, _) => ACCOUNT_DISABLED_WORD,
        (Access::NeedsNewer, _) => NEEDS_NEWER_REASON,
    }
}

impl DeviceGroupGlue {
    /// Writes workspace `id`'s summary into the local devices list at once (answer A2: this
    /// device's own row changes in the same step, offline too); the group room hears it
    /// at once for the first change after a quiet period, later ones at most once per window,
    /// and with any other change of the list. `false` when the list already held it.
    pub fn write_summary(&mut self, id: [u8; 16], summary: &WorkspaceSummary, now: Millis) -> bool {
        self.write_coalesced(now, |list| {
            matches!(list.set_summary(id, summary), Ok(true))
        })
    }

    /// A write whose export follows c1's coalescer (answer A2: leading edge, 15 s): a summary,
    /// or an opening of the cloud's Recent (c3, ux-notes 21.4). `write` returns whether it
    /// changed the list.
    pub(super) fn write_coalesced(
        &mut self,
        now: Millis,
        write: impl FnOnce(&curvyo_document_core::DevicesList) -> bool,
    ) -> bool {
        self.now = now;
        // Nothing but coalesced writes is unsent: this write may be held.
        let version = self.list.version();
        let alone = version == self.exported || self.summaries_held(&version);
        if !write(&self.list) {
            return false;
        }
        self.files_changed = true;
        self.bump();
        if alone && !self.summaries.export.summary_changed(at(now)) {
            self.summaries.hold = Some(self.list.version());
        } else {
            self.summaries.hold = None;
        }
        self.export_list();
        self.pump();
        true
    }

    /// The first summary of workspace `id` (answer A1): written once per run, and only when the
    /// list names none, from the writer's own replica of the workspace list. `false` when it
    /// wrote nothing.
    pub fn write_missing_summary(
        &mut self,
        id: [u8; 16],
        summary: &WorkspaceSummary,
        now: Millis,
    ) -> bool {
        if !self.summaries.first.insert(id) || self.list.summary(&id).is_some() {
            return false;
        }
        self.write_summary(id, summary, now)
    }

    /// Time passed: a held summary goes out when its window ended.
    pub(super) fn summaries_tick(&mut self, now: Millis) {
        if self.summaries.hold.is_some() && self.summaries.export.tick(at(now)) {
            self.summaries.hold = None;
        }
    }

    /// Whether `version` holds only summaries that wait for the window's end.
    pub(super) fn summaries_held(&self, version: &DocumentVersion) -> bool {
        self.summaries.hold.as_ref() == Some(version)
    }

    /// The list went out: what was held went with it.
    pub(super) fn summaries_exported(&mut self, now: Millis) {
        self.summaries.export.other_change(at(now));
        self.summaries.hold = None;
    }

    /// Why New workspace is greyed now, `None` when it may run (ux-notes 18.4 and answer A5).
    /// `other_tab`: another tab of this browser is the device (criterion 39); `signed_in`: the
    /// browser has a session of this cloud.
    #[must_use]
    pub fn new_workspace_block(&self, other_tab: bool, signed_in: bool) -> Option<&'static str> {
        if self.removed || self.deleted {
            return Some(BROWSER_CANNOT_START);
        }
        if other_tab {
            return Some(BROWSER_OTHER_TAB);
        }
        if check_encrypted(&self.server).is_err() {
            return Some(BROWSER_NEEDS_TLS);
        }
        // A frozen group: `reconcile` would make the other of the two devices that removed each
        // other (possibly a thief) an admin of the new room with its key (answer A5).
        if self
            .client
            .keyring()
            .is_some_and(curvyo_crypto_core::keyring::Keyring::admin_set_restored)
        {
            return Some(FROZEN_REASON);
        }
        if let Some(access) = self.cloud.access() {
            return Some(refusal_reason(access, self.cloud.who()));
        }
        // The relay makes no room without an owner, also during the grace (answer A5).
        if self.cloud.grace_running() && !signed_in {
            return Some(REQUIRES_LOGIN_REASON);
        }
        if !self.online {
            return Some(NOT_CONNECTED);
        }
        None
    }

    /// Whether another key holder than this device exists (answer A7): another member of the
    /// group keyring, which includes a recovery code's member. `None` while the group has not
    /// been admitted since the page started; offline after that, the keyring it last confirmed
    /// (N44). This browser's own passkey backup is not the keyring's: the page adds it.
    #[must_use]
    pub fn other_key_holder(&self) -> Option<bool> {
        if !self.admitted {
            return None;
        }
        let me = self.client.me();
        let keyring = self.client.keyring()?;
        Some(
            keyring
                .participants()
                .iter()
                .any(|p| p.identity.member != me),
        )
    }
}
