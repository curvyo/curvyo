//! The device group's enrolled connectors as the page reads and writes them (`specs/yccg-cloud`
//! adrs.md §d.2.4 step 4, §d.7 A1; criteria 67, 85, 92): the devices list's `machines` map, its
//! profile bindings, and whether this device may enrol (a group admin, ux-notes 22.3).

use curvyo_crypto_core::keyring::Role;

use super::DeviceGroupGlue;
use crate::session::hex;

/// A room id from 32 hex characters.
fn room_of(text: &str) -> Option<[u8; 16]> {
    if text.len() != 32 {
        return None;
    }
    let mut room = [0; 16];
    for (i, byte) in room.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(room)
}

/// A genesis hash from 64 hex characters.
fn genesis_of(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut hash = [0; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(hash)
}

impl DeviceGroupGlue {
    /// The enrolled connectors as JSON: `[{room, label, profiles, genesis, heads}]`, by room id
    /// (one machine per connector, Frage 3fhf A); `genesis` is the room's pinned root (64 hex) or
    /// `null`, `heads` the carried heads of its member list (64 hex each, ascending): the union of
    /// every group device's slot.
    #[must_use]
    pub fn machines_json(&self) -> String {
        let rows: Vec<serde_json::Value> = self
            .list
            .machines()
            .into_iter()
            .map(|m| {
                serde_json::json!({
                    "room": hex(&m.room),
                    "label": m.label,
                    "profiles": m.profiles,
                    "genesis": m.genesis.map(|g| hex(&g)),
                    "heads": self
                        .list
                        .machine_heads(&m.room)
                        .iter()
                        .map(|h| hex(h))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        serde_json::Value::Array(rows).to_string()
    }

    /// Whether this device is an admin of its group: the owner of every machine room it enrols.
    #[must_use]
    pub fn is_group_admin(&self) -> bool {
        self.client
            .keyring()
            .is_some_and(|k| k.role(&self.client.me()) == Some(Role::Admin))
    }

    /// Writes the connector of the machine room `room` (32 hex) named `label`, its genesis pin
    /// `genesis` (64 hex, the enrolment's) and the bound `profiles`; `false` for an id, pin or
    /// name that is not one. An existing entry keeps its pin.
    pub fn set_machine(
        &mut self,
        room: &str,
        label: &str,
        genesis: &str,
        profiles: &[String],
    ) -> bool {
        let Some(room) = room_of(room) else {
            return false;
        };
        let Some(pin) = genesis_of(genesis) else {
            return false;
        };
        let kept = self
            .list
            .machines()
            .into_iter()
            .find(|m| m.room == room)
            .and_then(|m| m.genesis);
        if self
            .list
            .set_machine(room, label, kept.or(Some(pin)), profiles)
            .is_err()
        {
            return false;
        }
        self.files_changed = true;
        self.bump();
        self.export_list();
        self.pump();
        true
    }

    /// Binds the profile `profile` to the connector of `room` (32 hex), or to none (`room` empty):
    /// it leaves every other entry, so a profile is bound once.
    pub fn bind_profile(&mut self, profile: &str, room: &str) -> bool {
        let target = if room.is_empty() {
            None
        } else {
            let Some(room) = room_of(room) else {
                return false;
            };
            Some(room)
        };
        let mut changed = false;
        for machine in self.list.machines() {
            let has = machine.profiles.iter().any(|p| p == profile);
            let wants = target == Some(machine.room);
            if has == wants {
                continue;
            }
            let mut profiles = machine.profiles.clone();
            if wants {
                profiles.push(profile.to_owned());
            } else {
                profiles.retain(|p| p != profile);
            }
            if self
                .list
                .set_machine(machine.room, &machine.label, machine.genesis, &profiles)
                .is_ok()
            {
                changed = true;
            }
        }
        if changed {
            self.files_changed = true;
            self.bump();
            self.export_list();
            self.pump();
        }
        true
    }

    /// An owner's Remove of a connector (ux-notes 22.11): its entry leaves the list.
    pub fn remove_machine(&mut self, room: &str) -> bool {
        let Some(room) = room_of(room) else {
            return false;
        };
        if self.list.remove_machine(&room).is_err() {
            return false;
        }
        self.files_changed = true;
        self.bump();
        self.export_list();
        self.pump();
        true
    }

    /// Writes the heads of the member list of `room` (32 hex) this device accepted into its own
    /// slot (`heads_json`: a JSON array of 64-hex hashes). Nothing is written, and `false`
    /// returned, for a room that has no entry in the list, a text that is not a list of hashes, no
    /// heads, or the set the slot already holds. Never touches another device's slot.
    pub fn set_machine_heads(&mut self, room: &str, heads_json: &str) -> bool {
        let Some(room) = room_of(room) else {
            return false;
        };
        if !self.list.machines().iter().any(|m| m.room == room) {
            return false;
        }
        let Ok(texts) = serde_json::from_str::<Vec<String>>(heads_json) else {
            return false;
        };
        let Some(heads) = texts
            .iter()
            .map(|t| genesis_of(t))
            .collect::<Option<Vec<[u8; 32]>>>()
        else {
            return false;
        };
        let me = self.client.me().0;
        if !matches!(self.list.set_machine_heads(room, me, &heads), Ok(true)) {
            return false;
        }
        self.files_changed = true;
        self.bump();
        self.export_list();
        self.pump();
        true
    }

    /// This device's own name as the devices list holds it (`Hello.client_name`, criterion 93).
    #[must_use]
    pub fn own_name(&self) -> String {
        self.list
            .label(&self.client.me().0)
            .or_else(|| self.own_label.clone())
            .unwrap_or_default()
    }

    /// The machine room a profile is bound to, as 32 hex; empty when none.
    #[must_use]
    pub fn machine_of_profile(&self, profile: &str) -> String {
        self.list
            .machine_of_profile(profile)
            .map(|room| hex(&room))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::room_of;

    #[test]
    fn d3_a_room_id_reads_from_32_hex() {
        assert_eq!(room_of(&"c0".repeat(16)), Some([0xc0; 16]));
        assert_eq!(room_of("c0"), None);
        assert_eq!(room_of(&"zz".repeat(16)), None);
    }
}
