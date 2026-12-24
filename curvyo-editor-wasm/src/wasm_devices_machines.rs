//! The device group's enrolled connectors for the page (`specs/yccg-cloud` plan D3.3, D3.8):
//! pass-throughs to the group glue's `machines` map.

use wasm_bindgen::prelude::*;

use crate::wasm_devices::WasmDeviceGroup;

#[wasm_bindgen]
impl WasmDeviceGroup {
    /// The enrolled connectors as JSON `[{room, label, profiles, genesis, heads}]`.
    #[must_use]
    pub fn machines_json(&self) -> String {
        self.glue.machines_json()
    }

    /// Whether this device is an admin of the group (it may enrol, ux-notes 22.3).
    #[must_use]
    pub fn is_group_admin(&self) -> bool {
        self.glue.is_group_admin()
    }

    /// This device's own name in the devices list.
    #[must_use]
    pub fn own_name(&self) -> String {
        self.glue.own_name()
    }

    /// Writes the connector of machine room `room` (32 hex) named `label`, its room's genesis
    /// hash `genesis` (64 hex, from the enrolment), bound to `profiles` (a JSON array of profile
    /// ids).
    pub fn set_machine(
        &mut self,
        room: &str,
        label: &str,
        genesis: &str,
        profiles_json: &str,
    ) -> bool {
        let profiles: Vec<String> = serde_json::from_str(profiles_json).unwrap_or_default();
        self.glue.set_machine(room, label, genesis, &profiles)
    }

    /// Binds `profile` to the connector of `room` (32 hex), or to none with `room` empty.
    pub fn bind_profile(&mut self, profile: &str, room: &str) -> bool {
        self.glue.bind_profile(profile, room)
    }

    /// Removes the connector of `room` (32 hex) from the devices list.
    pub fn remove_machine(&mut self, room: &str) -> bool {
        self.glue.remove_machine(room)
    }

    /// Writes the member-list heads of `room` (32 hex) this device accepted (`heads_json`, a JSON
    /// array of 64-hex hashes) into its own slot; `false` when nothing was written.
    pub fn set_machine_heads(&mut self, room: &str, heads_json: &str) -> bool {
        self.glue.set_machine_heads(room, heads_json)
    }

    /// The machine room `profile` is bound to (32 hex), empty when none.
    #[must_use]
    pub fn machine_of_profile(&self, profile: &str) -> String {
        self.glue.machine_of_profile(profile)
    }
}
