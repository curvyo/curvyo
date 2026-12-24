//! The map `machines` of the devices list (`specs/yccg-cloud` adrs.md §d.2.4 step 4 and §d.7
//! A1): one register per cloud connector the group enrolled, key its machine room's id (32 hex
//! characters), value `{label, profiles, genesis}`: the connector's name, the ids of the machine
//! profiles bound to it (`curvyo-laser-core::MachineProfile::id` and its siblings) and the hash of
//! the machine room's genesis keyring entry (64 hex), the one root a device accepts for the room's
//! member list (review M1, 2026-12-24). The list is sealed in the group room, so the cloud can
//! neither read nor swap the pin.
//!
//! A map of its own, so a reader that predates it ignores it and `format_version` stays 1. An
//! entry whose label is not a text is skipped; a profile id that is not a text is dropped; a
//! `genesis` that is not 64 hex reads as absent, and a device opens no channel to such a room. A
//! profile listed by two entries is bound to the first by room id order ([`DevicesList::machine_of_profile`]).
//!
//! The map `machine_heads` (adrs.md §d.7 A1 note "carried heads") sits beside it: one register
//! `{heads: [text]}` per device and room, key `<room 32 hex>:<member 64 hex>`, the entry hashes of
//! the room's member list that device accepted last (64 hex each, ascending). A device writes only
//! its own slot; a reader takes the union of the room's slots. A map of its own, so an older writer
//! that rewrites `machines.<room>` never drops or rolls back carried heads, and `format_version`
//! stays 1. An element that is not 64 hex is dropped, a value without a list contributes nothing.

use std::collections::HashMap;

use loro::LoroValue;

use crate::devices_list::{DevicesList, DevicesListError, entries};
use crate::devices_list_fields::{hex, string_field, unhex};

const MACHINES: &str = "machines";
const KEY_LABEL: &str = "label";
const KEY_PROFILES: &str = "profiles";
const KEY_GENESIS: &str = "genesis";
const MACHINE_HEADS: &str = "machine_heads";
const KEY_HEADS: &str = "heads";

/// The valid heads of one slot, ascending and deduplicated.
fn heads_of(fields: &HashMap<String, LoroValue>) -> Vec<[u8; 32]> {
    let Some(LoroValue::List(list)) = fields.get(KEY_HEADS) else {
        return Vec::new();
    };
    let mut out: Vec<[u8; 32]> = list
        .iter()
        .filter_map(|v| match v {
            LoroValue::String(s) => unhex(s),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// One enrolled cloud connector as the devices list holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineEntry {
    /// The machine room's id.
    pub room: [u8; 16],
    /// The connector's name.
    pub label: String,
    /// The machine profiles bound to it, in the order written.
    pub profiles: Vec<String>,
    /// The hash of the machine room's genesis keyring entry, written at the enrolment; `None`
    /// for an entry without one (no channel opens to it).
    pub genesis: Option<[u8; 32]>,
}

impl DevicesList {
    /// Writes the entry of the machine room `room` with its `genesis` pin (an enrolment writes it
    /// with no profiles; a rebinding writes the pin it read).
    ///
    /// # Errors
    /// [`DevicesListError::EmptyLabel`], [`DevicesListError::Encode`].
    pub fn set_machine(
        &self,
        room: [u8; 16],
        label: &str,
        genesis: Option<[u8; 32]>,
        profiles: &[String],
    ) -> Result<(), DevicesListError> {
        if label.trim().is_empty() {
            return Err(DevicesListError::EmptyLabel);
        }
        let mut value = HashMap::new();
        value.insert(KEY_LABEL.to_owned(), LoroValue::from(label));
        let list: Vec<LoroValue> = profiles
            .iter()
            .map(|p| LoroValue::from(p.as_str()))
            .collect();
        value.insert(KEY_PROFILES.to_owned(), LoroValue::from(list));
        if let Some(genesis) = genesis {
            value.insert(KEY_GENESIS.to_owned(), LoroValue::from(hex(&genesis)));
        }
        self.write(MACHINES, &hex(&room), value)
    }

    /// Removes the entry of the machine room `room` (an owner's Remove of a connector) and every
    /// device's carried-heads slot of that room.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn remove_machine(&self, room: &[u8; 16]) -> Result<(), DevicesListError> {
        let machines = self.doc.get_map(MACHINES);
        let key = hex(room);
        let mut changed = false;
        if machines.get(&key).is_some() {
            machines
                .delete(&key)
                .map_err(|_| DevicesListError::Encode)?;
            changed = true;
        }
        let slots = self.doc.get_map(MACHINE_HEADS);
        let prefix = format!("{key}:");
        let mut doomed = Vec::new();
        slots.for_each(|slot, _| {
            if slot.starts_with(&prefix) {
                doomed.push(slot.to_owned());
            }
        });
        for slot in doomed {
            slots.delete(&slot).map_err(|_| DevicesListError::Encode)?;
            changed = true;
        }
        if changed {
            self.doc.commit();
        }
        Ok(())
    }

    /// Deletes every carried-heads slot of the device `member` (its `*:<member>` slots); `true`
    /// when one was deleted. The caller commits.
    pub(crate) fn remove_member_heads(&self, member: &[u8; 32]) -> Result<bool, DevicesListError> {
        let slots = self.doc.get_map(MACHINE_HEADS);
        let suffix = format!(":{}", hex(member));
        let mut doomed = Vec::new();
        slots.for_each(|slot, _| {
            if slot.ends_with(&suffix) {
                doomed.push(slot.to_owned());
            }
        });
        for slot in &doomed {
            slots.delete(slot).map_err(|_| DevicesListError::Encode)?;
        }
        Ok(!doomed.is_empty())
    }

    /// Writes the slot of the device `member` for the machine room `room`: the entry hashes of
    /// the member list it accepted, ascending and without duplicates. Nothing is written for no
    /// heads or when the slot already holds the same set; `true` when the slot was written. Only
    /// the device named by `member` calls this.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn set_machine_heads(
        &self,
        room: [u8; 16],
        member: [u8; 32],
        heads: &[[u8; 32]],
    ) -> Result<bool, DevicesListError> {
        let mut sorted = heads.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.is_empty() {
            return Ok(false);
        }
        let key = format!("{}:{}", hex(&room), hex(&member));
        if self.slot_heads(&key) == sorted {
            return Ok(false);
        }
        let list: Vec<LoroValue> = sorted
            .iter()
            .map(|h| LoroValue::from(hex(h).as_str()))
            .collect();
        let mut value = HashMap::new();
        value.insert(KEY_HEADS.to_owned(), LoroValue::from(list));
        self.write(MACHINE_HEADS, &key, value)?;
        Ok(true)
    }

    /// The carried heads of the machine room `room`: the union of every device's slot, ascending
    /// and without duplicates. A slot whose key does not end in a 64-hex member id contributes
    /// nothing.
    #[must_use]
    pub fn machine_heads(&self, room: &[u8; 16]) -> Vec<[u8; 32]> {
        let prefix = format!("{}:", hex(room));
        let mut out: Vec<[u8; 32]> = entries(&self.doc.get_map(MACHINE_HEADS))
            .into_iter()
            .filter(|(key, _)| {
                key.strip_prefix(&prefix)
                    .is_some_and(|member| unhex::<32>(member).is_some())
            })
            .flat_map(|(_, fields)| heads_of(&fields))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The heads in one slot, ascending (empty for an absent or odd slot).
    fn slot_heads(&self, key: &str) -> Vec<[u8; 32]> {
        entries(&self.doc.get_map(MACHINE_HEADS))
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, fields)| heads_of(&fields))
            .unwrap_or_default()
    }

    /// Every enrolled connector, sorted by room id.
    #[must_use]
    pub fn machines(&self) -> Vec<MachineEntry> {
        let mut out: Vec<MachineEntry> = entries(&self.doc.get_map(MACHINES))
            .into_iter()
            .filter_map(|(key, fields)| {
                let profiles = match fields.get(KEY_PROFILES) {
                    Some(LoroValue::List(list)) => list
                        .iter()
                        .filter_map(|v| match v {
                            LoroValue::String(s) => Some(s.to_string()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                Some(MachineEntry {
                    room: unhex(&key)?,
                    label: string_field(&fields, KEY_LABEL)?,
                    profiles,
                    genesis: string_field(&fields, KEY_GENESIS).and_then(|g| unhex(&g)),
                })
            })
            .collect();
        out.sort_by_key(|machine| machine.room);
        out
    }

    /// The machine room the profile `profile` is bound to: the first entry by room id that
    /// lists it.
    #[must_use]
    pub fn machine_of_profile(&self, profile: &str) -> Option<[u8; 16]> {
        self.machines()
            .into_iter()
            .find(|m| m.profiles.iter().any(|p| p == profile))
            .map(|m| m.room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_entry_round_trips_and_a_profile_binds_to_the_first_room() {
        let list = DevicesList::new(1);
        list.set_machine(
            [0xc1; 16],
            "Laser PC",
            Some([0x9e; 32]),
            &["p-1".into(), "p-2".into()],
        )
        .unwrap();
        list.set_machine([0xc0; 16], "Plotter", None, &["p-2".into()])
            .unwrap();
        assert_eq!(list.machines()[1].genesis, Some([0x9e; 32]));
        assert_eq!(list.machines()[0].genesis, None);
        assert_eq!(list.machines().len(), 2);
        assert_eq!(list.machines()[0].label, "Plotter");
        assert_eq!(list.machine_of_profile("p-2"), Some([0xc0; 16]));
        assert_eq!(list.machine_of_profile("p-1"), Some([0xc1; 16]));
        assert_eq!(list.machine_of_profile("p-9"), None);
        assert_eq!(
            list.set_machine([0xc2; 16], " ", None, &[]),
            Err(DevicesListError::EmptyLabel)
        );
        let other = DevicesList::from_snapshot(2, &list.snapshot().unwrap()).unwrap();
        assert_eq!(other.machines(), list.machines());
        other.remove_machine(&[0xc0; 16]).unwrap();
        assert_eq!(other.machine_of_profile("p-2"), Some([0xc1; 16]));
    }

    #[test]
    fn machine_heads_union_round_trips() {
        let (room, other) = ([0xc1; 16], [0xc2; 16]);
        let (a, b) = ([0xa1; 32], [0xb2; 32]);
        let list = DevicesList::new(1);
        list.set_machine(room, "Laser PC", None, &[]).unwrap();
        assert_eq!(list.machine_heads(&room), Vec::<[u8; 32]>::new());
        assert!(
            list.set_machine_heads(room, a, &[[3; 32], [1; 32], [3; 32]])
                .unwrap()
        );
        assert!(
            !list
                .set_machine_heads(room, a, &[[1; 32], [3; 32]])
                .unwrap(),
            "the same set writes nothing"
        );
        assert!(!list.set_machine_heads(room, b, &[]).unwrap());
        let peer = DevicesList::from_snapshot(2, &list.snapshot().unwrap()).unwrap();
        assert!(
            peer.set_machine_heads(room, b, &[[2; 32], [3; 32]])
                .unwrap()
        );
        assert!(peer.set_machine_heads(other, b, &[[9; 32]]).unwrap());
        list.import_updates(&peer.snapshot().unwrap()).unwrap();
        assert_eq!(list.machine_heads(&room), vec![[1; 32], [2; 32], [3; 32]]);
        assert_eq!(list.machine_heads(&other), vec![[9; 32]]);
        // A slot moves forward on its own device, the other slot stays.
        assert!(list.set_machine_heads(room, a, &[[4; 32]]).unwrap());
        assert_eq!(list.machine_heads(&room), vec![[2; 32], [3; 32], [4; 32]]);
        // Removing a device takes its slots in every room and no other device's.
        let gone = DevicesList::from_snapshot(3, &list.snapshot().unwrap()).unwrap();
        gone.remove_device(&b).unwrap();
        assert_eq!(gone.machine_heads(&room), vec![[4; 32]]);
        assert_eq!(gone.machine_heads(&other), Vec::<[u8; 32]>::new());
        // Remove takes the entry and its slots, not another room's.
        list.remove_machine(&room).unwrap();
        assert_eq!(list.machine_heads(&room), Vec::<[u8; 32]>::new());
        assert_eq!(list.machine_heads(&other), vec![[9; 32]]);
        assert_eq!(list.machines(), Vec::new());
    }
}
