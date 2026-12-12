//! The active head's watts measured against the watts each operation of the active laser page was
//! set for (`specs/qg91-machine-heads` criteria 13 to 23; `ux-notes.md` 12): remembering them,
//! the mismatch check lines and Scale power.

use curvyo_document_core::{NodeId, SettingsStep, SettingsWrite};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{
    ImageEdit, OptionEdit, PickKind, SettingsRead, StoredSettings, read_options,
};
use curvyo_laser_core::{
    OpticalPower, SpotSize, grouped, mismatch, remembered, scale_lowest, scale_settings, set_watts,
};

use super::super::Session;
use super::settings::{operation_read, plain};
use crate::session::output::view_json::{CheckActionView, CheckTargetView, CheckView};

/// From this many mismatching operations on, their lines fold into one (criterion 20, HU17).
const FOLD_AT: usize = 10;

/// One operation whose remembered watts differ from the active head's (criterion 18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct Mismatch {
    /// The operation.
    pub(in crate::session) id: NodeId,
    /// Its name.
    pub(in crate::session) name: String,
    /// The watts its power was set for.
    pub(in crate::session) set_for: OpticalPower,
    /// The active head's watts.
    pub(in crate::session) head: OpticalPower,
}

/// Watts as typed: "10 W", "12.5 W", "1,000 W" (`ux-notes.md` 12.4).
pub(in crate::session) fn watts_text(watts: OpticalPower) -> String {
    let tenths = watts.tenths();
    let whole = grouped(u64::from(tenths / 10));
    match tenths % 10 {
        0 => format!("{whole} W"),
        tenth => format!("{whole}.{tenth} W"),
    }
}

impl Session {
    /// The optical power of the active laser page's head; `None` without a head or watts
    /// (criterion 14).
    pub(in crate::session) fn active_head_watts(&self) -> Option<OpticalPower> {
        self.active_copy()?.read.copy.active()?.optical_power
    }

    /// The spot size of the active laser page's head, if set (criterion 27).
    pub(in crate::session) fn active_spot(&self) -> Option<SpotSize> {
        self.active_copy()?.read.copy.active()?.spot
    }

    /// The name of the active laser page's head, `None` without heads (criterion 23).
    pub(in crate::session) fn active_head_name(&self) -> Option<String> {
        Some(self.active_copy()?.read.copy.active()?.name.clone())
    }

    /// `next` remembering the watts its power is now set for (criterion 15): `set_w`, the
    /// material set's, else the active head's; nothing without head watts.
    pub(in crate::session) fn stamped(
        &self,
        mut next: StoredSettings,
        set_w: Option<OpticalPower>,
    ) -> StoredSettings {
        next.set_for_w = remembered(set_w, self.active_head_watts());
        next
    }

    /// The watts of the set `pick` of the material `material` that an operation of `kind` on the
    /// active page takes its numbers from.
    pub(in crate::session) fn material_set_watts(
        &self,
        material: &str,
        kind: OperationKind,
        pick: PickKind,
    ) -> Option<OpticalPower> {
        let profile = self.active_profile_id().unwrap_or_default();
        set_watts(
            self.materials.library().find(material)?,
            &profile,
            kind,
            pick,
        )
    }

    /// The operations of the active laser page whose remembered watts differ from the active
    /// head's, in list order (criterion 18).
    pub(in crate::session) fn head_mismatches(&self) -> Vec<Mismatch> {
        let Some(head) = self.active_head_watts() else {
            return Vec::new();
        };
        let Some(active) = self.active_operations() else {
            return Vec::new();
        };
        // Read once per view: only the stored watts matter, not the material's state.
        let defaults = self.active_defaults();
        active
            .operations
            .iter()
            .filter(|op| !op.grid)
            .filter_map(|op| {
                let kind = OperationKind::parse(op.kind.as_deref()?)?;
                let SettingsRead::Stored(stored) = operation_read(op, kind, defaults) else {
                    return None;
                };
                let (set_for, head) = mismatch(stored.set_for_w, Some(head))?;
                Some(Mismatch {
                    id: op.id,
                    name: op.name.clone(),
                    set_for,
                    head,
                })
            })
            .collect()
    }

    /// The check lines of the mismatches (criteria 18, 20; `ux-notes.md` 12.4): one warn line per
    /// operation with Scale power, folded into one line with Scale all from [`FOLD_AT`] on.
    pub(in crate::session) fn head_mismatch_checks(&self) -> Vec<CheckView> {
        let found = self.head_mismatches();
        let Some(first) = found.first() else {
            return Vec::new();
        };
        if found.len() >= FOLD_AT {
            let button = format!("{} operations", found.len());
            let after = format!(": set for other watts, head is {}.", watts_text(first.head));
            let ids: Vec<NodeId> = found.iter().map(|m| m.id).collect();
            return vec![CheckView {
                severity: "warn",
                text: format!("{button}{after}"),
                before: String::new(),
                button,
                after,
                count: found.len(),
                target: CheckTargetView::Operations {
                    ids: ids.clone(),
                    focus: None,
                },
                action: Some(CheckActionView {
                    label: "Scale all",
                    operations: ids,
                }),
            }];
        }
        found
            .into_iter()
            .map(|m| {
                let after = format!(
                    ": set for {}, head is {}.",
                    watts_text(m.set_for),
                    watts_text(m.head)
                );
                CheckView {
                    severity: "warn",
                    text: format!("{}{after}", m.name),
                    before: String::new(),
                    button: m.name,
                    after,
                    count: 1,
                    target: CheckTargetView::Operations {
                        ids: vec![m.id],
                        focus: None,
                    },
                    action: Some(CheckActionView {
                        label: "Scale power",
                        operations: vec![m.id],
                    }),
                }
            })
            .collect()
    }

    /// Scale power (criterion 19): the power of operation `id` converted from the watts it was
    /// set for to the active head's, one step "Scale power", no notice. Whether it wrote.
    pub fn scale_operation_power(&mut self, id: NodeId) -> bool {
        self.scale_powers(SettingsStep::ScalePower, |m| m.id == id)
    }

    /// Scale all (criterion 20): every mismatching operation scaled as by Scale power, one step
    /// "Scale all". Whether it wrote.
    pub fn scale_all_operation_power(&mut self) -> bool {
        self.scale_powers(SettingsStep::ScaleAll, |_| true)
    }

    fn scale_powers(&mut self, step: SettingsStep, pick: impl Fn(&Mismatch) -> bool) -> bool {
        self.operations.notice = None;
        let mut writes = Vec::new();
        let mut options = Vec::new();
        for m in self.head_mismatches().into_iter().filter(|m| pick(m)) {
            let Some(target) = self.settings_target(m.id) else {
                continue;
            };
            let SettingsRead::Stored(stored) = &target.read else {
                continue;
            };
            let next = scale_settings(stored, target.kind, m.set_for, m.head);
            writes.push(SettingsWrite {
                operation: m.id,
                value: plain(&next),
            });
            let power = next.overrides.main.power.unwrap_or(next.main.power);
            if let Some(map) = self.scaled_lowest(m.id, target.kind, power, &m) {
                options.push((m.id, map));
            }
        }
        if writes.is_empty() {
            return false;
        }
        self.write_operations(&writes, |document| {
            document
                .write_operation_settings_and_options(step, &writes, &options)
                .unwrap_or(false)
        })
    }

    /// The `op_options` of operation `id` with its Grey mode lowest power scaled with the power
    /// (adrs H11, Proposal); `None` when it has none to scale.
    fn scaled_lowest(
        &self,
        id: NodeId,
        kind: OperationKind,
        power: curvyo_laser_core::settings::PowerPercent,
        m: &Mismatch,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let active = self.active_operations()?;
        let op = active.operations.iter().find(|op| op.id == id)?;
        let options = read_options(op.options.as_ref(), kind).ok()?;
        let lowest = options.image.lowest_power_tenths;
        if lowest == 0 {
            return None;
        }
        let scaled = scale_lowest(lowest, power, m.set_for, m.head);
        let next = options.with(kind, OptionEdit::Image(ImageEdit::LowestPower(scaled)))?;
        match next.to_value(kind) {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watts_are_written_as_typed() {
        let w = |t| OpticalPower::from_tenths(t).unwrap();
        assert_eq!(watts_text(w(100)), "10 W");
        assert_eq!(watts_text(w(125)), "12.5 W");
        assert_eq!(watts_text(w(10_000)), "1,000 W");
    }
}
