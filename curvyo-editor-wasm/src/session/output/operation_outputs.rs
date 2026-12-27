//! The outputs operations switch, at Send and Export (`specs/bkdk-canonical-machine-interface`
//! S2b-C3 to S2b-C6, ADR 0hq1 decisions 2 and 4): which operations name an output, the words that
//! go around their moves, and the one translation the connector itself would make of the job, so
//! Export writes its bytes and every refusal is the connector's, with the operation named.

use std::cell::RefCell;

use curvyo_connector_core::JobTool;
use curvyo_connector_core::canonical::{
    CanonicalFacts, Held, StoredConfig, canonize, family_of_key,
};
use curvyo_laser_core::job::{OutputPair, canonical_job_outputs};
use curvyo_laser_core::settings::SettingsRead;
use curvyo_library_core::OperationOutput;
use machine_formats_core::gcode::OutputNo;
use machine_formats_core::gcode::canonical::{self, Instruction};
use machine_formats_core::gcode::{MachineConfig, OutputTarget};
use machine_formats_core::laser::AirWord;

use super::addon_send::{ConnectorAddons, hook_output_warning, warn};
use super::job_cache::PageJob;
use super::view_json::CheckView;
use crate::session::Session;
use crate::session::machines::Mode;

/// One operation that switches an output and the place of its words in the job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct OutputUse {
    /// The block of a laser job, or the operation of a CNC job, the words go around.
    pub slot: usize,
    /// The operation's name ("Cut 1").
    pub name: String,
    /// The output and its level.
    pub output: OperationOutput,
}

/// The operations of a CNC job that name an output, by the job's operation index.
pub(in crate::session) fn cnc_output_uses(
    page: &crate::session::cnc::CncPage,
    view: &crate::session::cnc::job::CncJobView,
) -> Vec<OutputUse> {
    view.list_index
        .iter()
        .enumerate()
        .filter_map(|(slot, &list)| {
            let op = page.operations.get(list)?;
            Some(OutputUse {
                slot,
                name: op.name.clone(),
                output: page.settings_of(op).0.output?,
            })
        })
        .collect()
}

/// S2b-C5: the sentence of an output the machine lacks.
pub(super) fn missing_text(name: &str, output: OutputNo) -> String {
    let output = output.get();
    format!("Operation {name} switches output {output}, which this machine does not have")
}

/// `text` without its "Line n: " lead, for a refusal that names the operation instead.
fn without_line(text: &str) -> &str {
    text.strip_prefix("Line ")
        .and_then(|rest| rest.split_once(": "))
        .map_or(text, |(_, rest)| rest)
}

/// The connector's refusal of one line, with the operation whose output word it is named.
fn named_refusal(
    canonical_text: &str,
    uses: &[OutputUse],
    detail: &curvyo_connector_core::RejectDetail,
) -> String {
    let output = canonical::parse(canonical_text).ok().and_then(|parsed| {
        let at = parsed.lines.iter().position(|&l| l == detail.line)?;
        match parsed.program.body.get(at)? {
            Instruction::Output { index, .. } => Some(*index),
            _ => None,
        }
    });
    let named = output
        .and_then(|n| uses.iter().find(|u| u.output.output.get() == n))
        .map_or("", |u| u.name.as_str());
    if named.is_empty() {
        without_line(&detail.text).to_owned()
    } else {
        format!("Operation {named}: {}", without_line(&detail.text))
    }
}

/// Every hook the config names, announced as available: the sentences of [`Session::hook_problems`]
/// are the app's own, and Export does not refuse for a hook (S2b-C6).
fn announced_hooks(config: &MachineConfig) -> Vec<(String, bool)> {
    config
        .outputs
        .iter()
        .filter_map(|e| match &e.target {
            OutputTarget::Hook { id, .. } => Some((id.as_str().to_owned(), true)),
            OutputTarget::Pin { .. } => None,
        })
        .collect()
}

/// What a refusal depends on: equal keys give an equal answer.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    version: curvyo_document_core::DocumentVersion,
    /// The laser job's generation (the numbers behind the words), 0 for a CNC page.
    generation: u64,
    page: Option<curvyo_document_core::NodeId>,
    machine: String,
    base: Option<String>,
    send: bool,
    addons: ConnectorAddons,
}

/// The last refusals worked out, one for Export (`send` false) and one for Send, which a view asks
/// for in turn: each is held until something changes, so a view that asks again pays nothing.
#[derive(Debug, Default)]
pub(in crate::session) struct RefusalCache(RefCell<[Option<Worked>; 2]>);

/// A refusal and the key it was worked out for.
type Worked = (Key, Option<String>);

/// The sentence of the first operation of `uses`, for a job whose outputs cannot be told apart
/// from a missing one (no config held, S2b-C5).
fn first_missing(uses: &[OutputUse]) -> String {
    uses.first()
        .map_or_else(String::new, |u| missing_text(&u.name, u.output.output))
}

/// The words of an operation's outputs: the on word and the off word of each operation of the job
/// that names one, `slots` long.
///
/// # Errors
/// The sentence of the first operation whose output the config lacks (S2b-C5).
fn pairs(
    slots: usize,
    uses: &[OutputUse],
    config: &MachineConfig,
) -> Result<Vec<Option<OutputPair>>, String> {
    let mut out = vec![None; slots];
    for used in uses {
        let words = used
            .output
            .words(&config.outputs)
            .map_err(|_| missing_text(&used.name, used.output.output))?;
        // invariant: a slot is the job's operation index (`cnc_output_uses`) or a `job_block`
        // index (`laser_output_uses`), both below `slots`
        debug_assert!(used.slot < slots, "{} has no place in the job", used.name);
        if let Some(slot) = out.get_mut(used.slot) {
            *slot = Some(words);
        }
    }
    Ok(out)
}

impl Session {
    /// The operations of a laser job that name an output, in run order.
    pub(in crate::session) fn laser_output_uses(job: &PageJob) -> Vec<OutputUse> {
        job.input
            .blocks
            .iter()
            .zip(&job.built.job_block)
            .filter_map(|(block, slot)| {
                let curvyo_laser_core::job::BlockSource::Operation { settings, .. } = &block.source
                else {
                    return None;
                };
                let SettingsRead::Stored(stored) = settings else {
                    return None;
                };
                Some(OutputUse {
                    slot: (*slot)?,
                    name: block.name.clone(),
                    output: stored.output?,
                })
            })
            .collect()
    }

    /// The hook problems of `uses` against what the connector announced: a hook it has no add-on
    /// for (UX 11.4) and one that cannot run (S2b-C6), each with the operation named.
    fn hook_problems(
        &self,
        id: &str,
        config: &MachineConfig,
        uses: &[OutputUse],
        addons: &ConnectorAddons,
    ) -> Vec<String> {
        let ConnectorAddons::Known(list) = addons else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for used in uses {
            let n = used.output.output.get();
            let Some(OutputTarget::Hook { id: hook, .. }) = config
                .outputs
                .iter()
                .find(|e| e.output.get() == n)
                .map(|e| &e.target)
            else {
                continue;
            };
            let name = &used.name;
            let hook = hook.as_str();
            match list.iter().find(|a| a.id == hook) {
                None => out.push(format!(
                    "Operation {name}: output {n}: {} has no add-on {hook}",
                    self.config_connector_name(id).unwrap_or_default()
                )),
                Some(a) if !a.usable => {
                    let cause = a.cause.as_deref().unwrap_or("missing");
                    let phrase = curvyo_connector_core::addon::cause_phrase(cause).unwrap_or(cause);
                    out.push(format!(
                        "Operation {name}: output {n}: add-on {hook} is not available (Hook {phrase})"
                    ));
                }
                Some(_) => {}
            }
        }
        out
    }

    /// The text of `canonical_text` as the page's connector would translate it, or the refusal
    /// with the operation named (S2b-C4 to S2b-C6). `send` also refuses a hook the connector
    /// cannot run (S2b-C6); Export only warns of it.
    fn translate_outputs(
        &self,
        (id, mode): (&str, Mode),
        canonical_text: &str,
        uses: &[OutputUse],
        (tools, s_max): (&[JobTool], Option<u32>),
        send: bool,
    ) -> Result<String, String> {
        let first = first_missing(uses);
        // No config held (not connected, or none for this mode): nothing says what the output is
        // (S2b-C5, Frage r4q1: nothing is dropped and nothing falls back).
        let config = self
            .config_whole(id)
            .filter(|_| self.config_sends_canonical(id, mode))
            .ok_or_else(|| first.clone())?;
        for used in uses {
            if used.output.words(&config.outputs).is_err() {
                return Err(missing_text(&used.name, used.output.output));
            }
        }
        if send
            && let Some(problem) = self
                .hook_problems(id, &config, uses, &self.output.send.addons)
                .into_iter()
                .next()
        {
            return Err(problem);
        }
        // the family comes from the connector's own table of keys (adrs C29): a section without a
        // key, or a key no family takes, is a refusal and never a guess
        let key = self
            .config_section_key(id, mode)
            .ok_or_else(|| first.clone())?;
        let family = family_of_key(&key).ok_or_else(|| {
            let name = uses.first().map_or("", |u| u.name.as_str());
            format!("Operation {name}: the dialect {key} takes no outputs from Curvyo")
        })?;
        let hooks = announced_hooks(&config);
        let stored = StoredConfig {
            config,
            base: String::new(),
        };
        let held = Held {
            stored: Some(&stored),
            tools,
            travel: None,
            addons: &hooks,
            unavailable: &[],
        };
        let facts = CanonicalFacts { family, s_max };
        canonize(canonical_text, "", (None, None), &facts, &held)
            .map(|done| done.text)
            .map_err(|refused| match refused.detail {
                Some(detail) => named_refusal(canonical_text, uses, &detail),
                None => first,
            })
    }

    /// The refusal in `cache`'s key, worked out by `work` when nothing is held for it.
    fn cached_refusal(
        &self,
        (generation, send): (u64, bool),
        machine: &str,
        work: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        let key = Key {
            version: self.document.version(),
            generation,
            page: self.active_manufacturing().map(|m| m.id),
            machine: machine.to_owned(),
            base: self.config_base(machine),
            send,
            addons: self.output.send.addons.clone(),
        };
        let cache = &self.output.refusals;
        let slot = usize::from(send);
        if let Some((held, answer)) = cache.0.borrow()[slot].as_ref()
            && *held == key
        {
            return answer.clone();
        }
        let answer = work();
        cache.0.borrow_mut()[slot] = Some((key, answer.clone()));
        answer
    }

    /// The air word the laser job of machine `id` is written with: the connector's air output,
    /// else the marker of an Air pump the connector announced.
    pub(in crate::session) fn laser_air_word(&self, id: &str, job: &PageJob) -> AirWord {
        match self.config_air_word(id) {
            Some(word @ AirWord::Output { .. }) => word,
            _ => AirWord::marker_if(
                super::addon_send::send_air(&job.input.machine.values, &self.output.send.addons)
                    .is_some(),
            ),
        }
    }

    /// The canonical text of laser `job` with its operations' output words (S2b-C3): as before for
    /// a job whose operations name none.
    ///
    /// # Errors
    /// The sentence of an output the config lacks, or of no config held (S2b-C5).
    pub(in crate::session) fn laser_output_text(
        &self,
        id: &str,
        job: &PageJob,
    ) -> Result<curvyo_laser_core::job::CanonicalJob, String> {
        let uses = Self::laser_output_uses(job);
        let pairs = if uses.is_empty() {
            Vec::new()
        } else {
            let config = self.config_whole(id).ok_or_else(|| first_missing(&uses))?;
            pairs(job.built.job.blocks.len(), &uses, &config)?
        };
        Ok(canonical_job_outputs(
            &job.built.job,
            self.laser_air_word(id, job),
            &pairs,
        ))
    }

    /// The bytes Export writes for laser `job` when an operation names an output: the connector's
    /// translation of its canonical text (S2b-C3). `None` when no operation does.
    pub(in crate::session) fn laser_output_bytes(
        &self,
        job: &PageJob,
    ) -> Option<Result<Vec<u8>, String>> {
        let uses = Self::laser_output_uses(job);
        if uses.is_empty() {
            return None;
        }
        Some(
            self.laser_translated(job, &uses, false)
                .map(String::into_bytes),
        )
    }

    fn laser_translated(
        &self,
        job: &PageJob,
        uses: &[OutputUse],
        send: bool,
    ) -> Result<String, String> {
        let first = first_missing(uses);
        let id = self
            .active_copy()
            .and_then(|c| c.read.copy.id)
            .ok_or(first)?;
        let text = self.laser_output_text(&id, job)?.text;
        self.translate_outputs(
            (&id, Mode::Laser),
            &text,
            uses,
            (
                &[],
                Some(u32::from(job.input.machine.values.max_power.get())),
            ),
            send,
        )
    }

    /// Why the outputs of laser `job` cannot go out: Export's (`send` false) or Send's (S2b-C4 to
    /// S2b-C6), with the operation named; `None` when none names an output or all can.
    pub(in crate::session) fn laser_output_refusal(
        &self,
        job: &PageJob,
        send: bool,
    ) -> Option<String> {
        let uses = Self::laser_output_uses(job);
        if uses.is_empty() {
            return None;
        }
        let machine = self
            .active_copy()
            .and_then(|c| c.read.copy.id)
            .unwrap_or_default();
        self.cached_refusal((job.generation, send), &machine, || {
            self.laser_translated(job, &uses, send).err()
        })
    }

    /// The warn lines of the outputs laser `job`'s operations switch on a connector hook, once per
    /// output (UX 11.4), and the hook problems Export only names (S2b-C6).
    pub(in crate::session) fn operation_output_checks(&self, job: &PageJob) -> Vec<CheckView> {
        let Some(id) = self.active_copy().and_then(|c| c.read.copy.id) else {
            return Vec::new();
        };
        self.operation_output_warnings(&id, &Self::laser_output_uses(job))
            .iter()
            .map(|text| warn(text))
            .collect()
    }

    /// The texts of the warnings of the outputs `uses` switch on machine `id`: a hook a controller
    /// that is not a Curvyo connector ignores, once per output (UX 11.4), and the hook problems
    /// Export only names (S2b-C6). Laser and mill pages show them alike.
    pub(in crate::session) fn operation_output_warnings(
        &self,
        id: &str,
        uses: &[OutputUse],
    ) -> Vec<String> {
        let Some(config) = self.config_whole(id) else {
            return Vec::new();
        };
        let air = self.config_air_output(id).map(|(n, _)| n);
        let mut seen: Vec<u16> = Vec::new();
        let mut out = Vec::new();
        for used in uses {
            let n = used.output.output.get();
            let on_hook = config
                .outputs
                .iter()
                .any(|e| e.output.get() == n && matches!(e.target, OutputTarget::Hook { .. }));
            if on_hook && air != Some(n) && !seen.contains(&n) {
                seen.push(n);
                out.push(hook_output_warning(n));
            }
        }
        out.extend(self.hook_problems(id, &config, uses, &self.output.send.addons));
        out
    }

    /// The pairs of a CNC job: the words of operation `i` of the job at index `i`.
    ///
    /// # Errors
    /// The sentence of an output the config lacks, or of no config held (S2b-C5).
    pub(in crate::session) fn cnc_output_pairs(
        &self,
        id: &str,
        operations: usize,
        uses: &[OutputUse],
    ) -> Result<Vec<Option<OutputPair>>, String> {
        let config = self.config_whole(id).ok_or_else(|| first_missing(uses))?;
        pairs(operations, uses, &config)
    }

    /// The bytes and the refusal of a CNC job whose operations name outputs: the connector's
    /// translation of `canonical_text`.
    pub(in crate::session) fn cnc_translated(
        &self,
        id: &str,
        canonical_text: &str,
        uses: &[OutputUse],
        tools: &[JobTool],
        send: bool,
    ) -> Result<String, String> {
        self.translate_outputs(
            (id, Mode::Spindle),
            canonical_text,
            uses,
            // a spindle job reports no S maximum the connector would scale to: its own default
            (tools, None),
            send,
        )
    }

    /// Why the outputs of the active CNC page's job cannot go out (see
    /// [`Self::laser_output_refusal`]).
    pub(in crate::session) fn cnc_output_refusal(
        &self,
        uses: &[OutputUse],
        send: bool,
        work: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        if uses.is_empty() {
            return None;
        }
        let machine = self
            .active_cnc()
            .and_then(|p| p.copy.id)
            .unwrap_or_default();
        self.cached_refusal((0, send), &machine, work)
    }
}
