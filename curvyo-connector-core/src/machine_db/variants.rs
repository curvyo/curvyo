//! Expands an entry's `[[variants]]` into the combinations a maker can pick, exactly as the
//! database's own `scripts/machines.py` does (ADR 5wxg decision 8).

use std::collections::BTreeSet;

use thiserror::Error;

use super::entry::{Entry, Kind, Sourced, Values};
use crate::millimetres::Millimetres;

/// One interchangeable choice of an axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The variant's id.
    pub id: String,
    /// The name people see.
    pub name: String,
}

/// An axis of choices (`module`, `extension`); the first choice is the default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Axis {
    /// The axis name as the entry writes it.
    pub name: String,
    /// Its choices in file order, at least two.
    pub choices: Vec<Choice>,
}

/// A buildable machine: the entry's base values with one variant per axis laid over them.
#[derive(Debug, Clone, PartialEq)]
pub struct Combination {
    /// The entry's id.
    pub entry: String,
    /// The entry's kind: a family builds a machine only from its own (MS14).
    pub kind: Option<Kind>,
    /// `<entry id>--<variant id>--<variant id>`, the entry's id when it has no variants.
    pub id: String,
    /// `<name> (<variant name>, <variant name>)`.
    pub name: String,
    /// The values; a key on which two chosen variants disagree is absent.
    pub values: Values,
    /// The keys left out because two chosen variants disagree, as `table.key`.
    pub left_out: Vec<String>,
}

impl Combination {
    /// The travel along X and Y, absent when no source states it for this choice.
    #[must_use]
    pub fn work_area(&self) -> Option<[Millimetres; 2]> {
        self.values.machine.work_area.as_ref().map(|a| a.v)
    }

    /// The controller's key.
    #[must_use]
    pub fn controller(&self) -> Option<&str> {
        self.values
            .machine
            .controller
            .as_ref()
            .map(|c| c.v.as_str())
    }
}

/// Why a choice of variants cannot be picked.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PickError {
    /// The list is not one variant id per axis.
    #[error("not one choice per axis: {0}")]
    NotOnePerAxis(String),
    /// The chosen variants state no work area, and nothing is guessed.
    #[error("no work area for this choice")]
    NoWorkArea,
}

impl Entry {
    /// The axes of the entry's variants in the order they first appear in the file; none for an
    /// entry without variants.
    #[must_use]
    pub fn axes(&self) -> Vec<Axis> {
        let mut axes: Vec<Axis> = Vec::new();
        for variant in &self.variants {
            let picked = Choice {
                id: variant.id.clone(),
                name: variant.name.clone(),
            };
            match axes.iter_mut().find(|a| a.name == variant.axis) {
                Some(found) => found.choices.push(picked),
                None => axes.push(Axis {
                    name: variant.axis.clone(),
                    choices: vec![picked],
                }),
            }
        }
        axes
    }

    /// The default choice of every axis: the first variant of each.
    #[must_use]
    pub fn default_choice(&self) -> Vec<String> {
        self.axes()
            .iter()
            .filter_map(|a| a.choices.first().map(|c| c.id.clone()))
            .collect()
    }

    /// Every combination, those without a work area included, in the order of the database's
    /// script: the last axis changes fastest.
    #[must_use]
    pub fn combinations(&self) -> Vec<Combination> {
        let axes = self.axes();
        let mut chosen: Vec<Vec<String>> = vec![Vec::new()];
        for axis in &axes {
            chosen = chosen
                .iter()
                .flat_map(|prefix| {
                    axis.choices.iter().map(move |c| {
                        let mut next = prefix.clone();
                        next.push(c.id.clone());
                        next
                    })
                })
                .collect();
        }
        chosen.iter().map(|ids| self.expand(ids)).collect()
    }

    /// The combination of the variants `ids`, one id per axis in axis order (none for an entry
    /// without variants).
    ///
    /// # Errors
    /// [`PickError::NotOnePerAxis`] for another list, [`PickError::NoWorkArea`] when the chosen
    /// variants state no work area (or disagree on it).
    pub fn combination(&self, ids: &[&str]) -> Result<Combination, PickError> {
        let axes = self.axes();
        let one_each = ids.len() == axes.len()
            && axes
                .iter()
                .zip(ids)
                .all(|(axis, id)| axis.choices.iter().any(|c| c.id == *id));
        if !one_each {
            return Err(PickError::NotOnePerAxis(ids.join(", ")));
        }
        let owned: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
        let combination = self.expand(&owned);
        if combination.work_area().is_none() {
            return Err(PickError::NoWorkArea);
        }
        Ok(combination)
    }

    fn expand(&self, ids: &[String]) -> Combination {
        let picked: Vec<&super::entry::Variant> = ids
            .iter()
            .filter_map(|id| self.variants.iter().find(|v| v.id == *id))
            .collect();
        let mut left_out = Vec::new();
        let mut values = self.values.clone();
        // One line per key a variant may state.
        macro_rules! key {
            ($table:ident . $field:ident, $name:literal) => {
                values.$table.$field = fold(
                    self.values.$table.$field.as_ref(),
                    picked.iter().map(|v| v.values.$table.$field.as_ref()),
                    $name,
                    &mut left_out,
                );
            };
        }
        key!(machine.work_area, "machine.work_area");
        key!(machine.controller, "machine.controller");
        key!(machine.max_speed, "machine.max_speed");
        key!(machine.homing, "machine.homing");
        key!(laser.optical_power, "laser.optical_power_w");
        key!(laser.wavelength, "laser.wavelength_nm");
        key!(laser.s_max, "laser.s_max");
        key!(laser.air_assist, "laser.air_assist");
        key!(cnc.z_travel, "cnc.z_travel");
        key!(cnc.spindle_rpm, "cnc.spindle_rpm");
        key!(cnc.table, "cnc.table");
        key!(connection.transport, "connection.transport");
        key!(connection.baud, "connection.baud");
        key!(tool_change.scenario, "tool_change.scenario");
        key!(tool_change.sensor, "tool_change.sensor");
        let numbers: BTreeSet<u16> = picked
            .iter()
            .flat_map(|v| v.values.settings.keys().copied())
            .collect();
        for number in numbers {
            let folded = fold(
                self.values.settings.get(&number),
                picked.iter().map(|v| v.values.settings.get(&number)),
                &format!("settings.${number}"),
                &mut left_out,
            );
            match folded {
                Some(value) => values.settings.insert(number, value),
                None => values.settings.remove(&number),
            };
        }
        let (id, name) = if picked.is_empty() {
            (self.id.clone(), self.name.clone())
        } else {
            let names: Vec<&str> = picked.iter().map(|v| v.name.as_str()).collect();
            let ids: Vec<&str> = picked.iter().map(|v| v.id.as_str()).collect();
            (
                format!("{}--{}", self.id, ids.join("--")),
                format!("{} ({})", self.name, names.join(", ")),
            )
        };
        Combination {
            entry: self.id.clone(),
            kind: self.kind(),
            id,
            name,
            values,
            left_out,
        }
    }
}

/// The value of one key for a combination: what the chosen variants state, else the base. Two
/// chosen variants that state different values make the key unknown, and `place` is noted. The
/// comparison is the exact `!=` of `scripts/machines.py`, on purpose: the parser must expand as the
/// release does (ADR 5wxg decision 8), so no tolerance (the one exception to CLAUDE.md section 5).
fn fold<'v, T: Clone + PartialEq + 'v>(
    base: Option<&Sourced<T>>,
    chosen: impl Iterator<Item = Option<&'v Sourced<T>>>,
    place: &str,
    left_out: &mut Vec<String>,
) -> Option<Sourced<T>> {
    let mut first: Option<&Sourced<T>> = None;
    let mut conflict = false;
    for stated in chosen.flatten() {
        match first {
            None => first = Some(stated),
            Some(seen) if seen.v != stated.v => conflict = true,
            Some(_) => {}
        }
    }
    if conflict {
        left_out.push(place.to_owned());
        return None;
    }
    first.or(base).cloned()
}
