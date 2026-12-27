//! The Output row of an operation and its step "Edit output" (`specs/bkdk-canonical-machine-interface`
//! S2b-C1, ADR 0hq1 decision 2, `ux-notes.md` 11.2 and 11.3): one pick among the outputs of the
//! machine's connector config and, once one is picked, its value. A laser and a mill operation
//! have it; a plotter and an embroidery page do not.

use curvyo_document_core::{NodeId, SettingsStep, SettingsWrite};
use curvyo_laser_core::settings::SettingsRead;
use curvyo_library_core::{LevelPct, OperationOutput};
use machine_formats_core::gcode::{MachineConfig, OutputEntry, OutputKind, OutputTarget};
use serde::Serialize;

use super::super::Session;
use super::super::machines::{Mode, takes_no_outputs};
use crate::session::cnc::CncPage;

/// The chip of a level outside 0 to 100.
const LEVEL_CHIP: &str = "0 to 100";
/// The level an analog output is switched to when it is picked (`ux-notes.md` 11.2).
const PICKED_LEVEL: u8 = 100;

/// One output of the machine's config as the pick lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutputChoiceView {
    /// The logical output.
    pub output: u16,
    /// Its name, or "Output 2" for an output without one.
    pub name: String,
    /// "Hook relay" or "Pin 3", and after a dot why a job would be refused ("mill-grbl writes no
    /// M62", "Hook missing"): the output stays pickable.
    pub detail: String,
    /// Whether it takes a level.
    pub analog: bool,
}

/// The value slot beside the pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OutputValueView {
    /// Nothing picked, or the output is not in the config.
    None,
    /// A digital output: the plain word "On".
    On,
    /// An analog output: the level field, 0 to 100 percent.
    Level {
        /// The stored level.
        pct: u8,
    },
}

/// The row of a stored output that is not among the choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoredPickView {
    /// "Output 3".
    pub name: String,
    /// "Missing" where the config is held and lacks it, "Not connected" where none is held.
    pub detail: String,
}

/// The Output row of one operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutputRowView {
    /// The outputs of the machine's config, by number; `None` is the list's first row and is not
    /// listed.
    pub choices: Vec<OutputChoiceView>,
    /// The output the operation names.
    pub selected: Option<u16>,
    /// The closed pick's label: "Output: None", "Output: Relay", "Output: Output 2 · missing".
    pub label: String,
    /// Whether the config is held and lacks the output the operation names.
    pub missing: bool,
    /// The last, selected row of the open list for a stored output the choices lack; it stays until
    /// another is picked.
    pub stored: Option<StoredPickView>,
    /// The value beside the pick.
    pub value: OutputValueView,
}

/// What the Output rows of one page read of the machine's config, once per view.
#[derive(Debug, Clone, Default)]
pub(in crate::session) struct OutputFacts {
    config: Option<MachineConfig>,
    choices: Vec<OutputChoiceView>,
}

/// Why `entry` would be refused at Send on the dialect `key`, in the words of a job refusal.
fn refusal_words(entry: &OutputEntry, mode: Mode, key: &str) -> Option<String> {
    // Send's first cause: the controller takes no outputs at all (ux-notes 11.5 cause 1)
    if let Some(words) = takes_no_outputs(mode, key) {
        return Some(words);
    }
    let OutputTarget::Pin { .. } = entry.target else {
        return None;
    };
    let pins = match mode {
        Mode::Laser => machine_formats_core::laser::Dialect::parse(key)?.pin_outputs(),
        Mode::Spindle => machine_formats_core::gcode::Dialect::parse(key)?.pin_outputs(),
    };
    let word = match entry.kind {
        OutputKind::Digital => "M62",
        OutputKind::Analog => "M67",
    };
    (!pins).then(|| format!("{key} writes no {word}"))
}

impl OutputFacts {
    /// The config machine `id` holds for `mode`, with each output's pick row; none without a
    /// config.
    pub(in crate::session) fn of(session: &Session, mode: Mode, id: Option<&str>) -> Self {
        let Some(id) = id else {
            return Self::default();
        };
        let Some(config) = session.config_whole(id) else {
            return Self::default();
        };
        let key = session.config_section_key(id, mode).unwrap_or_default();
        let mut choices: Vec<OutputChoiceView> = config
            .outputs
            .iter()
            .map(|entry| {
                let (kind, hook) = match &entry.target {
                    OutputTarget::Hook { id, .. } => {
                        (format!("Hook {}", id.as_str()), Some(id.as_str()))
                    }
                    OutputTarget::Pin { number } => (format!("Pin {}", number.get()), None),
                };
                let why = refusal_words(entry, mode, &key)
                    .or_else(|| hook.and_then(|hook| session.hook_cause(hook)));
                OutputChoiceView {
                    output: entry.output.get(),
                    name: entry.name.as_ref().map_or_else(
                        || format!("Output {}", entry.output.get()),
                        |n| n.as_str().to_owned(),
                    ),
                    detail: why.map_or_else(|| kind.clone(), |why| format!("{kind} · {why}")),
                    analog: entry.kind == OutputKind::Analog,
                }
            })
            .collect();
        choices.sort_by_key(|c| c.output);
        Self {
            config: Some(config),
            choices,
        }
    }

    /// The row of an operation that stores `stored`, `None` where it is not shown: no output in
    /// the config and none stored (UX 11.2).
    pub(in crate::session) fn row(&self, stored: Option<OperationOutput>) -> Option<OutputRowView> {
        if self.choices.is_empty() && stored.is_none() {
            return None;
        }
        let entry = stored.and_then(|s| self.choices.iter().find(|c| c.output == s.output.get()));
        let missing = stored.is_some() && entry.is_none() && self.config.is_some();
        let label = match (stored, entry) {
            (None, _) => "Output: None".to_owned(),
            (Some(_), Some(choice)) => format!("Output: {}", choice.name),
            (Some(s), None) => format!(
                "Output: Output {}{}",
                s.output.get(),
                if missing { " · missing" } else { "" }
            ),
        };
        let value = match (stored, entry) {
            (Some(s), Some(choice)) if choice.analog => OutputValueView::Level {
                pct: s.pct.map_or(PICKED_LEVEL, LevelPct::get),
            },
            (Some(_), Some(_)) => OutputValueView::On,
            _ => OutputValueView::None,
        };
        Some(OutputRowView {
            choices: self.choices.clone(),
            selected: stored.map(|s| s.output.get()),
            label,
            missing,
            stored: stored.filter(|_| entry.is_none()).map(|s| StoredPickView {
                name: format!("Output {}", s.output.get()),
                detail: if missing { "Missing" } else { "Not connected" }.to_owned(),
            }),
            value,
        })
    }
}

impl Session {
    /// Why the hook `id` of the config cannot run now, as the pick's detail says it; `None` while
    /// the connector's add-ons are not known or the hook can.
    fn hook_cause(&self, id: &str) -> Option<String> {
        let super::super::output::ConnectorAddons::Known(list) = self.connector_addons() else {
            return None;
        };
        match list.iter().find(|a| a.id == id) {
            None => Some("No add-on".to_owned()),
            Some(a) if !a.usable => Some(super::super::machines::cause_text(
                a.cause.as_deref().unwrap_or("missing"),
            )),
            Some(_) => None,
        }
    }

    /// The machine id of the active page: a CNC page's, else the laser page's.
    fn output_machine(&self) -> Option<(Mode, Option<String>)> {
        if let Some(page) = self.active_cnc() {
            return Some((Mode::Spindle, page.copy.id));
        }
        Some((Mode::Laser, self.active_copy()?.read.copy.id))
    }

    /// The facts the Output rows of the active page read of its machine's config.
    pub(in crate::session) fn output_facts(&self) -> OutputFacts {
        self.output_machine()
            .map_or_else(OutputFacts::default, |(mode, id)| {
                OutputFacts::of(self, mode, id.as_deref())
            })
    }

    /// The Output row of operation `id` of the active page, `None` where it is not shown (a page
    /// of another family, a machine with no output and no stored one, a damaged operation).
    #[must_use]
    pub fn operation_machine_output_row(&self, id: NodeId) -> Option<OutputRowView> {
        let stored = self.stored_output(id)?;
        self.output_facts().row(stored)
    }

    /// The output operation `id` stores; `None` for an operation that has no Output row.
    // two facts: whether the operation has the row at all, and what it stores
    #[allow(clippy::option_option)]
    fn stored_output(&self, id: NodeId) -> Option<Option<OperationOutput>> {
        if let Some(page) = self.active_cnc() {
            let op = page.operations.iter().find(|op| op.id == id)?;
            CncPage::kind_of(op)?;
            return Some(page.settings_of(op).0.output);
        }
        let target = self.settings_target(id)?;
        match target.read {
            SettingsRead::Stored(stored) => Some(stored.output),
            SettingsRead::Damaged(_) => None,
        }
    }

    /// Picks output `output` for operation `id` (0 is None, which removes the key), one step
    /// "Edit output". An analog output is switched to 100 % until its level is typed; a digital one
    /// has no level. `Ok(false)` when nothing is written.
    ///
    /// # Errors
    /// The output is not in the machine's config.
    pub fn set_operation_machine_output(
        &mut self,
        id: NodeId,
        output: u16,
    ) -> Result<bool, String> {
        self.operations.notice = None;
        let Some(stored) = self.stored_output(id) else {
            return Ok(false);
        };
        let new = if output == 0 {
            None
        } else {
            let facts = self.output_facts();
            let choice = facts
                .choices
                .iter()
                .find(|c| c.output == output)
                .ok_or_else(|| format!("Output {output} is not in the machine's setup"))?;
            Some(
                OperationOutput::new(output, choice.analog.then_some(PICKED_LEVEL))
                    .ok_or_else(|| format!("Output {output} is not in the machine's setup"))?,
            )
        };
        if stored == new {
            return Ok(false);
        }
        Ok(self.write_operation_output(id, new))
    }

    /// Types `text` into the level of operation `id`'s output: a whole number 0 to 100. One step
    /// "Edit output".
    ///
    /// # Errors
    /// The chip "0 to 100".
    pub fn set_operation_machine_output_level(
        &mut self,
        id: NodeId,
        text: &str,
    ) -> Result<bool, String> {
        self.operations.notice = None;
        let pct = text
            .trim()
            .parse::<u8>()
            .ok()
            .and_then(LevelPct::new)
            .ok_or_else(|| LEVEL_CHIP.to_owned())?;
        let Some(Some(stored)) = self.stored_output(id) else {
            return Ok(false);
        };
        let analog = self
            .output_facts()
            .choices
            .iter()
            .any(|c| c.output == stored.output.get() && c.analog);
        if !analog || stored.pct == Some(pct) {
            return Ok(false);
        }
        Ok(self.write_operation_output(
            id,
            Some(OperationOutput {
                output: stored.output,
                pct: Some(pct),
            }),
        ))
    }

    /// Writes `new` as operation `id`'s output in one step "Edit output".
    fn write_operation_output(&mut self, id: NodeId, new: Option<OperationOutput>) -> bool {
        let value = if let Some(page) = self.active_cnc() {
            let Some(op) = page.operations.iter().find(|op| op.id == id) else {
                return false;
            };
            let mut settings = page.settings_of(op).0;
            settings.output = new;
            Some(settings.settings())
        } else {
            let Some(target) = self.settings_target(id) else {
                return false;
            };
            let SettingsRead::Stored(mut stored) = target.read else {
                return false;
            };
            stored.output = new;
            super::settings::plain(&stored)
        };
        let write = SettingsWrite {
            operation: id,
            value,
        };
        self.write_operations(std::slice::from_ref(&write), |document| {
            document
                .write_operation_settings(SettingsStep::EditOutput, std::slice::from_ref(&write))
                .unwrap_or(false)
        })
    }
}
