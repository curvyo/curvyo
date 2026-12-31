//! The devices list of a maker's device group (ADR 0040 decision 1, `specs/0096-own-devices-sync`):
//! a Loro document of registers, with no Loro type in its API.
//!
//! The root map `group` holds `format_version`; the map `devices` maps a member id (64 lower-case
//! hex characters) to `{label, browser?}`; the map `workspaces` maps a workspace id (32 hex
//! characters) to `{name, on, left?}`. Each value is one register: the last writer wins. Entries
//! whose key or value has another shape are skipped on read, so a damaged or newer entry hides
//! only itself; fields a reader does not know are ignored, so `browser` (added in
//! `format_version` 1, optional, `false` when absent) needs no new version. A build that does not
//! know it drops it when it renames the device, which shows that device as a computer again. The
//! same holds for `left` (ADR 0041 decision 3, optional, `false` when absent): the maker left the
//! workspace; written with `on: false`, so a build that does not know it reads a switch-off.
//! The map `summaries` (`specs/yccg-cloud` c1) is described in `devices_list_summaries`; the map
//! `recent` and the root registers `recent_cleared` and `recent_on` (c3) in `devices_list_recent`;
//! the map `machines` (d2c) in `devices_list_machines`.
//! The recovery member's optional fields (ADR zway decision 4) are described in
//! `devices_list_fields`; a build that predates them shows that row as a device named
//! "Recovery code" and drops them if it renames it (no build offers that rename).

use crate::plain_map::plain_map;
use std::collections::HashMap;

use loro::{
    ContainerID, ContainerType, ExportMode, JsonMapOp, JsonOpContent, LoroDoc, LoroMap, LoroValue,
    ValueOrContainer, VersionVector,
};

use crate::devices_list_fields::{
    DeviceEntry, RecoveryCodeEntry, device_entry, device_value, flag, hex, string_field, unhex,
};
use crate::document::DocumentVersion;

/// The devices list format this build writes and the newest it reads.
pub const DEVICES_LIST_FORMAT_VERSION: i64 = 1;

pub(crate) const ROOT: &str = "group";
const DEVICES: &str = "devices";
const WORKSPACES: &str = "workspaces";
const KEY_FORMAT_VERSION: &str = "format_version";
const KEY_NAME: &str = "name";
const KEY_ON: &str = "on";
const KEY_LEFT: &str = "left";

/// Why a devices list operation or import did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DevicesListError {
    /// A device label is empty or only white space.
    #[error("a device needs a name")]
    EmptyLabel,
    /// The list could not be encoded or written.
    #[error("the devices list could not be encoded")]
    Encode,
    /// The bytes are not a devices list this build reads.
    #[error("the bytes are not a devices list")]
    Malformed,
    /// The list was written by a newer build.
    #[error("the devices list was written by a newer version")]
    FormatTooNew,
}

/// One workspace the group knows, switched on or off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncedWorkspace {
    /// The workspace id.
    pub id: [u8; 16],
    /// The workspace's name when it was last switched.
    pub name: String,
    /// Whether "Sync to my devices" is on.
    pub on: bool,
    /// The maker left it (person leave, ADR 0041 decision 3): every device of the group leaves.
    pub left: bool,
}

/// One replica of the devices list.
pub struct DevicesList {
    pub(crate) doc: LoroDoc,
}

impl DevicesList {
    /// An empty list bound to the Loro peer `peer` (drawn by the caller).
    ///
    /// # Panics
    /// Does not panic in practice: a fresh root map takes a known-valid key.
    #[must_use]
    pub fn new(peer: u64) -> Self {
        let list = Self::bound(peer);
        // invariant: a fresh, attached root map takes a known-valid key.
        #[allow(clippy::unwrap_used)]
        list.doc
            .get_map(ROOT)
            .insert(KEY_FORMAT_VERSION, DEVICES_LIST_FORMAT_VERSION)
            .unwrap();
        list.doc.commit();
        list
    }

    /// The list a snapshot holds, bound to the Loro peer `peer`.
    ///
    /// # Errors
    /// [`DevicesListError::Malformed`], [`DevicesListError::FormatTooNew`].
    pub fn from_snapshot(peer: u64, bytes: &[u8]) -> Result<Self, DevicesListError> {
        let list = Self::bound(peer);
        list.doc
            .import(bytes)
            .map_err(|_| DevicesListError::Malformed)?;
        list.check_format()?;
        Ok(list)
    }

    fn bound(peer: u64) -> Self {
        let doc = LoroDoc::new();
        // invariant: a fresh doc with no operations takes any peer id.
        #[allow(clippy::unwrap_used)]
        doc.set_peer_id(peer).unwrap();
        Self { doc }
    }

    fn check_format(&self) -> Result<(), DevicesListError> {
        check_format(&self.doc)
    }

    /// The list's version, for [`DevicesList::export_updates`].
    #[must_use]
    pub fn version(&self) -> DocumentVersion {
        DocumentVersion(self.doc.oplog_frontiers())
    }

    /// Everything this replica holds since `since`.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn export_updates(&self, since: &DocumentVersion) -> Result<Vec<u8>, DevicesListError> {
        self.doc.commit();
        let known = self.doc.frontiers_to_vv(&since.0).unwrap_or_default();
        self.doc
            .export(ExportMode::updates(&known))
            .map_err(|_| DevicesListError::Encode)
    }

    /// The whole list, for `devices.loro` and the group room's snapshot.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn snapshot(&self) -> Result<Vec<u8>, DevicesListError> {
        self.doc.commit();
        self.doc
            .export(ExportMode::Snapshot)
            .map_err(|_| DevicesListError::Encode)
    }

    /// Merges updates of another replica. Updates that write a newer `format_version` are
    /// refused and leave the list unchanged (ADR 0040 decision 11), also when the write would
    /// not win the register; so are bytes that do not import.
    ///
    /// # Errors
    /// [`DevicesListError::Malformed`], [`DevicesListError::FormatTooNew`].
    pub fn import_updates(&self, bytes: &[u8]) -> Result<(), DevicesListError> {
        // The bytes on their own (changes whose history is not in them stay pending there), then
        // merged into a copy of this replica (changes it already holds are not new there).
        let alone = LoroDoc::new();
        alone
            .import(bytes)
            .map_err(|_| DevicesListError::Malformed)?;
        let trial = self.doc.fork();
        let before = trial.oplog_vv();
        trial
            .import(bytes)
            .map_err(|_| DevicesListError::Malformed)?;
        if writes_newer_format(&alone, &VersionVector::default())
            || writes_newer_format(&trial, &before)
        {
            return Err(DevicesListError::FormatTooNew);
        }
        check_format(&trial)?;
        self.doc
            .import(bytes)
            .map_err(|_| DevicesListError::Malformed)?;
        self.check_format()
    }

    /// Sets the label of the device `member`, adding it if absent; its other fields stay.
    ///
    /// # Errors
    /// [`DevicesListError::EmptyLabel`], [`DevicesListError::Encode`].
    pub fn set_label(&self, member: [u8; 32], label: &str) -> Result<(), DevicesListError> {
        if label.trim().is_empty() {
            return Err(DevicesListError::EmptyLabel);
        }
        let mut entry = self.device(&member).unwrap_or(DeviceEntry {
            member,
            label: String::new(),
            browser: false,
            recovery_code: None,
        });
        label.clone_into(&mut entry.label);
        self.write_device(&entry)
    }

    /// Marks the listed device `member` as a browser; nothing when it is not listed (yet).
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn mark_browser(&self, member: [u8; 32]) -> Result<(), DevicesListError> {
        match self.device(&member) {
            Some(mut device) if !device.browser => {
                device.browser = true;
                self.write_device(&device)
            }
            _ => Ok(()),
        }
    }

    /// Lists the recovery member `member` under `label` with `fields` (ADR zway decision 4),
    /// replacing what the list held for it.
    ///
    /// # Errors
    /// [`DevicesListError::EmptyLabel`], [`DevicesListError::Encode`].
    pub fn set_recovery_code(
        &self,
        member: [u8; 32],
        label: &str,
        fields: RecoveryCodeEntry,
    ) -> Result<(), DevicesListError> {
        if label.trim().is_empty() {
            return Err(DevicesListError::EmptyLabel);
        }
        self.write_device(&DeviceEntry {
            member,
            label: label.to_owned(),
            browser: false,
            recovery_code: Some(fields),
        })
    }

    /// Records that a restore with the recovery member `member` added the device `used_for` at
    /// `used` (Unix seconds); nothing when `member` is no listed recovery member.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn mark_recovery_code_used(
        &self,
        member: [u8; 32],
        used: u64,
        used_for: [u8; 32],
    ) -> Result<(), DevicesListError> {
        let Some(mut entry) = self.device(&member) else {
            return Ok(());
        };
        let Some(code) = entry.recovery_code.as_mut() else {
            return Ok(());
        };
        code.used = Some(used);
        code.used_for = Some(used_for);
        self.write_device(&entry)
    }

    fn write_device(&self, entry: &DeviceEntry) -> Result<(), DevicesListError> {
        let value = device_value(entry).ok_or(DevicesListError::Encode)?;
        self.write(DEVICES, &hex(&entry.member), value)
    }

    /// Removes the device `member` and its carried-heads slots (`<room>:<member>`, one per machine
    /// room); nothing when it is neither listed nor holds a slot.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn remove_device(&self, member: &[u8; 32]) -> Result<(), DevicesListError> {
        let devices = self.doc.get_map(DEVICES);
        let key = hex(member);
        let mut changed = false;
        if devices.get(&key).is_some() {
            devices.delete(&key).map_err(|_| DevicesListError::Encode)?;
            changed = true;
        }
        changed |= self.remove_member_heads(member)?;
        if changed {
            self.doc.commit();
        }
        Ok(())
    }

    /// Records the workspace `id` under `name` as switched on or off; clears a `left` mark.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn switch_workspace(
        &self,
        id: [u8; 16],
        name: &str,
        on: bool,
    ) -> Result<(), DevicesListError> {
        let mut value = HashMap::new();
        value.insert(KEY_NAME.to_owned(), LoroValue::from(name));
        value.insert(KEY_ON.to_owned(), LoroValue::from(on));
        self.write(WORKSPACES, &hex(&id), value)
    }

    /// Marks the workspace `id` under `name` as left by the maker: switched off with `left`.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn leave_workspace(&self, id: [u8; 16], name: &str) -> Result<(), DevicesListError> {
        let mut value = HashMap::new();
        value.insert(KEY_NAME.to_owned(), LoroValue::from(name));
        value.insert(KEY_ON.to_owned(), LoroValue::from(false));
        value.insert(KEY_LEFT.to_owned(), LoroValue::from(true));
        self.write(WORKSPACES, &hex(&id), value)
    }

    pub(crate) fn write(
        &self,
        map: &str,
        key: &str,
        value: HashMap<String, LoroValue>,
    ) -> Result<(), DevicesListError> {
        self.doc
            .get_map(map)
            .insert(key, plain_map(value))
            .map_err(|_| DevicesListError::Encode)?;
        self.doc.commit();
        Ok(())
    }

    /// Every listed device, the recovery member included, sorted by member id.
    #[must_use]
    pub fn devices(&self) -> Vec<DeviceEntry> {
        let mut out: Vec<DeviceEntry> = entries(&self.doc.get_map(DEVICES))
            .into_iter()
            .filter_map(|(key, fields)| device_entry(&key, &fields))
            .collect();
        out.sort_by_key(|device| device.member);
        out
    }

    /// The listed recovery members (normally one), sorted by member id.
    #[must_use]
    pub fn recovery_codes(&self) -> Vec<DeviceEntry> {
        self.devices()
            .into_iter()
            .filter(|device| device.recovery_code.is_some())
            .collect()
    }

    /// The entry of the device `member`, if it is listed.
    #[must_use]
    pub fn device(&self, member: &[u8; 32]) -> Option<DeviceEntry> {
        self.devices()
            .into_iter()
            .find(|device| device.member == *member)
    }

    /// The label of the device `member`, if it is listed.
    #[must_use]
    pub fn label(&self, member: &[u8; 32]) -> Option<String> {
        self.device(member).map(|device| device.label)
    }

    /// Every workspace the list knows, on, off or left, sorted by id.
    #[must_use]
    pub fn workspaces(&self) -> Vec<SyncedWorkspace> {
        let mut out: Vec<SyncedWorkspace> = entries(&self.doc.get_map(WORKSPACES))
            .into_iter()
            .filter_map(|(key, fields)| {
                let on = match fields.get(KEY_ON) {
                    Some(LoroValue::Bool(on)) => *on,
                    _ => return None,
                };
                Some(SyncedWorkspace {
                    id: unhex(&key)?,
                    name: string_field(&fields, KEY_NAME)?,
                    on,
                    left: flag(&fields, KEY_LEFT),
                })
            })
            .collect();
        out.sort_by_key(|workspace| workspace.id);
        out
    }

    /// The entry of the workspace `id`, if the list knows it.
    #[must_use]
    pub fn workspace(&self, id: &[u8; 16]) -> Option<SyncedWorkspace> {
        self.workspaces()
            .into_iter()
            .find(|workspace| workspace.id == *id)
    }

    /// The ids of every workspace switched on, sorted.
    #[must_use]
    pub fn switched_on(&self) -> Vec<[u8; 16]> {
        self.workspaces()
            .into_iter()
            .filter(|workspace| workspace.on)
            .map(|workspace| workspace.id)
            .collect()
    }
}

/// The map's entries whose value is a plain map.
pub(crate) fn entries(map: &LoroMap) -> Vec<(String, HashMap<String, LoroValue>)> {
    let mut out = Vec::new();
    map.for_each(|key, value| {
        if let ValueOrContainer::Value(LoroValue::Map(fields)) = value {
            out.push((
                key.to_owned(),
                fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            ));
        }
    });
    out
}

/// The list's `format_version` must be one this build reads.
fn check_format(doc: &LoroDoc) -> Result<(), DevicesListError> {
    match doc.get_map(ROOT).get(KEY_FORMAT_VERSION) {
        Some(ValueOrContainer::Value(LoroValue::I64(version))) => {
            if version > DEVICES_LIST_FORMAT_VERSION {
                Err(DevicesListError::FormatTooNew)
            } else {
                Ok(())
            }
        }
        _ => Err(DevicesListError::Malformed),
    }
}

/// Whether a change `doc` holds beyond `before` writes a `format_version` newer than this build
/// reads, whether or not that write wins the register.
fn writes_newer_format(doc: &LoroDoc, before: &VersionVector) -> bool {
    let root = ContainerID::new_root(ROOT, ContainerType::Map);
    // A range that cannot be read cannot be shown to stay within this build's format.
    let Ok(updates) = doc.export_json_updates(before, &doc.oplog_vv()) else {
        return true;
    };
    updates
        .changes
        .iter()
        .flat_map(|change| &change.ops)
        .any(|op| {
            op.container == root
                && matches!(
                    &op.content,
                    JsonOpContent::Map(JsonMapOp::Insert {
                        key,
                        value: LoroValue::I64(version),
                    }) if key == KEY_FORMAT_VERSION && *version > DEVICES_LIST_FORMAT_VERSION
                )
        })
}
