//! GRBL-STM: the STM32 ports of GRBL 1.1 take GRBL's G-code (`usbcnc/grbl`, `thomast777/grbl32`,
//! `specs/t049-cnc-controllers/plan.md`); it takes GRBL's rules so the two cannot drift.

use super::super::rules::Rules;

pub(super) const RULES: Rules = super::grbl::RULES;
