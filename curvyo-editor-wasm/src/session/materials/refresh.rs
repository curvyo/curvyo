//! The stored numbers of laser operations across the open project (ADR 0054 §3; Frage 187 B+C;
//! `specs/0150` adrs.md decision 4): which operations point to a material and the values that
//! bring their stored numbers to the loaded library, at a material edit (no guard) and at a save
//! (with the guard), and the derived numbers an operation without `op_settings` gets written.

use curvyo_document_core::{NodeId, SettingsWrite};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{SettingsRead, read_settings, refresh};
use curvyo_laser_core::{OpticalPower, PROCESS_ID, read_copy, remembered, set_watts};

use super::super::Session;

/// One operation of a laser page with its kind, its stored settings and its page's profile id.
pub(in crate::session) struct LaserOperation {
    /// The operation.
    pub(in crate::session) id: NodeId,
    /// Its known kind.
    pub(in crate::session) kind: OperationKind,
    /// Its `op_settings` as read.
    pub(in crate::session) read: SettingsRead,
    /// The id of its page's profile copy, empty when the copy names none.
    pub(in crate::session) profile_id: String,
    /// Its laser page.
    pub(in crate::session) manufacturing: NodeId,
    /// Whether it has no `op_settings`, so `read` is derived from its copy's pair.
    pub(in crate::session) derived: bool,
    /// The watts of its page's active head (`specs/qg91-machine-heads` criterion 15).
    pub(in crate::session) head_w: Option<OpticalPower>,
}

impl LaserOperation {
    /// The id of the material it points to.
    pub(in crate::session) fn material_id(&self) -> Option<&str> {
        match &self.read {
            SettingsRead::Stored(stored) => stored.material.as_ref().map(|link| link.id.as_str()),
            SettingsRead::Damaged(_) => None,
        }
    }
}

/// Plain values of a value the laser rule returned (always a map).
fn plain(value: serde_json::Value) -> Option<serde_json::Map<String, serde_json::Value>> {
    match value {
        serde_json::Value::Object(map) => Some(map),
        _ => None,
    }
}

impl Session {
    /// Every operation of a known kind on every laser page of the project, grid rows left out.
    pub(in crate::session) fn laser_operations(&self) -> Vec<LaserOperation> {
        let mut out = Vec::new();
        for manufacturing in self.document.manufacturings() {
            if manufacturing.process != PROCESS_ID {
                continue;
            }
            let copy = read_copy(
                manufacturing.profile.as_ref(),
                manufacturing.legacy_machine_name.as_deref(),
            );
            let defaults = copy.copy.values.defaults;
            let head_w = copy.copy.active().and_then(|head| head.optical_power);
            let profile_id = copy.copy.id.unwrap_or_default();
            let Ok(operations) = self.document.operations(manufacturing.id) else {
                continue;
            };
            for op in operations {
                let Some(kind) = op.kind.as_deref().and_then(OperationKind::parse) else {
                    continue;
                };
                if op.grid {
                    continue;
                }
                out.push(LaserOperation {
                    id: op.id,
                    kind,
                    read: read_settings(op.settings.as_ref(), kind, defaults),
                    profile_id: profile_id.clone(),
                    manufacturing: manufacturing.id,
                    derived: op.settings.is_none(),
                    head_w,
                });
            }
        }
        out
    }

    /// The values that refresh the stored numbers of the linked operations: of the material
    /// `only` (a material edit, no guard) or of every material (`None`, the save, with the guard).
    pub(in crate::session) fn refreshed_settings(&self, only: Option<&str>) -> Vec<SettingsWrite> {
        let reads = self.materials.library().reads();
        self.laser_operations()
            .into_iter()
            .filter(|op| op.material_id().is_some())
            .filter(|op| only.is_none_or(|id| op.material_id() == Some(id)))
            .filter_map(|op| {
                let mut value = refresh(&op.read, op.kind, reads, &op.profile_id, only.is_none())?;
                // Refreshed numbers are set for the material set's watts, else the page head's;
                // a typed power (Scale power's too) runs instead and keeps what it remembers.
                let typed_power =
                    value.overrides.main.power.is_some() || value.overrides.outline.power.is_some();
                if let Some(link) = value.material.as_ref().filter(|_| !typed_power) {
                    let set_w = self
                        .materials
                        .library()
                        .find(&link.id)
                        .and_then(|material| {
                            set_watts(material, &op.profile_id, op.kind, link.pick)
                        });
                    value.set_for_w = remembered(set_w, op.head_w);
                }
                Some(SettingsWrite {
                    operation: op.id,
                    value: plain(value.to_value()),
                })
            })
            .collect()
    }

    /// The derived numbers of every operation without `op_settings` (known kind, no grid row) of
    /// the laser page `only`, or of every laser page (`None`), as the writes that store them: the
    /// pair of each page's copy as it is now (`specs/0150` adrs.md decision 4 b, c).
    pub(in crate::session) fn derived_fills(&self, only: Option<NodeId>) -> Vec<SettingsWrite> {
        self.laser_operations()
            .into_iter()
            .filter(|op| op.derived && only.is_none_or(|id| op.manufacturing == id))
            .filter_map(|op| match op.read {
                SettingsRead::Stored(stored) => Some(SettingsWrite {
                    operation: op.id,
                    value: plain(stored.to_value()),
                }),
                SettingsRead::Damaged(_) => None,
            })
            .collect()
    }

    /// The save refresh (Frage 187 C) and, for a save that changes the project, the derived
    /// numbers of every operation without `op_settings` (`specs/0150` criterion 16): one reserved
    /// commit, no step and no History row, before the file text is taken; nothing is committed
    /// when nothing differs, so a save of an unchanged project writes nothing.
    pub(in crate::session) fn refresh_material_numbers_for_save(&mut self) {
        let mut writes = self.refreshed_settings(None);
        // And the plotter links' values last seen (`specs/0159` L5).
        writes.extend(self.cutter_link_refreshes());
        if self.is_dirty() {
            writes.extend(self.derived_fills(None));
        }
        if writes.is_empty() {
            return;
        }
        let _ = self.document.refresh_material_numbers(&writes);
    }
}
