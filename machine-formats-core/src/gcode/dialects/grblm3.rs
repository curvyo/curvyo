//! GRBL M3 (Frage 58ma A): GRBL with the spindle always started as `M3 S<rpm>`, which is what
//! GRBL already writes for a mill; it takes GRBL's rules so the two cannot drift.

use super::super::rules::Rules;

pub(super) const RULES: Rules = super::grbl::RULES;
