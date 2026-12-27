//! The outputs of a moved machine as the Outputs group shows and edits them
//! (`specs/bkdk-canonical-machine-interface` S2-C1, S2-C2, S2-C13 to S2-C15; `ux-notes.md` 7): the
//! rows with their hand switch, the add, edit and delete of a row as one `SetMachineConfig`, and the
//! config an air pump edit writes as an air output.

use curvyo_connector_core::addon::AddonEntry;
use curvyo_laser_core::config_with_air_output;
use machine_formats_core::gcode::{
    AirChoice, MAX_OUTPUTS, MachineConfig, OutputKind, OutputTarget,
};
use serde::Serialize;
use serde_json::{Value, json};

use super::section::{Held, Values};
use super::{Outgoing, Write, WriteState};
use crate::session::Session;

/// The words of a connector that reads config format 1 only (S2-C1).
const NEWER_CONNECTOR: &str = "This machine needs a newer connector";
/// A write is on its way: the edit waits for its answer (UX 7.5).
const SAVING: &str = "Saving another change";
/// The machine has no setup read yet.
const NO_SETUP: &str = "The setup is not read yet";

/// What an edit of a laser machine writes when its connector reads format 2 (S2-C15).
pub(super) enum AirWhole {
    /// A mill, a connector of format 1 or a config this Curvyo cannot read: the section is
    /// replaced as in slice 1b.
    NotApplicable,
    /// The edit changes nothing the connector holds: the record takes it as today.
    Unchanged,
    /// The whole config to store.
    Write(Value),
}

/// What the hand control of a row is: an On/Off strip, a level field, or nothing.
#[derive(Debug, Serialize)]
struct RowView {
    output: u16,
    /// The name, empty for none (the group shows "Output 2").
    name: String,
    kind: &'static str,
    /// `hook` or `pin`.
    target: &'static str,
    /// The add-on id of a hook, empty for a pin.
    hook: String,
    /// The pin number, `null` for a hook.
    pin: Option<u8>,
    /// The safe value in percent (a digital row: 0 or 100); `null` for a pin.
    safe: Option<u8>,
    /// "Between moves" for a hook, "With the motion" for a pin.
    timing: &'static str,
    /// The row is the laser's air pump output: no Delete, Name and Safe only.
    air: bool,
    /// `switch`, `level` or `none`.
    control: &'static str,
    /// The connector's last value, `null` while unknown.
    value: Option<u8>,
    /// Why the hand control is greyed.
    #[serde(skip_serializing_if = "Option::is_none")]
    greyed: Option<String>,
    /// The hook's failure cause, "Not switched: <cause>" under the row.
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<String>,
}

#[derive(Debug, Serialize)]
struct GroupView {
    /// The connector's name, for the heading's count.
    connector: String,
    owner: bool,
    rows: Vec<RowView>,
    /// Why Add output is greyed.
    #[serde(skip_serializing_if = "Option::is_none")]
    add_greyed: Option<String>,
    /// Why Edit and Delete are greyed on every row.
    #[serde(skip_serializing_if = "Option::is_none")]
    edit_greyed: Option<String>,
    /// The announced add-ons no row drives yet, for the Hook strip.
    free_hooks: Vec<String>,
    /// The last write of the outputs: `writing`, or a failure with its words.
    #[serde(skip_serializing_if = "Option::is_none")]
    write: Option<Value>,
}

/// An edit of the outputs from the group's line.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Command {
    Add { entry: Value },
    Edit { output: u16, entry: Value },
    Delete { output: u16 },
}

fn job_cause(job_state: &str) -> Option<&'static str> {
    match job_state {
        "Running" | "Paused" => Some("A job is running"),
        "Ready" => Some("A job is ready to start"),
        _ => None,
    }
}

fn cause_text(cause: &str) -> String {
    match curvyo_connector_core::addon::cause_phrase(cause) {
        Some("missing") => "Hook missing".to_owned(),
        Some(phrase) => {
            let mut chars = phrase.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        }
        None => cause.to_owned(),
    }
}

/// A failed call of a hook shows under its row; a missing or unsafe hook is the control's cause.
fn is_call_failure(cause: &str) -> bool {
    cause.starts_with("exit") || cause == "timed out"
}

impl Session {
    /// The machine config versions the connector of machine `id` reads (`Welcome.formats.config`
    /// as a JSON array); an empty or unreadable word is format 1 only.
    pub fn machine_config_formats(&mut self, id: &str, answer: &str) {
        let versions: Vec<u32> = serde_json::from_str(answer).unwrap_or_default();
        if versions.is_empty() {
            self.config_links.formats.remove(id);
        } else {
            self.config_links.formats.insert(id.to_owned(), versions);
        }
    }

    /// Whether the connector of machine `id` reads and stores format 2.
    fn config_reads_format_2(&self, id: &str) -> bool {
        self.config_links
            .formats
            .get(id)
            .is_some_and(|v| v.contains(&2))
    }

    /// The whole config the connector holds for machine `id`, when this Curvyo reads it.
    fn config_whole(&self, id: &str) -> Option<MachineConfig> {
        let raw = self.config_links.links.get(id)?.raw.as_ref()?;
        curvyo_connector_core::machine_config::read(raw).ok()
    }

    /// Whether the connector holds outputs for machine `id`: a dialect that takes none refuses them.
    pub(in crate::session) fn config_has_outputs(&self, id: &str) -> bool {
        self.config_whole(id)
            .is_some_and(|config| !config.outputs.is_empty())
    }

    /// The config an edit of a laser machine writes when its connector reads format 2: the air
    /// pump as an output (S2-C15).
    pub(super) fn config_air_output_whole(
        &self,
        id: &str,
        raw: &Value,
        before: &Values,
        after: &Values,
    ) -> AirWhole {
        let (Values::Laser(before), Values::Laser(after)) = (before, after) else {
            return AirWhole::NotApplicable;
        };
        if !self.config_reads_format_2(id) {
            return AirWhole::NotApplicable;
        }
        let Ok(current) = curvyo_connector_core::machine_config::read(raw) else {
            return AirWhole::NotApplicable;
        };
        let wrote = |values: &curvyo_laser_core::ProfileValues| {
            let mut config = config_with_air_output(values, &current);
            config.spindle.clone_from(&current.spindle);
            config
        };
        let (was, now) = (wrote(before), wrote(after));
        if was == now {
            return AirWhole::Unchanged;
        }
        serde_json::to_value(&now).map_or(AirWhole::NotApplicable, AirWhole::Write)
    }

    /// The output the air pump of laser machine `id` is on, when the connector holds the air as an
    /// output (S2-C8): its number and whether it runs on a hook.
    pub(in crate::session) fn config_air_output(&self, id: &str) -> Option<(u16, bool)> {
        let config = self.config_whole(id)?;
        let AirChoice::Output { output, .. } = config.laser.as_ref()?.air else {
            return None;
        };
        let entry = config.outputs.iter().find(|e| e.output == output)?;
        Some((
            output.get(),
            matches!(entry.target, OutputTarget::Hook { .. }),
        ))
    }

    /// The whole config Move of laser machine `id` writes when its connector reads format 2: the
    /// air pump as an output next to what the connector holds (S2-C15). `None` for a mill or a
    /// connector of format 1.
    pub(super) fn config_move_whole(&self, id: &str, values: &Values) -> Option<Value> {
        let Values::Laser(values) = values else {
            return None;
        };
        if !self.config_reads_format_2(id) {
            return None;
        }
        let current = match self.config_links.links.get(id)?.raw.as_ref() {
            Some(raw) => curvyo_connector_core::machine_config::read(raw).ok()?,
            None => MachineConfig::default(),
        };
        let mut config = config_with_air_output(values, &current);
        config.spindle.clone_from(&current.spindle);
        serde_json::to_value(&config).ok()
    }

    /// The Outputs group of machine `id` as JSON: `null` while it is not shown (the connector out
    /// of reach, or the machine has no config of its mode). `addons` is the connection's `Addons`
    /// answer (`""`, `predates` or the list) and `job_state` the machine's state word.
    #[must_use]
    pub fn machine_outputs_json(&self, id: &str, addons: &str, job_state: &str) -> String {
        self.machine_outputs(id, addons, job_state).map_or_else(
            || "null".to_owned(),
            |v| serde_json::to_string(&v).unwrap_or_else(|_| "null".to_owned()),
        )
    }

    fn machine_outputs(&self, id: &str, addons: &str, job_state: &str) -> Option<GroupView> {
        let subject = self.config_subject(id)?;
        let link = self.config_links.links.get(id)?;
        let held = self.config_held(id, subject.values.mode())?;
        // `""` and `predates` are no list: the controls are the config's and the add-ons unknown.
        let entries: Option<Vec<AddonEntry>> = serde_json::from_str(addons).ok();
        let format_2 = self.config_reads_format_2(id);
        let config = match &held {
            Held::Config(_) => self.config_whole(id),
            _ => None,
        };
        // The causes Add, Edit and Delete share are the ones `machine_outputs_edit` refuses with.
        let edit_greyed = if !format_2 {
            Some(NEWER_CONNECTOR.to_owned())
        } else if self.config_block_stands(id) {
            Some(format!("{} holds another setup", link.connector))
        } else if self.config_write_in_flight(id) {
            Some(SAVING.to_owned())
        } else {
            None
        };
        let add_greyed = if config.is_none() && matches!(held, Held::Absent) {
            Some("The setup is in this Curvyo".to_owned())
        } else if edit_greyed.is_some() {
            edit_greyed.clone()
        } else if config
            .as_ref()
            .is_some_and(|c| c.outputs.len() >= MAX_OUTPUTS)
        {
            Some("16 outputs at most".to_owned())
        } else {
            None
        };
        let air = config
            .as_ref()
            .and_then(|c| c.laser.as_ref())
            .and_then(|l| match l.air {
                AirChoice::Output { output, .. } => Some(output),
                _ => None,
            });
        let outputs = config.as_ref().map_or(&[][..], |c| &c.outputs[..]);
        let mut rows = Vec::new();
        for entry in outputs {
            rows.push(row_of(
                entry,
                air == Some(entry.output),
                entries.as_deref(),
                &link.connector,
                format_2,
                job_state,
            ));
        }
        rows.sort_by_key(|r| r.output);
        let driven: Vec<&str> = outputs
            .iter()
            .filter_map(|e| match &e.target {
                OutputTarget::Hook { id, .. } => Some(id.as_str()),
                OutputTarget::Pin { .. } => None,
            })
            .collect();
        let free_hooks = entries
            .iter()
            .flatten()
            .filter(|a| !driven.contains(&a.id.as_str()))
            .map(|a| a.id.clone())
            .collect();
        let write = self
            .config_links
            .writes
            .get(id)
            .filter(|w| w.key == "outputs")
            .map(|w| match &w.state {
                WriteState::Writing => json!({ "state": "writing" }),
                WriteState::Invalid(text) => json!({ "state": "invalid", "text": text }),
                WriteState::Changed => json!({ "state": "changed" }),
                WriteState::Lost => json!({ "state": "lost" }),
            });
        Some(GroupView {
            connector: link.connector.clone(),
            owner: link.owner,
            rows,
            add_greyed,
            edit_greyed,
            free_hooks,
            write,
        })
    }

    /// An edit of the outputs of machine `id` from the group's line (`{"op":"add","entry":{...}}`,
    /// `{"op":"edit","output":n,"entry":{...}}`, `{"op":"delete","output":n}`): one
    /// `SetMachineConfig` waits in [`Session::machine_config_outgoing_json`], with no History step.
    ///
    /// # Errors
    /// The words when the edit is not made: a member, a connector of format 1, no config, a row
    /// the air pump's Drive owns, or the refusal of the new config with its field's path.
    pub fn machine_outputs_edit(&mut self, id: &str, command: &str) -> Result<(), String> {
        let command: Command = serde_json::from_str(command).map_err(|e| e.to_string())?;
        let link = self
            .config_links
            .links
            .get(id)
            .ok_or_else(|| NO_SETUP.to_owned())?;
        if !link.owner {
            return Err("This app is a member".to_owned());
        }
        if !self.config_reads_format_2(id) {
            return Err(NEWER_CONNECTOR.to_owned());
        }
        if self.config_block_stands(id) {
            return Err(format!("{} holds another setup", link.connector));
        }
        if self.config_write_in_flight(id) {
            return Err(SAVING.to_owned());
        }
        let raw = link.raw.clone().ok_or_else(|| NO_SETUP.to_owned())?;
        let current = self.config_whole(id).ok_or_else(|| NO_SETUP.to_owned())?;
        let air = current.laser.as_ref().and_then(|l| match l.air {
            AirChoice::Output { output, .. } => Some(output.get()),
            _ => None,
        });
        let mut outputs: Vec<Value> = raw
            .get("outputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let at = |outputs: &[Value], n: u16| {
            outputs
                .iter()
                .position(|e| e.get("output").and_then(Value::as_u64) == Some(u64::from(n)))
        };
        match command {
            Command::Add { entry } => outputs.push(entry),
            Command::Delete { output } => {
                if air == Some(output) {
                    return Err("The air pump's row is the Drive pick's".to_owned());
                }
                let n = at(&outputs, output)
                    .ok_or_else(|| format!("Output {output} is not in the setup"))?;
                outputs.remove(n);
            }
            Command::Edit { output, mut entry } => {
                let n = at(&outputs, output)
                    .ok_or_else(|| format!("Output {output} is not in the setup"))?;
                if air == Some(output) {
                    // The air pump's row changes Name and Safe only.
                    let mut kept = outputs[n].clone();
                    if let Some(name) = entry.get("name") {
                        kept["name"] = name.clone();
                    } else if let Some(map) = kept.as_object_mut() {
                        map.remove("name");
                    }
                    if let Some(safe) = entry.pointer("/target/hook/safe")
                        && kept.pointer("/target/hook").is_some()
                    {
                        kept["target"]["hook"]["safe"] = safe.clone();
                    }
                    entry = kept;
                }
                outputs[n] = entry;
            }
        }
        let mut whole = raw;
        whole["outputs"] = Value::Array(outputs);
        // The app writes format 2 (S2-C1); the connector re-derives the number it keeps when no
        // output is left (`file_text`).
        whole["format"] = json!(2);
        if let Err(refusal) = curvyo_connector_core::machine_config::read(&whole) {
            return Err(refusal.0);
        }
        let link = self
            .config_links
            .links
            .get(id)
            .ok_or_else(|| NO_SETUP.to_owned())?;
        self.config_links.outgoing = Some(Outgoing {
            id: id.to_owned(),
            config: whole,
            base: link.base.clone(),
        });
        self.config_links.writes.insert(
            id.to_owned(),
            Write {
                key: "outputs".to_owned(),
                state: WriteState::Writing,
                at_ms: 0,
            },
        );
        Ok(())
    }
}

fn row_of(
    entry: &machine_formats_core::gcode::OutputEntry,
    air: bool,
    addons: Option<&[AddonEntry]>,
    connector: &str,
    format_2: bool,
    job_state: &str,
) -> RowView {
    let (target, hook, pin, safe) = match &entry.target {
        OutputTarget::Hook { id, safe } => ("hook", id.as_str().to_owned(), None, Some(safe.get())),
        OutputTarget::Pin { number } => ("pin", String::new(), Some(number.get()), None),
    };
    let add_on = addons.and_then(|list| list.iter().find(|a| a.id == hook));
    // digital is On/Off; analog is a level on a flow add-on (or while the add-ons are unknown)
    let control = match (target, entry.kind, add_on) {
        ("hook", OutputKind::Analog, Some(a)) if !a.flow => "switch",
        ("hook", OutputKind::Analog, _) => "level",
        ("hook", OutputKind::Digital, _) => "switch",
        _ => "none",
    };
    let mut greyed = None;
    let mut failure = None;
    if target == "hook" {
        greyed = if format_2 {
            match (addons, add_on) {
                (Some(_), None) => Some(format!("{connector} has no add-on {hook}")),
                (Some(_), Some(a)) if !a.usable => {
                    let cause = a.cause.clone().unwrap_or_default();
                    if is_call_failure(&cause) {
                        failure = Some(cause);
                        None
                    } else {
                        Some(format!(
                            "Add-on {hook} is not available ({})",
                            cause_text(&cause)
                        ))
                    }
                }
                _ => None,
            }
        } else {
            Some("Update the connector for outputs".to_owned())
        };
        if greyed.is_none() {
            greyed = job_cause(job_state).map(str::to_owned);
        }
    }
    RowView {
        output: entry.output.get(),
        name: entry
            .name
            .as_ref()
            .map_or_else(String::new, |n| n.as_str().to_owned()),
        kind: match entry.kind {
            OutputKind::Digital => "digital",
            OutputKind::Analog => "analog",
        },
        target,
        hook,
        pin,
        safe,
        timing: if target == "hook" {
            "Between moves"
        } else {
            "With the motion"
        },
        air,
        control,
        value: add_on.and_then(|a| a.value),
        greyed,
        failure,
    }
}
