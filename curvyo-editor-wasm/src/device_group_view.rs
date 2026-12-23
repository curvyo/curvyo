//! The My devices block as the page shows it (`specs/0096-own-devices-sync` criteria 22, 26
//! and 27, `ux-notes.md` 2 and 5): rows with their detail lines from the synced workspaces'
//! facts, removals still to finish, and pending key renewals.

use curvyo_crypto_core::MemberId;
use curvyo_crypto_core::keyring::Keyring;
use curvyo_ui_core::cloud_access_text as access_texts;
use curvyo_ui_core::devices_text as texts;

use super::DeviceGroupGlue;
use crate::session::{DeviceFacts, OwnState, hex};

impl DeviceGroupGlue {
    /// The My devices block as JSON: the rows (own first, then devices removed from the group
    /// that are still in a workspace), each with one detail line per synced workspace from
    /// `facts`, the synced workspaces, and the block's states (`ux-notes.md` 2 and 5).
    #[must_use]
    pub fn view_json(&self, offset_minutes: i32, facts: &[DeviceFacts]) -> String {
        let me = self.client.me();
        let now = self.now.unix_seconds();
        let online: Vec<MemberId> = self.peers.values().copied().collect();
        let mut rows = Vec::new();
        let participants = self
            .client
            .keyring()
            .map(Keyring::participants)
            .unwrap_or_default();
        // The recovery code is a member, not a device: it is drawn under the list.
        let codes = self.recovery_listed();
        let participants: Vec<_> = participants
            .into_iter()
            .filter(|p| !codes.contains(&p.identity.member))
            .collect();
        let mut ordered: Vec<_> = participants.iter().collect();
        ordered.sort_by_key(|p| p.identity.member != me);
        for participant in ordered {
            let member = participant.identity.member;
            let own = member == me;
            // Every participant of the group keyring is a row, named or not (crypto review 6).
            let label = self
                .list
                .label(&member.0)
                .or_else(|| own.then(|| self.own_label.clone()).flatten())
                .unwrap_or_else(|| texts::UNNAMED_DEVICE.to_owned());
            let entry = self.list.device(&member.0);
            let browser = entry.as_ref().is_some_and(|e| e.browser);
            let seen = texts::seen_text(
                online.contains(&member),
                self.last_seen.get(&member).copied(),
                now,
                offset_minutes,
                browser,
            );
            let (line, details) = if own {
                self.refused_lines()
                    .unwrap_or_else(|| own_lines(facts, self.list_state()))
            } else {
                (seen.clone(), other_details(facts, &hex(&member.0), &seen))
            };
            rows.push(serde_json::json!({
                "member": hex(&member.0),
                "label": label,
                "fingerprint": participant.identity.fingerprint(),
                "own": own,
                "browser": browser,
                "seen": line,
                "details": details,
                "removing": false,
            }));
        }
        let mut alerts = Vec::new();
        for (member, label) in self.removed_but_present(facts) {
            let still: Vec<&DeviceFacts> = facts
                .iter()
                .filter(|f| f.members.contains(&member))
                .collect();
            let total = facts.len();
            alerts.extend(still.iter().map(|f| texts::still_in_text(&label, &f.name)));
            rows.push(serde_json::json!({
                "member": member,
                "label": label,
                "fingerprint": "",
                "own": false,
                "seen": texts::removal_incomplete_text(total - still.len(), total),
                "details": [],
                "removing": true,
            }));
        }
        let workspaces = self.workspace_rows();
        let row_states = self.row_states(facts);
        let devices = participants.len().max(1);
        let renewals = facts.iter().filter(|f| f.rotate_pending).count();
        serde_json::json!({
            "room": hex(&self.room.0),
            "online": self.online,
            "removed": self.removed,
            "deleted": self.deleted,
            "rows": rows,
            "recovery": self
                .recovery_rows(offset_minutes)
                .iter()
                .map(|r| serde_json::json!({"member": hex(&r.member.0), "line": r.line, "name": r.name}))
                .collect::<Vec<_>>(),
            "codes": self.codes_hex(),
            "frozen": self.client.keyring().is_some_and(Keyring::admin_set_restored),
            "count": texts::devices_count_text(devices),
            "workspaces": workspaces,
            "keepRecent": self.list.recent_on(),
            "rowStates": row_states,
            "storage": storage_lines(facts),
            "stateWord": self.state_word(),
            "renewal": if renewals > 0 { texts::key_renewal_pending_text(renewals) } else { String::new() },
            "alerts": alerts,
            "admin": self.is_admin(),
            "access": self.cloud.access_json(None, self.client.waiting()),
            "grace": self.cloud.grace_json(),
        })
        .to_string()
    }

    /// The devices list's workspaces as the page's rows read them, with their summaries
    /// (`specs/yccg-cloud` c1): a row never gets a value the list does not have.
    fn workspace_rows(&self) -> Vec<serde_json::Value> {
        self.list
            .workspaces()
            .into_iter()
            .map(|w| {
                serde_json::json!({
                    "id": hex(&w.id),
                    "name": w.name,
                    "on": w.on,
                    "left": w.left,
                    "summary": self.list.summary(&w.id).map(summary_json),
                })
            })
            .collect()
    }

    /// The states that replace line 2 of a workspace row (`ux-notes.md` 18.3), by workspace id:
    /// what the cloud refused (15.4) and an arrival in progress; normal syncing stays off the list.
    fn row_states(&self, facts: &[DeviceFacts]) -> serde_json::Value {
        let mut states = serde_json::Map::new();
        for fact in facts {
            match fact.state {
                OwnState::Receiving { done, total } => {
                    states.insert(
                        fact.id.clone(),
                        serde_json::json!({
                            "text": texts::sync_state_text(texts::SyncState::Receiving(done, total)),
                            "opens": false,
                        }),
                    );
                }
                // A room that refuses this device's writes, or this build (criterion 41 e): the
                // row says so, and a press opens the local copy.
                OwnState::Full { .. }
                | OwnState::CannotStore { .. }
                | OwnState::NeedsNewer
                | OwnState::NotInSync => {
                    states.insert(
                        fact.id.clone(),
                        serde_json::json!({
                            "text": texts::sync_state_text(sync_state(fact.state)),
                            "opens": true,
                        }),
                    );
                }
                _ => {}
            }
        }
        if let Some((_, details)) = self.refused_lines() {
            let word = details.first().and_then(|d| d.get("state")).cloned();
            if let Some(word) = word {
                for w in self
                    .list
                    .workspaces()
                    .into_iter()
                    .filter(|w| w.on && !w.left)
                {
                    states.insert(hex(&w.id), serde_json::json!({"text": word, "opens": true}));
                }
            }
        }
        serde_json::Value::Object(states)
    }

    /// The worst state of the group room as the cloud section's state line says it (`ux-notes.md`
    /// 18.2): what the cloud refused, the deleted space, or "Offline"; empty when all is well.
    fn state_word(&self) -> String {
        if self.deleted {
            return curvyo_ui_core::cloud_storage_text::DELETED_STATE.to_owned();
        }
        if let Some(access) = self.cloud.access() {
            return access.word(self.cloud.who()).to_owned();
        }
        if self.online || self.removed {
            String::new()
        } else {
            curvyo_ui_core::cloud_list_text::OFFLINE_WORD.to_owned()
        }
    }

    /// Whether this device is an admin of the group.
    fn is_admin(&self) -> bool {
        self.client.keyring().is_some_and(|k| {
            k.role(&self.client.me()) == Some(curvyo_crypto_core::keyring::Role::Admin)
        })
    }

    /// Every recovery code this session has seen, removed or not (workspaces still list the member).
    fn codes_hex(&self) -> Vec<String> {
        self.codes_seen.iter().map(|m| hex(&m.0)).collect()
    }

    /// Line 3 of the own row and its detail lines while the cloud refuses this device: the
    /// state word with the changes that wait, and the same word on every synced workspace
    /// (ux-notes 15.4); `None` while the cloud admits it.
    fn refused_lines(&self) -> Option<(String, Vec<serde_json::Value>)> {
        if self.deleted {
            let word = curvyo_ui_core::cloud_storage_text::DELETED_STATE;
            let details = self
                .list
                .workspaces()
                .into_iter()
                .filter(|w| w.on && !w.left)
                .map(|w| serde_json::json!({"name": w.name, "state": word}))
                .collect();
            return Some((word.to_owned(), details));
        }
        let access = self.cloud.access()?;
        let who = self.cloud.who();
        let line = access_texts::state_text(access, who, self.client.waiting());
        let word = access.word(who);
        let details = self
            .list
            .workspaces()
            .into_iter()
            .filter(|w| w.on && !w.left)
            .map(|w| serde_json::json!({"name": w.name, "state": word}))
            .collect();
        Some((line, details))
    }

    /// Devices removed from or gone from the group that a synced workspace still lists
    /// (criterion 26): member hex and name.
    fn removed_but_present(&self, facts: &[DeviceFacts]) -> Vec<(String, String)> {
        let Some(keyring) = self.client.keyring() else {
            return Vec::new();
        };
        let current: Vec<String> = keyring
            .participants()
            .iter()
            .map(|p| hex(&p.identity.member.0))
            .collect();
        let mut out: Vec<(String, String)> = Vec::new();
        for member in facts.iter().flat_map(|f| f.members.iter()) {
            if current.contains(member) || out.iter().any(|(m, _)| m == member) {
                continue;
            }
            let Some(id) = unhex32(member) else {
                continue;
            };
            // A removed recovery code is not a device (UX review b4a pass 2, M2).
            if self.codes_seen.contains(&MemberId(id)) {
                continue;
            }
            if keyring.was_removed(&MemberId(id)) {
                let label = self
                    .list
                    .label(&id)
                    .unwrap_or_else(|| texts::UNNAMED_DEVICE.to_owned());
                out.push((member.clone(), label));
            }
        }
        out
    }
}

/// A workspace's summary as the rows read it: each value only when the list has it.
fn summary_json(summary: curvyo_document_core::WorkspaceSummary) -> serde_json::Value {
    serde_json::json!({
        "modified": summary.modified.map(curvyo_document_core::UnixMillis::get),
        "bytes": summary.bytes.map(|b| b.0),
        "documents": summary.documents,
    })
}

/// The full lines of 7.2 by workspace id, for every workspace room that has one (`ux-notes.md`
/// 18.2 item 3): the line from 90 percent and the alert of a refused write.
fn storage_lines(facts: &[DeviceFacts]) -> serde_json::Value {
    let mut lines = serde_json::Map::new();
    for fact in facts {
        if !fact.storage_line.is_empty() || !fact.storage_alert.is_empty() {
            lines.insert(
                fact.id.clone(),
                serde_json::json!({"line": fact.storage_line, "alert": fact.storage_alert}),
            );
        }
    }
    serde_json::Value::Object(lines)
}

/// Line 3 of the own row (the worst state wins) and its detail lines (`ux-notes.md` 5.2).
/// `list`: the group room's own state while a devices-list change waits; it has no detail line.
fn own_lines(facts: &[DeviceFacts], list: Option<OwnState>) -> (String, Vec<serde_json::Value>) {
    let details = facts
        .iter()
        .map(|f| serde_json::json!({"name": f.name, "state": texts::sync_state_text(sync_state(f.state))}))
        .collect();
    let worst = facts
        .iter()
        .map(|f| f.state)
        .chain(list)
        .max_by_key(|state| match state {
            OwnState::InSync => 0,
            OwnState::NotAdmin => 1,
            OwnState::Answer => 2,
            // Below Syncing, above Synced (ux-notes 20.8).
            OwnState::NotInSync => 3,
            OwnState::Syncing { .. } => 4,
            OwnState::Receiving { .. } => 5,
            OwnState::Offline { .. } => 6,
            OwnState::Full { .. } | OwnState::CannotStore { .. } => 7,
            OwnState::NeedsNewer => 8,
        });
    let line = worst.map_or_else(String::new, |state| {
        texts::sync_state_text(sync_state(state))
    });
    (line, details)
}

/// Another device's detail lines: in sync while connected to the workspace's room, waiting for
/// its first copy while not yet a member there, else when it was last seen.
fn other_details(facts: &[DeviceFacts], member: &str, seen: &str) -> Vec<serde_json::Value> {
    facts
        .iter()
        .filter(|f| f.state != OwnState::Answer)
        .map(|f| {
            let state = if f.present.iter().any(|m| m == member) {
                texts::sync_state_text(texts::SyncState::InSync)
            } else if !f.members.iter().any(|m| m == member) {
                texts::sync_state_text(texts::SyncState::WaitingForFirstCopy)
            } else {
                seen.to_owned()
            };
            serde_json::json!({"name": f.name, "state": state})
        })
        .collect()
}

fn sync_state(state: OwnState) -> texts::SyncState {
    match state {
        OwnState::InSync => texts::SyncState::InSync,
        OwnState::Syncing { done, total } => texts::SyncState::Syncing(done, total),
        OwnState::Offline { waiting } => texts::SyncState::Offline(waiting),
        OwnState::Receiving { done, total } => texts::SyncState::Receiving(done, total),
        OwnState::Answer => texts::SyncState::WaitingForAnswer,
        OwnState::NotAdmin => texts::SyncState::NotAdmin,
        OwnState::Full { waiting } => texts::SyncState::Full(waiting),
        OwnState::CannotStore { waiting } => texts::SyncState::CannotStore(waiting),
        OwnState::NeedsNewer => texts::SyncState::NeedsNewer,
        OwnState::NotInSync => texts::SyncState::NotInSync,
    }
}

fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}
