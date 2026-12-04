//! The one-step commands of the laser page's output (`specs/0029` criteria 2, 25, 38; ADR
//! 0065 §1 to §3; UX notes §6.2, §6.3, §8, §12; `specs/0118` 35 a): the fixture material pick,
//! Start and the profile copy's Air assist and focus pulse, each one step.

use curvyo_document_core::ProfileChange;
use curvyo_laser_core::{clamp_pulse_length, clamp_pulse_power};

use super::super::Session;

impl Session {
    /// Selects the items `ids` on the canvas (the count of a check line, UX P15); selecting is no
    /// step. `false` outside a laser page or with nothing to select.
    pub fn select_output_items(&mut self, ids: &[curvyo_document_core::NodeId]) -> bool {
        if self.output_page().is_none() || ids.is_empty() {
            return false;
        }
        self.selection.set(ids);
        true
    }

    /// The active laser page, with its extension on.
    fn output_page(&self) -> Option<curvyo_document_core::NodeId> {
        self.active_operations().map(|active| active.manufacturing)
    }

    /// Picks the material `id` the fixture jobs run with (criterion 2, Frage 221 B), one step
    /// "Pick fixture material"; an empty id removes the pick. A material that is not a loaded
    /// record of the library is not picked. Whether it changed.
    pub fn set_fixture_material(&mut self, id: &str) -> bool {
        let Some(manufacturing) = self.output_page() else {
            return false;
        };
        let material = (!id.is_empty()).then_some(id);
        if material.is_some_and(|id| self.materials().find(id).is_none()) {
            return false;
        }
        self.recording_unguarded(|this| {
            this.document
                .set_fixture_material(manufacturing, material)
                .unwrap_or(false)
        })
    }

    /// Start (criterion 38): `start` is one of the stored spellings (`machine_origin`,
    /// `head_position`, `home_then_origin`, `user_origin` once a point is stored); one step
    /// "Start: `<option>`". A pick writes whenever the stored value differs, a damaged one
    /// included. Whether it changed; `false` for another spelling, User origin without a point
    /// or off a laser page.
    pub fn set_start(&mut self, start: &str) -> bool {
        let Some(manufacturing) = self.output_page() else {
            return false;
        };
        if curvyo_laser_core::job::Start::parse(start).is_none() {
            return false;
        }
        // The Start pick is the page's, no node of the drawing: the drawing read is kept.
        self.recording_unguarded(|this| {
            this.keeping_read(|this| {
                this.document
                    .set_start(manufacturing, start)
                    .unwrap_or(false)
            })
        })
    }

    /// The Air assist switch of the page's profile copy (criterion 25, Frage 222 B): one step
    /// "Air assist on" or "off". Whether it changed.
    pub fn set_machine_air_assist(&mut self, on: bool) -> bool {
        let before = self.document.version();
        self.edit_copy(ProfileChange::AirAssist { on }, |copy| {
            if copy.values.air_assist == on {
                return None;
            }
            copy.values.air_assist = on;
            Some(None)
        });
        self.document.version() != before
    }

    /// The Focus pulse switch of the page's profile copy (`specs/0118` 35 a): one step "Edit
    /// focus pulse". Whether it changed.
    pub fn set_machine_focus_pulse(&mut self, on: bool) -> bool {
        let before = self.document.version();
        self.edit_copy(ProfileChange::FocusPulse { on }, |copy| {
            if copy.values.focus_pulse.on == on {
                return None;
            }
            copy.values.focus_pulse.on = on;
            Some(None)
        });
        self.document.version() != before
    }

    /// The Pulse power field in percent, rounded to 0.1 % and set into 0.1 to 5 % on commit
    /// (W60); the notice when it was limited or rounded. An unchanged value writes no step.
    pub fn set_machine_pulse_power(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditPulsePower, |copy| {
            let limited = clamp_pulse_power(typed)?;
            if copy.values.focus_pulse.power == limited.value && limited.notice.is_none() {
                return None;
            }
            copy.values.focus_pulse.power = limited.value;
            Some(limited.notice)
        })
    }

    /// The Pulse length field in ms, rounded and set into 50 to 2,000 ms on commit (W60).
    pub fn set_machine_pulse_length(&mut self, typed: f64) -> Option<String> {
        self.edit_copy(ProfileChange::EditPulseLength, |copy| {
            let limited = clamp_pulse_length(typed)?;
            if copy.values.focus_pulse.length == limited.value && limited.notice.is_none() {
                return None;
            }
            copy.values.focus_pulse.length = limited.value;
            Some(limited.notice)
        })
    }
}
