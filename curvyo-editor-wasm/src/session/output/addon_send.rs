//! The Air pump at Send and in the Output checks (`specs/qg91-machine-heads` criteria 39, 42, 44;
//! adrs H15, `ux-notes.md` 14.4): what the page's connector announced, the flow lines a sent job
//! carries, and the two warn lines that say why no flow is set.

use curvyo_connector_core::addon::AddonEntry;
use curvyo_laser_core::job::AirOut;
use curvyo_laser_core::{Drive, ProfileValues, air_pump};

use super::view_json::{CheckTargetView, CheckView};
use crate::session::Session;

/// The check of a Controller drive on a dialect without analog outputs (criterion 39).
pub const ANALOG_NEEDS_GRBLHAL: &str = "Analog air flow needs grblHAL: no flow written.";
/// The check of a Connector hook the connector does not offer (criterion 42).
pub const HOOK_NOT_AVAILABLE: &str =
    "Air pump hook is not available on the connector: no air flow set.";

/// The warn line of a job that uses an output on a connector hook (S2-C9).
#[must_use]
pub fn hook_output_warning(output: u16) -> String {
    format!(
        "Output {output} runs on a connector hook: a controller that is not a Curvyo connector ignores it"
    )
}

/// What the page's connector told of its add-ons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ConnectorAddons {
    /// No answer yet (no address, unreachable, not paired, the browser build).
    #[default]
    Unknown,
    /// The connector predates add-ons (it answered `UnknownType`, criterion 44).
    Predates,
    /// Its `Addons` answer.
    Known(Vec<AddonEntry>),
}

impl ConnectorAddons {
    /// The answer as the frontend passes it: `""`, `predates` or the JSON list.
    #[must_use]
    pub fn parse(answer: &str) -> Self {
        match answer.trim() {
            "" => Self::Unknown,
            "predates" => Self::Predates,
            json => serde_json::from_str(json).map_or(Self::Unknown, Self::Known),
        }
    }

    /// The announced add-on `id` when it is usable.
    fn usable(&self, id: &str) -> Option<&AddonEntry> {
        match self {
            Self::Known(list) => list.iter().find(|a| a.id == id && a.usable),
            Self::Unknown | Self::Predates => None,
        }
    }
}

/// The flow lines of a job sent to a connector that announced `addons` (adrs H15): the analog
/// output as exported; markers only for a hook the connector announced as usable, on/off when it
/// takes no steps (criterion 41); else none.
#[must_use]
pub fn send_air(values: &ProfileValues, addons: &ConnectorAddons) -> Option<AirOut> {
    match AirOut::for_export(values)? {
        AirOut::Marker { id, .. } => addons.usable(id.as_str()).map(|entry| AirOut::Marker {
            flow_capable: entry.flow,
            id,
        }),
        analog @ AirOut::Analog { .. } => Some(analog),
    }
}

/// The warn line of `text`: no button.
pub(super) fn warn(text: &str) -> CheckView {
    CheckView {
        severity: "warn",
        text: text.to_owned(),
        before: text.to_owned(),
        button: String::new(),
        after: String::new(),
        count: 1,
        target: CheckTargetView::None,
        action: None,
    }
}

/// The add-on check of a machine of `values` whose connector announced `addons`, if any.
#[must_use]
pub fn addon_check(values: &ProfileValues, addons: &ConnectorAddons) -> Option<&'static str> {
    let pump = air_pump(&values.addons)?;
    match pump.drive {
        // A dialect that refuses the pump by name says so instead (S4-C5): only a row that drops the word warns.
        Drive::Controller => curvyo_laser_core::job::dialect(values.output_format)
            .drops_analog_air()
            .then_some(ANALOG_NEEDS_GRBLHAL),
        Drive::Hook => {
            // The pump a dialect has no hook for is refused by name instead (S4-C5); `FluidNC`
            // reaches the connector's hook as GRBL does.
            if !curvyo_laser_core::job::takes_hook(values.output_format) {
                return None;
            }
            let missing = match (&pump.hook, addons) {
                (None, _) | (_, ConnectorAddons::Predates) => true,
                (_, ConnectorAddons::Unknown) => false,
                (Some(id), known) => known.usable(id.as_str()).is_none(),
            };
            missing.then_some(HOOK_NOT_AVAILABLE)
        }
    }
}

impl Session {
    /// What the page's connector announced of its add-ons.
    pub(in crate::session) fn connector_addons(&self) -> &ConnectorAddons {
        &self.output.send.addons
    }

    /// What the page connector answered to `GetAddons`: `""`, `predates` or the JSON list.
    pub fn set_connector_addons(&mut self, answer: &str) {
        self.output.send.addons = ConnectorAddons::parse(answer);
    }

    /// The add-on lines of the Output checks of the active laser page (never blocking).
    pub(in crate::session) fn addon_checks(&self) -> Vec<CheckView> {
        let Some(copy) = self.active_copy() else {
            return Vec::new();
        };
        // A machine whose connector holds the air as an output (S2-C8, S2-C9): the hook's warning
        // replaces the two lines above, which no longer hold (S2-C6); the controller ignores a
        // hook when the job is exported to it.
        if air_pump(&copy.read.copy.values.addons).is_some()
            && let Some(id) = &copy.read.copy.id
            && let Some((output, on_hook)) = self.config_air_output(id)
        {
            return on_hook
                .then(|| warn(&hook_output_warning(output)))
                .into_iter()
                .collect();
        }
        addon_check(&copy.read.copy.values, &self.output.send.addons)
            .map(warn)
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod hook_output_tests {
    use super::hook_output_warning;

    /// S2-C9: the export check names a hook output in the spec's words.
    #[test]
    fn s2_c9_the_export_warning_names_the_hook_output() {
        assert_eq!(
            hook_output_warning(2),
            "Output 2 runs on a connector hook: a controller that is not a Curvyo connector ignores it"
        );
    }
}
