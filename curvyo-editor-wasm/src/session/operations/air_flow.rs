//! The Air flow field of a laser operation (`specs/qg91-machine-heads` criterion 36,
//! `ux-notes.md` 14.3): shown while the page's machine copy has an Air pump; empty is the pump's
//! Default flow; each edit one step "Edit air flow".

use curvyo_document_core::{NodeId, SettingsStep, SettingsWrite};
use curvyo_laser_core::settings::SettingsRead;
use curvyo_laser_core::{AirPump, FlowPercent, air_pump};
use serde::Serialize;

use super::super::Session;

/// The chip of an Air flow that is no whole percent 0 to 100.
const FLOW_CHIP: &str = "Air flow is 0 to 100 %.";

/// The Air flow field of one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AirFlowView {
    /// The operation's own flow in percent, `None` for the pump's default.
    pub value: Option<u8>,
    /// The Air pump's Default flow, what an empty field shows in the derived look.
    pub default: u8,
}

/// The Air flow field of an operation that read `read` on a page whose pump has `default`.
pub(super) fn air_flow_view(read: &SettingsRead, default: Option<u8>) -> Option<AirFlowView> {
    let default = default?;
    let value = match read {
        SettingsRead::Stored(stored) => stored.air_flow_pct.map(FlowPercent::get),
        SettingsRead::Damaged(_) => return None,
    };
    Some(AirFlowView { value, default })
}

impl Session {
    /// The Air pump of the active laser page's machine copy.
    pub(in crate::session) fn active_air_pump(&self) -> Option<AirPump> {
        air_pump(&self.active_copy()?.read.copy.values.addons).cloned()
    }

    /// Types `text` into the Air flow of operation `id`: empty returns to the pump's default, a
    /// whole number 0 to 100 is the operation's own. One step "Edit air flow"; `Ok(false)` when
    /// nothing is written (no Air pump, damaged settings, the same value).
    ///
    /// # Errors
    /// The chip "Air flow is 0 to 100 %.".
    pub fn set_operation_air_flow(&mut self, id: NodeId, text: &str) -> Result<bool, String> {
        self.operations.notice = None;
        let text = text.trim();
        let flow = if text.is_empty() {
            None
        } else {
            let number = text.parse::<f64>().map_err(|_| FLOW_CHIP.to_owned())?;
            Some(FlowPercent::from_number(number).ok_or_else(|| FLOW_CHIP.to_owned())?)
        };
        if self.active_air_pump().is_none() {
            return Ok(false);
        }
        let Some(target) = self.settings_target(id) else {
            return Ok(false);
        };
        let SettingsRead::Stored(mut stored) = target.read else {
            return Ok(false);
        };
        if stored.air_flow_pct == flow {
            return Ok(false);
        }
        stored.air_flow_pct = flow;
        let write = SettingsWrite {
            operation: id,
            value: super::settings::plain(&stored),
        };
        Ok(
            self.write_operations(std::slice::from_ref(&write), |document| {
                document
                    .write_operation_settings(
                        SettingsStep::EditAirFlow,
                        std::slice::from_ref(&write),
                    )
                    .unwrap_or(false)
            }),
        )
    }
}
