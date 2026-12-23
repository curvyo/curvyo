//! `Session`'s server storage and deletion state of a shared workspace's link (criteria 11, 12
//! and 16, `specs/yccg-cloud/ux-notes.md` 7.1 to 7.5): what the Share tab shows of the room's
//! use, the full and cannot-store states, "Delete from server" and "Deleted on the server".

use curvyo_sync_core::{FullCause, NackReason, SessionError};
use curvyo_ui_core::cloud_access_text as access_texts;
use curvyo_ui_core::cloud_list_text;
use curvyo_ui_core::cloud_storage_text as texts;
use curvyo_ui_core::share_text::JoinRefusal;
use curvyo_ui_core::sharing_text::{PersonDevice, UNNAMED_DEVICE, group_people};
use serde_json::{Value, json};

use super::Session;
use super::sync::{JoinPhase, SyncEnd, SyncLink};

/// A state of the link that replaces the connection's words: the sync state ("Server full, 3
/// changes waiting") and the File tab's state word ("Server full").
pub(super) struct Blocked {
    pub(super) state: String,
    pub(super) word: String,
}

/// The changes waiting as the words count them: documents with a push waiting and the list as
/// one in a workspace (note 2026-12-17, S7), pushes for a document shared on its own.
pub(super) fn waiting_count(link: &SyncLink) -> usize {
    match link.workspace.as_ref() {
        Some(channel) => {
            link.pushed.documents().len() + usize::from(!channel.list_pushed.is_empty())
        }
        None => link.client.waiting(),
    }
}

/// The server's use of the room as the link's state words, while it is connected and refuses
/// writes, or after it deleted the room.
pub(super) fn blocked_state(link: &SyncLink) -> Option<Blocked> {
    if link.ended == Some(SyncEnd::Deleted) {
        return Some(Blocked {
            state: texts::DELETED_STATE.to_owned(),
            word: texts::DELETED_STATE.to_owned(),
        });
    }
    if let Some(access) = link.cloud.access() {
        // The cloud refused this device (ux-notes 15.4): its state word takes the place.
        let who = link.cloud.who();
        return Some(Blocked {
            state: access_texts::state_text(access, who, waiting_count(link)),
            word: access.word(who).to_owned(),
        });
    }
    if link.ended.is_some() || !link.online {
        return None;
    }
    let waiting = waiting_count(link);
    match link.client.write_blocked()? {
        NackReason::Full => Some(Blocked {
            state: texts::full_state(waiting),
            word: "Server full".to_owned(),
        }),
        NackReason::Store => Some(Blocked {
            state: texts::cannot_store_state(waiting),
            word: "Server cannot store".to_owned(),
        }),
        NackReason::Rate | NackReason::Tagged => None,
    }
}

/// `{description, line, alert}` of the Workspace block: the tooltip words, the line from 90
/// percent and the alert of a refused write; each empty when it does not apply.
pub(super) fn storage_json(link: &SyncLink, name: &str) -> Value {
    let reported = link.client.usage();
    let blocked = if link.online {
        link.client.write_blocked()
    } else {
        None
    };
    let description = reported.map_or_else(String::new, |(used, quota)| {
        texts::usage_description(used, quota)
    });
    // Answer A3: a refusal the room's own quota did not cause is the cloud's (the account's or the
    // instance total), and its alert says so.
    let cloud_full = link.client.full_cause() == Some(FullCause::Cloud);
    let alert = match (blocked, reported) {
        (Some(NackReason::Full), _) if cloud_full => cloud_list_text::cloud_full_alert(name),
        (Some(NackReason::Full), Some((_, quota))) => texts::full_alert(name, quota),
        (Some(NackReason::Store), _) => texts::CANNOT_STORE_ALERT.to_owned(),
        _ => String::new(),
    };
    let almost = match reported {
        Some((used, quota))
            if alert.is_empty() && link.ended.is_none() && texts::almost_full(used, quota) =>
        {
            texts::almost_full_line(name, used, quota)
        }
        _ => String::new(),
    };
    json!({"description": description, "line": almost, "alert": alert})
}

/// `{admin, blocker, sentence, deleting, failed}` of "Delete from server": whether this device
/// may ask, why not, the confirm's sentence, whether the answer is awaited and the failure
/// sentence of the last try.
pub(super) fn delete_json(link: &SyncLink, name: &str, is_admin: bool, labels: &[String]) -> Value {
    let devices: Vec<PersonDevice<'_>> = labels
        .iter()
        .map(|label| PersonDevice {
            label: label.trim(),
            own: false,
            admin: false,
        })
        .collect();
    // The own person is the one the own device (first of its group) belongs to.
    let me = link.label.trim();
    let devices: Vec<PersonDevice<'_>> = devices
        .into_iter()
        .map(|mut d| {
            d.own = !me.is_empty() && d.label == me;
            d
        })
        .collect();
    let people = group_people(&devices);
    let own = people.iter().find(|p| p.you).map_or(1, |p| p.devices.len());
    let others: Vec<String> = people
        .iter()
        .filter(|p| !p.you)
        .map(|p| {
            let label = devices[p.devices[0]].label;
            if label.is_empty() {
                UNNAMED_DEVICE
            } else {
                label
            }
            .to_owned()
        })
        .collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    json!({
        "admin": is_admin,
        "blocker": if is_admin { "" } else { texts::ONLY_ADMIN },
        "sentence": texts::delete_confirm(name, own, &others),
        "deleting": link.deleting,
        "failed": if link.delete_failed { texts::delete_not_stored(name) } else { String::new() },
    })
}

/// `{requested, alert}` once the server deleted the room, else `null`.
pub(super) fn deleted_json(link: &SyncLink) -> Value {
    link.deleted.map_or(Value::Null, |requested| {
        json!({"requested": requested, "alert": texts::deleted_alert(&link_name(link))})
    })
}

fn link_name(link: &SyncLink) -> String {
    link.workspace
        .as_ref()
        .map_or_else(|| "This document".to_owned(), |c| c.name.clone())
}

impl Session {
    /// Asks the server to delete the shared workspace's room (criterion 12). The answer is the
    /// link ending as deleted, or `delete_failed` in the share view.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline`, `Ended` as
    /// [`curvyo_sync_core::ClientSession::delete_room`]; `Ended` also without a workspace link.
    pub fn delete_from_server(&mut self) -> Result<(), SessionError> {
        let link = self
            .sync
            .as_mut()
            .filter(|l| l.ended.is_none() && l.workspace.is_some())
            .ok_or(SessionError::Ended)?;
        link.client.delete_room()?;
        link.deleting = true;
        link.delete_failed = false;
        link.revision = link.revision.wrapping_add(1);
        self.sync_pump();
        Ok(())
    }

    /// The server deleted the room: the link ends, no record is written, the open document and
    /// every file stay as they are. The device that asked sees the workspace become local at
    /// once; the others get the alert and a canvas notice.
    pub(super) fn sync_deleted(&mut self, requested: bool) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        link.online = false;
        link.peers.clear();
        if link.join.is_some_and(|j| j != JoinPhase::Done) {
            // A joiner holds no copy of a room that was gone before it was admitted: its invite
            // does not work, and "your copy stays here" would be untrue.
            link.join = Some(JoinPhase::Refused(JoinRefusal::Invalid));
            link.ended = Some(SyncEnd::Refused);
            return;
        }
        link.deleting = false;
        link.delete_failed = false;
        link.deleted = Some(requested);
        link.ended = Some(SyncEnd::Deleted);
        if !requested {
            let text = texts::deleted_alert(&link_name(link));
            link.notice(text, true);
        }
        // The open document is no stream of the room any more: its next save writes no record.
        if let Some(channel) = link.workspace.as_mut() {
            channel.switch_stream(None);
        }
        self.document.set_workspace_share(None);
        self.document.set_live_share(false);
    }
}
