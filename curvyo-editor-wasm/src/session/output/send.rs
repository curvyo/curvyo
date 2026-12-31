//! Send to machine (`specs/0125-send-to-machine`; architect addendum B2, B3): the job bytes for the
//! connector, the one pending send, and the commit after the connector accepted the job.

use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::job::{ExportEffects, dialect, job_refusals, name as format_name};

use curvyo_library_core::Family;
use curvyo_ui_core::{SendCause, SendLink, SendMachine, send_button};
use serde::Serialize;

use super::super::Session;
use super::export::{HandOut, OUTPUT_NOTICE_MS};
use super::send_shape::{SendMode, SendShape, shape_cause};
use crate::session::machines::Mode;
use curvyo_connector_core::Dialect;
use machine_formats_core::laser::Dialect as LaserDialect;

mod canonical;

use canonical::NEEDS_NEWER_CONNECTOR;

/// The controllers that take jobs and whose motion Curvyo does not drive yet, by the dialect key
/// their connector names and by the name their connector reports (`specs/bkdk` UX 8.3: one table,
/// key to name).
const CONTROLLERS: [(&str, &str); 4] = [
    ("mill-linuxcnc", "LinuxCNC"),
    ("mill-smoothie", "Smoothieware"),
    (SMOOTHIE_LASER, "Smoothieware"),
    ("mill-duet", "Duet"),
];

/// Whether `key` is a dialect key of the GRBL family: the controllers whose motion Curvyo drives (one of the
/// GRBL and grblHAL connectors' keys, ADR bkdk, so no third copy of the list).
fn in_grbl_family(key: &str) -> bool {
    use curvyo_connector_core::canonical::{Family, dialect_keys};
    [Family::Grbl, Family::GrblHal]
        .into_iter()
        .any(|family| dialect_keys(family).iter().any(|k| k == key))
}

/// The key a Smoothieware connector lists once it takes laser jobs (bkdk slice 4).
const SMOOTHIE_LASER: &str = LaserDialect::Smoothie.key();

/// The keys of the `FluidNC` and grblHAL laser writers.
const FLUIDNC_LASER: &str = LaserDialect::FluidNc.key();
const GRBLHAL_LASER: &str = LaserDialect::GrblHal.key();

/// The cause of a page whose dialect a connector of another controller does not take, per
/// controller name (UX 1.3 and 8.3): "This connector drives a {name} machine".
fn drives_cause(name: &str) -> &'static str {
    match name {
        "LinuxCNC" => "This connector drives a LinuxCNC machine",
        "Smoothieware" => "This connector drives a Smoothieware machine",
        "Duet" => "This connector drives a Duet machine",
        _ => "This connector drives a GRBL machine",
    }
}

/// The cause of a laser job on a controller that takes spindle jobs only (UX 1.3 and 8.3).
fn spindle_only_cause(name: &str) -> &'static str {
    match name {
        "LinuxCNC" => "LinuxCNC takes spindle jobs only for now",
        "Smoothieware" => "Smoothieware takes spindle jobs only for now",
        _ => "Duet takes spindle jobs only for now",
    }
}

/// The cause of a connector whose controller takes no job (a `LinuxCNC` host without the adapter:
/// `ControllerInfo.dialect_keys` is present and empty), in the connector's own words (UX 1.3).
const JOBS_NEED_ADAPTER: &str = "Jobs need the Curvyo adapter on the LinuxCNC host";
/// The cause of a page whose dialect the connector's GRBL-family controller does not take (a
/// grblHAL page on a GRBL 1.1 connector, Frage vd22 A).
const KEY_NOT_TAKEN: &str = "This connector's controller does not take this dialect";
/// How the frontend spells "present and empty" in [`Session::set_send_dialect_keys`] and "reported
/// none" in [`Session::set_send_s_max`].
const NO_JOBS: &str = "none";

/// The first thing the page's dialect cannot write of its job, in Export's words: the one cause
/// Export and Send share (S4-C5, S4-C6).
pub(super) fn dialect_refusal(job: &super::job_cache::PageJob) -> Option<String> {
    job_refusals(&job.built.job).into_iter().next()
}

/// The Send button of the output group, present only for a profile that names a connector (S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SendView {
    /// Whether a press sends.
    pub enabled: bool,
    /// Why not: `blocked`, `browser`, `format_not_spoken`, `not_paired`, `no_longer_paired`,
    /// `key_changed` or `sending`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<&'static str>,
    /// The words of `blocked` (Export's own text) and `format_not_spoken`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The machine profile the connector belongs to.
    pub profile_id: String,
    /// The connector's address as the profile stores it.
    pub address: String,
    /// The machine family's key (`laser`, `cutter`, ...), so the shell never names a family.
    pub family: &'static str,
    /// Whether a press also starts the job, from the connector's last status (`0134` SS9).
    pub starts: bool,
    /// A number that changes whenever the job a press would send changes (`0134` UX P15).
    pub job: u64,
}

/// A job handed to the host for the connector.
#[derive(Debug, Clone, PartialEq)]
pub struct SentJobFile {
    /// The job text's bytes: the file Export would write.
    pub bytes: Vec<u8>,
    /// The page's name, the job's name at the connector.
    pub name: String,
    /// The machine profile whose pairing is used.
    pub profile_id: String,
    /// The connector's address.
    pub address: String,
    /// The token [`Session::send_job_done`] and [`Session::send_job_failed`] take.
    pub token: u32,
    /// The job's dialect and mode, as the page that built it says (`specs/0159` criterion 96).
    pub shape: SendShape,
    /// A plotter job's step in µm for the connector's cut meter (`specs/zxzg` MM14); `None` for
    /// G-code.
    pub step_um: Option<u32>,
    /// The tool-change plan of a CNC job with a description (`specs/3q0n` slice 7); `None`
    /// otherwise.
    pub plan: Option<curvyo_connector_core::change_guide::ChangePlan>,
    /// The job map of a CNC job: where its passes start (`specs/x0k2-continue-job` adrs X1); of a
    /// laser job with reference marks: where they are (adrs X14); `None` otherwise.
    pub map: Option<curvyo_connector_core::JobMap>,
    /// The tool table of a canonical job (`SubmitJob.tools`, `specs/bkdk` S1b-C20); empty for
    /// every job sent as dialect text.
    pub tools: Vec<curvyo_connector_core::JobTool>,
}

/// The one send in flight, the next token and the link to the connector.
#[derive(Debug, Default)]
pub(super) struct SendState {
    pending: Option<(u32, ExportEffects)>,
    /// A send that timed out unresolved: Send is enabled again, a late acceptance still commits.
    timed_out: Option<(u32, ExportEffects)>,
    next: u32,
    link: SendLink,
    machine: SendMachine,
    /// The dialect and mode the page's connector reported for its controller; `None` before.
    controller: Option<SendShape>,
    /// The dialect keys the connector's controller takes (`ControllerInfo.dialect_keys`); empty
    /// while unknown or when an older connector names none.
    keys: Vec<String>,
    /// The controller takes no job at all: its `dialect_keys` are present and empty.
    no_jobs: bool,
    /// The controller's own name (`ControllerInfo.name`), `""` while unknown: it names the
    /// controller of a connector that sends no dialect keys.
    controller_name: String,
    /// The controller reported settings and no `S` maximum among them (`$30`).
    no_s_max: bool,
    /// The canonical versions the connector reads (`formats.canonical` of the machine in `Machines`); empty while
    /// unknown or when a connector names none.
    canonical: Vec<u32>,
    /// What the page's connector announced of its add-ons (`specs/qg91-machine-heads` H15).
    pub(super) addons: super::addon_send::ConnectorAddons,
    /// The profiles bound to an enrolled connector, by id, with their machine room
    /// (`specs/yccg-cloud` ux-notes 22.5).
    cloud_bound: std::collections::BTreeMap<String, String>,
}

/// The notice after an accepted send: only the fixture jobs it switched off, `None` for none
/// (UX notes U11).
#[must_use]
pub fn send_notice(fixture_jobs_off: usize) -> Option<(String, u32)> {
    match fixture_jobs_off {
        0 => None,
        1 => Some((
            "Output turned off on 1 fixture job.".to_owned(),
            OUTPUT_NOTICE_MS,
        )),
        n => Some((
            format!("Output turned off on {n} fixture jobs."),
            OUTPUT_NOTICE_MS,
        )),
    }
}

impl Session {
    /// How the app stands to the connector of the active page (S3), set by the frontend from its
    /// link store: `browser`, `not_paired`, `no_longer_paired`, `key_changed`, `no_machine`,
    /// `machine_removed` or `paired`.
    pub fn set_send_link(&mut self, spelling: &str) {
        self.output.send.link = SendLink::parse(spelling);
    }

    /// The profiles bound to an enrolled connector (`specs/yccg-cloud` ux-notes 22.5), set by the
    /// frontend from the devices list's `machines` map: a JSON object of profile id to machine
    /// room. Such a profile has a connector without an address, keyed `cloud:<room>`. A text that
    /// is not such an object binds none.
    pub fn set_cloud_bound(&mut self, json: &str) {
        self.output.send.cloud_bound = serde_json::from_str(json).unwrap_or_default();
    }

    /// The machine rooms of the profiles bound to one, by profile id.
    pub(in crate::session) const fn cloud_rooms(
        &self,
    ) -> &std::collections::BTreeMap<String, String> {
        &self.output.send.cloud_bound
    }

    /// How the page's connector stands for a start (`0134` SS9), set by the frontend from its
    /// link store's last status: the state spelling and the controller's own word (`""` for
    /// none); an empty state for no status.
    pub fn set_send_machine(&mut self, state: &str, controller_word: &str) {
        self.output.send.machine = SendMachine::parse(state, controller_word);
    }

    /// The dialect and mode of the page connector's controller (`specs/0159` criterion 95), set
    /// by the frontend from its link store: the protocol's spellings, `""` before it is known.
    pub fn set_send_controller(&mut self, dialect: &str, mode: &str) {
        self.output.send.controller = SendShape::parse(dialect, mode);
    }

    /// The dialect keys of the page connector's controller (`specs/bkdk` S1-C29, UX 1.3), set by
    /// the frontend from its link store: the keys joined by commas, `""` while none are known, `"none"`
    /// for a controller that takes no job.
    pub fn set_send_dialect_keys(&mut self, keys: &str) {
        self.output.send.no_jobs = keys.trim() == NO_JOBS;
        self.output.send.keys = keys
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty() && *k != NO_JOBS)
            .map(str::to_owned)
            .collect();
    }

    /// The name the page's connector reports for its controller (`ControllerInfo.name`), set by the
    /// frontend from its link store, `""` while unknown.
    pub fn set_send_controller_name(&mut self, name: &str) {
        name.trim()
            .clone_into(&mut self.output.send.controller_name);
    }

    /// The name of the controller Curvyo does not move yet that the page's connector drives, from
    /// the dialect keys it takes (the name only for a connector that sends none); `None` for every
    /// other (UX 8.3).
    fn controller_without_motion(&self) -> Option<&'static str> {
        let state = &self.output.send;
        let found = if state.keys.is_empty() {
            CONTROLLERS
                .iter()
                .find(|(_, name)| *name == state.controller_name)
        } else {
            CONTROLLERS
                .iter()
                .find(|(key, _)| state.keys.iter().any(|k| k == key))
        };
        found.map(|(_, name)| *name)
    }

    /// Whether the page's connector announced the dialect keys of canonical jobs, which only a
    /// connector with the machine config does.
    pub(in crate::session) fn send_keys_announced(&self) -> bool {
        !self.output.send.keys.is_empty()
    }

    /// Whether the page's controller reported settings with no `S` maximum, set by the frontend
    /// from its link store: `"none"` for that, anything else (a number, `""` while unknown) for
    /// not. A laser job sent as canonical text needs the maximum to scale its `S` (S1b-C21).
    pub fn set_send_s_max(&mut self, s_max: &str) {
        self.output.send.no_s_max = s_max.trim() == NO_JOBS;
    }

    /// The canonical versions the page connector reads (`formats.canonical` of the machine in `Machines`, S1b-C36), set
    /// by the frontend from its link store: the versions joined by commas, `""` while unknown.
    pub fn set_send_canonical(&mut self, versions: &str) {
        self.output.send.canonical = versions
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
    }

    /// Why a page whose job is written in the dialect `key` cannot send to the page's connector:
    /// the controller takes other dialect keys (a `LinuxCNC` connector for a GRBL page, or the
    /// reverse). `None` while the keys are unknown.
    pub(in crate::session) fn send_key_cause(&self, key: &str) -> Option<&'static str> {
        let keys = &self.output.send.keys;
        if keys.is_empty() || keys.iter().any(|k| k == key) {
            return None;
        }
        let name = self.controller_without_motion();
        if name.is_none() && in_grbl_family(key) && keys.iter().any(|k| in_grbl_family(k)) {
            // A GRBL-family page and controller that differ in what the controller takes; a
            // connector that lists neither `laser-fluidnc` nor `laser-grblhal` is older than the key.
            return Some(
                if key == FLUIDNC_LASER && !keys.iter().any(|k| k == GRBLHAL_LASER) {
                    NEEDS_NEWER_CONNECTOR
                } else {
                    KEY_NOT_TAKEN
                },
            );
        }
        if key == SMOOTHIE_LASER && name == Some("Smoothieware") {
            return Some(NEEDS_NEWER_CONNECTOR);
        }
        Some(drives_cause(name.unwrap_or("GRBL")))
    }

    /// Why a laser page writing `format` cannot send to the page's connector by the key matrix of
    /// `specs/bkdk` ux-notes 9.4; `None` while the keys are unknown or the connector takes the page.
    pub(in crate::session) fn send_laser_cause(
        &self,
        format: OutputFormat,
    ) -> Option<&'static str> {
        let keys = &self.output.send.keys;
        if keys.is_empty() || !format.can_send() {
            return None;
        }
        let name = self.controller_without_motion();
        let smoothie = keys.iter().any(|k| k == SMOOTHIE_LASER);
        let key = dialect(format).key();
        // GRBL and grblHAL pages: only a Smoothieware connector that takes laser jobs names them.
        if key != SMOOTHIE_LASER && key != FLUIDNC_LASER {
            return (name == Some("Smoothieware") && smoothie)
                .then(|| drives_cause("Smoothieware"));
        }
        match name {
            Some(n) if n != "Smoothieware" || (key == FLUIDNC_LASER && !smoothie) => {
                Some(spindle_only_cause(n))
            }
            _ => self.send_key_cause(key),
        }
    }

    /// Why a family page's Send is greyed by the pairing (`0125` S3, as on a laser page): the
    /// spelling of the browser build, no pairing, a revoked one or a changed key; `None` while
    /// paired.
    pub(in crate::session) fn family_link_cause(&self) -> Option<&'static str> {
        match self.output.send.link {
            SendLink::Browser => Some("browser"),
            SendLink::NotPaired => Some("not_paired"),
            SendLink::NoLongerPaired => Some("no_longer_paired"),
            SendLink::KeyChanged => Some("key_changed"),
            SendLink::NoMachine => Some("no_machine"),
            SendLink::MachineRemoved => Some("machine_removed"),
            SendLink::Paired => None,
        }
    }

    /// Why the page's connector cannot take a job of `job` (`ux-notes.md` 25.3); `None` while it
    /// speaks it or is not known yet.
    pub(in crate::session) fn send_shape_cause(&self, job: SendShape) -> Option<&'static str> {
        if self.output.send.no_jobs {
            return Some(JOBS_NEED_ADAPTER);
        }
        // A laser job never goes to LinuxCNC, Smoothieware or Duet (`specs/bkdk` Decision z3bf,
        // UX 1.3 and 8.3).
        let mut takes_laser = false;
        if let Some(name) = self.controller_without_motion() {
            let keys = &self.output.send.keys;
            let only = keys
                .iter()
                .all(|k| CONTROLLERS.iter().any(|(key, n)| k == key && *n == name));
            takes_laser = name == "Smoothieware" && keys.iter().any(|k| k == SMOOTHIE_LASER);
            if only
                && !takes_laser
                && job.dialect == Dialect::Gcode
                && job.mode == Some(SendMode::Laser)
            {
                return Some(spindle_only_cause(name));
            }
            if only && job.dialect != Dialect::Gcode {
                return Some(drives_cause(name));
            }
            // A Smoothieware or Duet connector that sends no dialect keys is older than the
            // jobs it would take: its press would end in "Not for ... yet" (S3j-C14). Asked
            // last: a laser or plotter job is refused by every connector of that family.
            if keys.is_empty() && name != "LinuxCNC" {
                return Some(NEEDS_NEWER_CONNECTOR);
            }
        }
        // The Smoothieware connector reports mode spindle but takes a laser job by its dialect key
        // (S4-C10, ADR zy8h decision 6): the key decided above, so the mode is not compared.
        if takes_laser && job.dialect == Dialect::Gcode && job.mode == Some(SendMode::Laser) {
            return None;
        }
        shape_cause(job, self.output.send.controller)
    }

    /// A token for a family page's send, which commits nothing: [`Self::send_job_done`] answers
    /// it with `None`.
    pub(in crate::session) fn next_send_token(&mut self) -> u32 {
        let state = &mut self.output.send;
        let token = state.next;
        state.next = state.next.wrapping_add(1);
        token
    }

    /// Whether a press of Send to machine now also starts the job (`0134` SS9, UX P4): the
    /// check made at the arming and at the confirming press, after [`Self::set_send_machine`].
    #[must_use]
    pub fn send_will_start(&self) -> bool {
        self.output_group_view()
            .and_then(|view| view.send)
            .is_some_and(|send| send.starts)
    }

    /// The profile id and connector address of the active page, `None` without an address.
    fn connector_of_page(&self) -> Option<(String, String)> {
        let id = self.active_copy()?.read.copy.id?;
        let record = self.manufacturing.machine.profiles.find(&id)?;
        let mut address = record.connection.connector_address.trim().to_owned();
        if address.is_empty()
            && let Some(room) = self.output.send.cloud_bound.get(&id)
        {
            address = format!("cloud:{room}");
        }
        (!address.is_empty() && !record.is_builtin()).then_some((id, address))
    }

    /// The Send button for the output group view, `None` for a profile without a connector.
    pub(super) fn send_view(
        &self,
        hand: &super::job_cache::PageJob,
        blocked: Option<String>,
    ) -> Option<SendView> {
        let format = hand.input.machine.values.output_format;
        // Marlin's file is exported, never sent (S4-C10): no Send button at all.
        if !format.can_send() {
            return None;
        }
        let (profile_id, address) = self.connector_of_page()?;
        let sending = self.output.send.pending.is_some();
        let state = &self.output.send;
        let mut button = send_button(&hand.gate, format, state.link, sending, state.machine);
        // The key causes first (ux-notes 9.4), then what the dialect cannot write (9.5, the words
        // Export shows), then the moved machine's own causes.
        let spoken: Option<String> = self
            .send_laser_cause(format)
            .or_else(|| self.send_shape_cause(SendShape::LASER))
            .map(str::to_owned)
            .or_else(|| dialect_refusal(hand))
            .or_else(|| self.laser_canonical_cause(&profile_id).map(str::to_owned))
            // S2b-C4 to S2b-C6: the operation's own words, after the causes of waiting for the setup
            .or_else(|| self.laser_output_refusal(hand, true));
        if button.enabled && spoken.is_some() {
            button.enabled = false;
            button.starts = false;
            button.cause = Some(SendCause::FormatNotSpoken(format));
        }
        let (cause, text) = match button.cause {
            None => (None, None),
            Some(SendCause::Blocked) => (Some("blocked"), blocked),
            Some(SendCause::Browser) => (Some("browser"), None),
            Some(SendCause::FormatNotSpoken(format)) => (
                Some("format_not_spoken"),
                Some(spoken.unwrap_or_else(|| {
                    format!("The connector does not speak {}", format_name(format))
                })),
            ),
            Some(SendCause::NotPaired) => (Some("not_paired"), None),
            Some(SendCause::NoLongerPaired) => (Some("no_longer_paired"), None),
            Some(SendCause::KeyChanged) => (Some("key_changed"), None),
            Some(SendCause::NoMachine) => (Some("no_machine"), None),
            Some(SendCause::MachineRemoved) => (Some("machine_removed"), None),
            Some(SendCause::Sending) => (Some("sending"), None),
            Some(SendCause::ListFull) => (Some("list_full"), None),
        };
        Some(SendView {
            enabled: button.enabled,
            cause,
            text,
            profile_id,
            address,
            family: Family::Laser.key(),
            starts: button.starts,
            job: hand.generation,
        })
    }

    /// The job of the active laser page for the connector (S6): the gate is checked again at
    /// this moment, and `None` unless Send is enabled. Nothing is written to the project.
    pub fn send_job(&mut self) -> Option<SentJobFile> {
        if self.document.is_view_only() {
            return None;
        }
        // A CNC page sends its G-code (`specs/0161`, ADR 0098 decision 3), a plotter page its
        // HPGL, GP-GL or CutcutGo job (`specs/0159` criterion 96).
        if self.active_cnc().is_some() {
            return self.cnc_send_job();
        }
        if self.active_plotter().is_some() {
            return self.plotter_send_job();
        }
        let (profile_id, address) = self.connector_of_page()?;
        let HandOut { job, effects } = self.hand_out()?;
        let format = job.input.machine.values.output_format;
        if !format.can_send()
            || self.laser_canonical_cause(&profile_id).is_some()
            || self.send_laser_cause(format).is_some()
            || self.send_shape_cause(SendShape::LASER).is_some()
            || dialect_refusal(&job).is_some()
            || self.laser_output_refusal(&job, true).is_some()
        {
            return None;
        }
        let state = &mut self.output.send;
        let sending = state.pending.is_some();
        if !send_button(&job.gate, format, state.link, sending, state.machine).enabled {
            return None;
        }
        let air = super::addon_send::send_air(&job.input.machine.values, &self.output.send.addons);
        // S1b-C20: a machine whose connector holds the laser section is sent canonical text, which
        // the connector translates with its config; a job that homes first carries E8 and a job
        // with reference marks names them in the lines of the text (S1b-C35, S1b-C36). Any other
        // machine is sent the dialect text of its copy, as before.
        let (bytes, shape, marks) = if self.config_sends_canonical(&profile_id, Mode::Laser) {
            // An air pump the connector holds as an output is carried by `M68`/`M67` (S2-C8); an
            // operation's output by its own words (S2b-C3).
            // invariant: `laser_output_refusal` ran above, so every output the job names is in the config
            let canonical = self.laser_output_text(&profile_id, &job).ok()?;
            (
                canonical.text.into_bytes(),
                SendShape::LASER.canonical(),
                canonical.marks.map(|m| (m.centres, m.lines)),
            )
        } else {
            // invariant: `dialect_refusal` ran before any byte, so the dialect lacks nothing the job needs
            let written =
                curvyo_laser_core::job::write_with_marks(format, &job.built.job, air.as_ref())
                    .ok()?;
            (
                written.bytes,
                SendShape::LASER,
                written
                    .marks
                    .map(|m| (m.centres.map(|c| c.map(|v| v.0)), m.lines)),
            )
        };
        // Only now is the send pending: a write that fails leaves no token taken.
        let state = &mut self.output.send;
        let token = state.next;
        state.timed_out = None;
        state.next = state.next.wrapping_add(1);
        state.pending = Some((token, effects));
        // The marks' lines and centres in the bytes sent: the connector takes them as the job's
        // reference points after the first Start (`specs/x0k2-continue-job` criterion 38).
        let map = marks.map(|(centres, lines)| curvyo_connector_core::JobMap {
            operations: Vec::new(),
            references: Some(centres.map(|c| c.map(curvyo_connector_core::Millimetres))),
            marks: Some(lines),
        });
        Some(SentJobFile {
            bytes,
            name: job.input.name.clone(),
            profile_id,
            address,
            token,
            shape,
            step_um: None,
            plan: None,
            map,
            tools: Vec::new(),
        })
    }

    /// The connector accepted the job of `token` (S10): one step "Send job to machine", then
    /// Lasered at `now_ms`. The notice when fixture jobs were switched off; `None` otherwise and
    /// for an unknown or used token, which commits nothing.
    pub fn send_job_done(&mut self, token: u32, now_ms: u64) -> Option<(String, u32)> {
        let state = &mut self.output.send;
        let slot = if state
            .pending
            .as_ref()
            .is_some_and(|(held, _)| *held == token)
        {
            &mut state.pending
        } else {
            &mut state.timed_out
        };
        let (held, effects) = slot.take()?;
        if held != token {
            *slot = Some((held, effects));
            return None;
        }
        let jobs_on = self.commit_job_effects(
            &effects,
            curvyo_document_core::SEND_JOB_COMMIT_LABEL,
            now_ms,
        );
        send_notice(jobs_on)
    }

    /// The send of `token` did not end with an accepted job (S11): nothing is committed.
    pub fn send_job_failed(&mut self, token: u32) {
        if self
            .output
            .send
            .pending
            .as_ref()
            .is_some_and(|(held, _)| *held == token)
        {
            self.output.send.pending = None;
        }
        if self
            .output
            .send
            .timed_out
            .as_ref()
            .is_some_and(|(held, _)| *held == token)
        {
            self.output.send.timed_out = None;
        }
    }

    /// The send of `token` got no answer within the host's bound (S7, S8): Send is enabled
    /// again, nothing is committed now, and an acceptance that still arrives for `token` commits
    /// once until the next send is handed out.
    pub fn send_job_timed_out(&mut self, token: u32) {
        let state = &mut self.output.send;
        if state
            .pending
            .as_ref()
            .is_some_and(|(held, _)| *held == token)
        {
            state.timed_out = state.pending.take();
        }
    }
}
