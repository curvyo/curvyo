//! What a maker can do with an entry in the picker (`specs/cac8` criterion 17, MS15): the state
//! rule every machine family shares, given the controller keys the family knows.

use super::entry::Entry;

/// Whether an entry can be picked, and if not, why (criterion 17: nothing is left out without a
/// visible reason).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickState {
    /// A machine can be made from it.
    Pickable,
    /// Its controller is one the family does not know yet ("not supported yet"); the key.
    NotSupported(String),
    /// A placeholder: "known, not yet described".
    NotDescribed,
}

/// The state of `entry` for a family whose controller keys `knows` says. A placeholder is
/// described by nothing, whatever its controller; an unknown controller is never taken for GRBL.
#[must_use]
pub fn pick_state(entry: &Entry, knows: impl Fn(&str) -> bool) -> PickState {
    if entry.is_placeholder() {
        return PickState::NotDescribed;
    }
    match entry.values.machine.controller.as_ref() {
        Some(c) if knows(&c.v) => PickState::Pickable,
        Some(c) => PickState::NotSupported(c.v.clone()),
        None => PickState::NotSupported(String::new()),
    }
}
