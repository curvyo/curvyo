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

use std::collections::HashMap;

use loro::LoroValue;

use crate::devices_list::{DevicesList, DevicesListError, entries};
use crate::devices_list_fields::{hex, string_field, unhex};

const MACHINES: &str = "machines";
const KEY_LABEL: &str = "label";
const KEY_PROFILES: &str = "profiles";
const KEY_GENESIS: &str = "genesis";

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

    /// Removes the entry of the machine room `room` (an owner's Remove of a connector).
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn remove_machine(&self, room: &[u8; 16]) -> Result<(), DevicesListError> {
        let machines = self.doc.get_map(MACHINES);
        let key = hex(room);
        if machines.get(&key).is_none() {
            return Ok(());
        }
        machines
            .delete(&key)
            .map_err(|_| DevicesListError::Encode)?;
        self.doc.commit();
        Ok(())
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
}
