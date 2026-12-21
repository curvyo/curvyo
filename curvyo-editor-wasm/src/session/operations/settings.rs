//! The Settings block of selected operations (`specs/0028` criteria 24 to 27; ADR 0054 §2, §3):
//! the state each operation's numbers are in through the laser rule, and the writes of Use
//! material, Own numbers, Edit settings and Reset to material, each one step.

use std::collections::HashMap;

use curvyo_document_core::{NodeId, OperationSnapshot, SettingsStep, SettingsWrite};
use curvyo_laser_core::library::Material;
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{
    Field, Passes, PickKind, PowerPercent, Role, SettingsDamage, SettingsRead, SettingsState,
    StoredSettings, TypedNumber, edit_number, read_options, read_settings, reset_to_material,
    resolve, use_material, use_own_numbers, use_pick,
};
use curvyo_laser_core::{DefaultNumbers, FeedRate, set_watts};

use super::super::Session;
use super::super::library_journal::short_name;

/// The longest skip notice (criterion 27).
const SKIP_NOTICE_CHARS: usize = 70;

/// The number typed into a settings field, or its chip text (UX notes §8.3): power 1 to 100
/// rounded to 0.1 %, speed a whole 1 to the machine's maximum feed, passes 1 to 20.
///
/// # Errors
/// The chip text.
pub(in crate::session) fn typed_number(
    field: Field,
    value: f64,
    max_feed: FeedRate,
) -> Result<TypedNumber, String> {
    if !value.is_finite() {
        return Err(match field {
            Field::Power => "Enter a number.".to_owned(),
            Field::Speed | Field::Passes => "Enter a whole number.".to_owned(),
        });
    }
    let whole = || {
        // a finite, whole, non-negative number below 2^53
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (value.fract() == 0.0 && (0.0..9.0e15).contains(&value)).then_some(value as u64)
    };
    match field {
        Field::Power => (1.0..=100.0)
            .contains(&value)
            .then(|| PowerPercent::rounded(value))
            .flatten()
            .map(TypedNumber::Power)
            .ok_or_else(|| "Power is 1 to 100 %.".to_owned()),
        Field::Speed => {
            let n = whole().ok_or_else(|| "Enter a whole number.".to_owned())?;
            FeedRate::new(n)
                .filter(|speed| speed.get() <= max_feed.get())
                .map(TypedNumber::Speed)
                .ok_or_else(|| format!("Speed is 1 to {} mm/min.", max_feed.get()))
        }
        Field::Passes => {
            let n = whole().ok_or_else(|| "Enter a whole number.".to_owned())?;
            Passes::new(n)
                .map(TypedNumber::Passes)
                .ok_or_else(|| "Passes are 1 to 20.".to_owned())
        }
    }
}

/// The field of its stored name.
pub(in crate::session) fn field_of(name: &str) -> Option<Field> {
    match name {
        "power" => Some(Field::Power),
        "speed" => Some(Field::Speed),
        "passes" => Some(Field::Passes),
        _ => None,
    }
}

/// An operation of the active laser page with what its settings read.
pub(in crate::session) struct SettingsTarget {
    pub(in crate::session) id: NodeId,
    pub(in crate::session) name: String,
    pub(in crate::session) kind: OperationKind,
    pub(in crate::session) read: SettingsRead,
    pub(in crate::session) state: SettingsState,
}

/// What operation `op` of kind `kind` reads for its numbers, an absent register as own numbers
/// from `defaults`, its copy's pair (`specs/0150` criterion 15): damaged `op_options` make the
/// whole operation read as Damaged settings, so nothing runs and no material command writes it
/// (ADR 0056 §6; the kind of damage is not shown).
pub(in crate::session) fn operation_read(
    op: &OperationSnapshot,
    kind: OperationKind,
    defaults: DefaultNumbers,
) -> SettingsRead {
    if read_options(op.options.as_ref(), kind).is_err() {
        return SettingsRead::Damaged(SettingsDamage::NotAMap);
    }
    read_settings(op.settings.as_ref(), kind, defaults)
}

pub(super) fn plain(stored: &StoredSettings) -> Option<serde_json::Map<String, serde_json::Value>> {
    match stored.to_value() {
        serde_json::Value::Object(map) => Some(map),
        _ => None,
    }
}

impl Session {
    /// The operation `id` of the active laser page with its settings, `None` for another page, a
    /// grid row or an unknown kind (those have no settings line).
    pub(in crate::session) fn settings_target(&self, id: NodeId) -> Option<SettingsTarget> {
        self.settings_targets(&[id]).pop()
    }

    /// [`Self::settings_target`] of each of `ids` in their order, the page's operations, copy and
    /// profile read once for all of them (a read per operation made a view of 145 rows take
    /// 100 ms).
    pub(in crate::session) fn settings_targets(&self, ids: &[NodeId]) -> Vec<SettingsTarget> {
        let Some(active) = self.active_operations() else {
            return Vec::new();
        };
        let by_id: HashMap<NodeId, &OperationSnapshot> =
            active.operations.iter().map(|op| (op.id, op)).collect();
        let defaults = self.active_defaults();
        let profile = self.active_profile_id().unwrap_or_default();
        let library = self.materials.library().reads();
        ids.iter()
            .filter_map(|id| {
                let op = by_id.get(id)?;
                if op.grid {
                    return None;
                }
                let kind = OperationKind::parse(op.kind.as_deref()?)?;
                let read = operation_read(op, kind, defaults);
                let state = resolve(&read, kind, library, &profile);
                Some(SettingsTarget {
                    id: *id,
                    name: op.name.clone(),
                    kind,
                    read,
                    state,
                })
            })
            .collect()
    }

    /// The default pair of the active laser page's copy (`specs/0150` criterion 1), the built-in
    /// pair outside one.
    pub(in crate::session) fn active_defaults(&self) -> DefaultNumbers {
        self.active_copy().map_or(DefaultNumbers::BUILT_IN, |copy| {
            copy.read.copy.values.defaults
        })
    }

    /// The machine's maximum feed of the active laser page.
    pub(in crate::session) fn active_max_feed(&self) -> FeedRate {
        self.active_copy()
            .map_or(FeedRate::DEFAULT, |copy| copy.read.copy.values.max_feed)
    }

    /// The feed limit the active laser page's job runs at: its active head's, never above the
    /// machine's (`specs/qg91-machine-heads` criterion 4). The Speed field's range stays
    /// [`Self::active_max_feed`], the controller's.
    pub(in crate::session) fn active_feed_limit(&self) -> FeedRate {
        self.active_copy().map_or(FeedRate::DEFAULT, |copy| {
            copy.read.copy.effective().max_feed
        })
    }

    /// Picks material `material` for the operations `ids` (criteria 25, 27), one step "Use
    /// material", typed numbers cleared, also on a re-pick. An operation whose kind has no set in
    /// the material is skipped and named in the notice. Whether anything was written.
    pub fn use_material_on(&mut self, ids: &[NodeId], material: &str) -> bool {
        self.operations.notice = None;
        let Some(found) = self.materials.library().find(material).cloned() else {
            return false;
        };
        let (writes, skipped) = self.material_writes(ids, &found);
        self.operations.notice = skip_notice(&skipped, &found.name);
        self.write_settings_step(SettingsStep::UseMaterial, &writes)
    }

    /// The writes of Use material for `ids`: per operation exactly [`use_material`], and the
    /// operations (name, missing kind) whose kind has no set in `found`.
    pub(super) fn material_writes(
        &self,
        ids: &[NodeId],
        found: &Material,
    ) -> (Vec<SettingsWrite>, Vec<(String, &'static str)>) {
        let profile = self.active_profile_id().unwrap_or_default();
        let mut writes = Vec::new();
        let mut skipped = Vec::new();
        for target in self.settings_targets(ids) {
            match use_material(found, &profile, target.kind, &target.read) {
                Ok(stored) => {
                    let set_w = set_watts(found, &profile, target.kind, PickKind::Best);
                    writes.push(SettingsWrite {
                        operation: target.id,
                        value: plain(&self.stamped(stored, set_w)),
                    });
                }
                Err(kind) => skipped.push((target.name, kind.label())),
            }
        }
        (writes, skipped)
    }

    /// The pick pick (`specs/0146` criteria 13, 14, 15): each operation of `ids` that points to a
    /// material follows its pick `pick`, the numbers as the material has them now and typed
    /// numbers cleared, also for the pick it already follows; one step "Use pick". An operation
    /// whose material lacks that pick for this laser is skipped and named in the notice. Whether
    /// anything was written.
    pub fn use_pick_on(&mut self, ids: &[NodeId], pick: &str) -> bool {
        self.operations.notice = None;
        let Some(pick) = PickKind::parse(pick) else {
            return false;
        };
        let profile = self.active_profile_id().unwrap_or_default();
        let mut writes = Vec::new();
        let mut skipped: Vec<(String, &'static str)> = Vec::new();
        let mut material_name = String::new();
        for target in self.settings_targets(ids) {
            let SettingsRead::Stored(stored) = &target.read else {
                continue;
            };
            let Some(link) = &stored.material else {
                continue;
            };
            let found = self.materials.library().find(&link.id);
            if let Some(Ok(next)) =
                found.map(|m| use_pick(m, &profile, target.kind, pick, &target.read))
            {
                let set_w = self.material_set_watts(&link.id, target.kind, pick);
                writes.push(SettingsWrite {
                    operation: target.id,
                    value: plain(&self.stamped(next, set_w)),
                });
            } else {
                link.name.clone_into(&mut material_name);
                skipped.push((target.name, pick.label()));
            }
        }
        self.operations.notice = skip_notice(&skipped, &material_name);
        self.write_settings_step(SettingsStep::UsePick, &writes)
    }

    /// "Own numbers" (or "No material") in the pick (criterion 25): the link and typed numbers of
    /// the operations `ids` go, the numbers that ran stay as own numbers. One step "Use own
    /// numbers". Whether anything was written.
    pub fn use_own_numbers_on(&mut self, ids: &[NodeId]) -> bool {
        self.operations.notice = None;
        let writes = self.own_number_writes(ids);
        self.write_settings_step(SettingsStep::UseOwnNumbers, &writes)
    }

    /// The writes of Own numbers for `ids`: the operations that point to a material or hold typed
    /// numbers, as [`use_own_numbers`] makes them.
    pub(super) fn own_number_writes(&self, ids: &[NodeId]) -> Vec<SettingsWrite> {
        self.settings_targets(ids)
            .into_iter()
            .filter_map(|target| {
                let stored = use_own_numbers(&target.read, &target.state, target.kind)?;
                Some(SettingsWrite {
                    operation: target.id,
                    value: plain(&stored),
                })
            })
            .collect()
    }

    /// Types `value` into the `field` of the `role` set (`main`, `outline`) of operation `id`
    /// (criterion 24, Frage 188 B), one step "Edit settings". Own numbers change; a linked
    /// operation keeps its link and stores the typed number, or drops it when it equals the
    /// material's. An operation without `op_settings` starts from its derived numbers
    /// (`specs/0150` criterion 14). `Ok(false)` when nothing is written.
    ///
    /// # Errors
    /// The chip text of UX notes §8.3.
    pub fn edit_operation_setting(
        &mut self,
        id: NodeId,
        role: &str,
        field: &str,
        value: f64,
    ) -> Result<bool, String> {
        self.operations.notice = None;
        let role = match role {
            "main" => Role::Main,
            "outline" => Role::Outline,
            _ => return Ok(false),
        };
        let field = field_of(field).ok_or_else(|| "Enter a number.".to_owned())?;
        let number = typed_number(field, value, self.active_max_feed())?;
        let Some(target) = self.settings_target(id) else {
            return Ok(false);
        };
        let Some(mut next) = edit_number(&target.read, &target.state, target.kind, role, number)
        else {
            return Ok(false);
        };
        // A typed power is set for the head on the machine now (`specs/qg91-machine-heads`
        // criterion 15); speed and passes keep what it remembers.
        if field == Field::Power {
            next = self.stamped(next, None);
        }
        let write = SettingsWrite {
            operation: id,
            value: plain(&next),
        };
        Ok(self.write_settings_step(SettingsStep::EditSettings, &[write]))
    }

    /// Reset to material (criterion 24): the typed numbers of operation `id` go, one step.
    /// Whether anything was written.
    pub fn reset_operation_to_material(&mut self, id: NodeId) -> bool {
        self.operations.notice = None;
        let Some(target) = self.settings_target(id) else {
            return false;
        };
        let Some(mut next) = reset_to_material(&target.read) else {
            return false;
        };
        if let Some(link) = next.material.clone() {
            let set_w = self.material_set_watts(&link.id, target.kind, link.pick);
            next = self.stamped(next, set_w);
        }
        let write = SettingsWrite {
            operation: id,
            value: plain(&next),
        };
        self.write_settings_step(SettingsStep::ResetToMaterial, &[write])
    }

    fn write_settings_step(&mut self, step: SettingsStep, writes: &[SettingsWrite]) -> bool {
        if writes.is_empty() {
            return false;
        }
        self.write_operations(writes, |document| {
            document
                .write_operation_settings(step, writes)
                .unwrap_or(false)
        })
    }

    /// Runs `commit`, which writes `writes` to the document in one step, and renews the Lasered
    /// grids of the operations written. Whether it wrote.
    pub(super) fn write_operations(
        &mut self,
        writes: &[SettingsWrite],
        commit: impl FnOnce(&curvyo_document_core::Document) -> bool,
    ) -> bool {
        self.recording_unguarded(|this| {
            // An operation is no node of the drawing: the drawing read is kept across the
            // settings write; a grid renewed below writes nodes and drops it.
            let done = this.keeping_read(|this| commit(&this.document));
            // A settings or material edit of a Lasered grid's row gives the grid a new id
            // (`specs/0112` criterion 11).
            if done {
                let rows: Vec<NodeId> = writes.iter().map(|w| w.operation).collect();
                this.renew_lasered_grids_of(&rows);
            }
            done
        })
    }
}

/// The skip notice of criterion 27, at most 70 characters: one operation by name, several by
/// count.
fn skip_notice(skipped: &[(String, &'static str)], material: &str) -> Option<String> {
    let (first, kind) = skipped.first()?;
    let text = if skipped.len() == 1 {
        format!(
            "{} skipped: {} has no {kind} set.",
            short_name(first),
            short_name(material)
        )
    } else if skipped.iter().all(|(_, k)| k == kind) {
        format!("{} operations skipped: no {kind} set.", skipped.len())
    } else {
        format!("{} operations skipped: no fitting set.", skipped.len())
    };
    Some(text.chars().take(SKIP_NOTICE_CHARS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_numbers_are_checked_against_their_ranges() {
        let max = FeedRate::new(6000).unwrap();
        assert_eq!(
            typed_number(Field::Power, 0.5, max),
            Err("Power is 1 to 100 %.".to_owned())
        );
        assert_eq!(
            typed_number(Field::Power, 60.25, max),
            Ok(TypedNumber::Power(PowerPercent::from_tenths(603).unwrap()))
        );
        assert_eq!(
            typed_number(Field::Speed, 6001.0, max),
            Err("Speed is 1 to 6000 mm/min.".to_owned())
        );
        assert_eq!(
            typed_number(Field::Speed, 10.5, max),
            Err("Enter a whole number.".to_owned())
        );
        assert_eq!(
            typed_number(Field::Passes, 21.0, max),
            Err("Passes are 1 to 20.".to_owned())
        );
    }

    #[test]
    fn the_skip_notice_names_one_and_counts_several() {
        assert_eq!(
            skip_notice(&[("Cut 2".to_owned(), "Cut")], "Birch 3 mm").as_deref(),
            Some("Cut 2 skipped: Birch 3 mm has no Cut set.")
        );
        let two = [("Cut 1".to_owned(), "Cut"), ("Cut 2".to_owned(), "Cut")];
        assert_eq!(
            skip_notice(&two, "Birch").as_deref(),
            Some("2 operations skipped: no Cut set.")
        );
        let long = "x".repeat(60);
        assert!(
            skip_notice(&[(long.clone(), "Cut")], &long)
                .unwrap()
                .chars()
                .count()
                <= 70
        );
    }
}
