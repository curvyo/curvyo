//! Send to machine (`specs/0125-send-to-machine`; architect addendum B2, B3): the job bytes for the
//! connector, the one pending send, and the commit after the connector accepted the job.

use curvyo_laser_core::job::{ExportEffects, name as format_name};
use curvyo_library_core::Family;
use curvyo_ui_core::{SendCause, SendLink, SendMachine, send_button};
use serde::Serialize;

use super::super::Session;
use super::export::{HandOut, OUTPUT_NOTICE_MS};
use super::send_shape::{SendMode, SendShape, shape_cause};
use crate::session::machines::Mode;
use curvyo_connector_core::Dialect;

/// The cause of a page whose dialect a `LinuxCNC` connector does not take (UX 1.3).
const LINUXCNC_CAUSE: &str = "This connector drives a LinuxCNC machine";
/// The cause of a connector whose controller takes no job (a `LinuxCNC` host without the adapter:
/// `ControllerInfo.dialect_keys` is present and empty), in the connector's own words (UX 1.3).
const JOBS_NEED_ADAPTER: &str = "Jobs need the Curvyo adapter on the LinuxCNC host";
/// The cause of a page whose dialect the connector's GRBL-family controller does not take (a
/// grblHAL page on a GRBL 1.1 connector, Frage vd22 A).
const KEY_NOT_TAKEN: &str = "This connector's controller does not take this dialect";
/// How the frontend spells "present and empty" in [`Session::set_send_dialect_keys`] and "reported
/// none" in [`Session::set_send_s_max`].
const NO_JOBS: &str = "none";
/// The cause of a stored dialect key the controller does not list and this app does not know
/// (S1b-C23); the connector's own refusal of it is the backstop.
const NEEDS_NEWER_CONNECTOR: &str = "This machine needs a newer connector";
/// The cause of a laser job on a controller that reports no `S` maximum (S1b-C21).
const NO_S_MAX: &str = "The controller reports no S maximum";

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
    /// The controller reported settings and no `S` maximum among them (`$30`).
    no_s_max: bool,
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
    /// link store: `browser`, `not_paired`, `no_longer_paired`, `key_changed` or `paired`.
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

    /// Why a canonical job of the machine `id` and `mode` cannot go to the page's connector: the
    /// key its stored section names is not among the keys the controller takes, and for a key
    /// this app does not know either, "This machine needs a newer connector" (S1b-C23). `None`
    /// while the keys are unknown.
    pub(in crate::session) fn canonical_key_cause(
        &self,
        id: &str,
        mode: super::super::machines::Mode,
    ) -> Option<&'static str> {
        let key = self.config_section_key(id, mode)?;
        let keys = &self.output.send.keys;
        if keys.is_empty() || keys.contains(&key) {
            return None;
        }
        if self.config_section_known(id, mode) {
            self.send_key_cause(&key)
        } else {
            Some(NEEDS_NEWER_CONNECTOR)
        }
    }

    /// Why a laser page whose machine is moved cannot send: the controller reports no `S`
    /// maximum (S1b-C21), or its key is not taken (S1b-C23). `None` for a machine that is not
    /// moved, which is sent dialect text as before.
    pub(in crate::session) fn laser_canonical_cause(&self, id: &str) -> Option<&'static str> {
        use super::super::machines::Mode;
        // One order in every family (ux-notes 2.1): waiting, the S maximum, the key, the copy.
        if let Some(cause) = self.config_wait_cause(id) {
            return Some(cause);
        }
        if !self.config_sends_canonical(id, Mode::Laser) {
            return None;
        }
        if self.output.send.no_s_max {
            return Some(NO_S_MAX);
        }
        self.canonical_key_cause(id, Mode::Laser)
            .or_else(|| self.laser_config_copy_cause(id))
    }

    /// Why a page whose job is written in the dialect `key` cannot send to the page's connector:
    /// the controller takes other dialect keys (a `LinuxCNC` connector for a GRBL page, or the
    /// reverse). `None` while the keys are unknown.
    pub(in crate::session) fn send_key_cause(&self, key: &str) -> Option<&'static str> {
        let keys = &self.output.send.keys;
        if keys.is_empty() || keys.iter().any(|k| k == key) {
            return None;
        }
        let grbl_family = |k: &str| k.starts_with("mill-grbl") || k.starts_with("laser-grbl");
        Some(if keys.iter().any(|k| k == "mill-linuxcnc") {
            LINUXCNC_CAUSE
        } else if grbl_family(key) && keys.iter().any(|k| grbl_family(k)) {
            // A GRBL-family page and controller that differ in what the controller takes.
            KEY_NOT_TAKEN
        } else {
            "This connector drives a GRBL machine"
        })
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
            SendLink::Paired => None,
        }
    }

    /// Why the page's connector cannot take a job of `job` (`ux-notes.md` 25.3); `None` while it
    /// speaks it or is not known yet.
    pub(in crate::session) fn send_shape_cause(&self, job: SendShape) -> Option<&'static str> {
        if self.output.send.no_jobs {
            return Some(JOBS_NEED_ADAPTER);
        }
        // A laser job never goes to `LinuxCNC` (`specs/bkdk` Decision z3bf, UX 1.3).
        let linuxcnc_only = !self.output.send.keys.is_empty()
            && self.output.send.keys.iter().all(|k| k == "mill-linuxcnc");
        if linuxcnc_only && job.dialect == Dialect::Gcode && job.mode == Some(SendMode::Laser) {
            return Some("LinuxCNC takes spindle jobs only for now");
        }
        if linuxcnc_only && job.dialect != Dialect::Gcode {
            return Some(LINUXCNC_CAUSE);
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
        let (profile_id, address) = self.connector_of_page()?;
        let format = hand.input.machine.values.output_format;
        let sending = self.output.send.pending.is_some();
        let state = &self.output.send;
        let mut button = send_button(&hand.gate, format, state.link, sending, state.machine);
        let spoken = self
            .send_shape_cause(SendShape::LASER)
            .or_else(|| self.laser_canonical_cause(&profile_id));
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
                Some(spoken.map_or_else(
                    || format!("The connector does not speak {}", format_name(format)),
                    str::to_owned,
                )),
            ),
            Some(SendCause::NotPaired) => (Some("not_paired"), None),
            Some(SendCause::NoLongerPaired) => (Some("no_longer_paired"), None),
            Some(SendCause::KeyChanged) => (Some("key_changed"), None),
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
        if self.laser_canonical_cause(&profile_id).is_some() {
            return None;
        }
        let state = &mut self.output.send;
        let sending = state.pending.is_some();
        if !send_button(&job.gate, format, state.link, sending, state.machine).enabled
            || shape_cause(SendShape::LASER, state.controller).is_some()
        {
            return None;
        }
        let token = state.next;
        state.timed_out = None;
        state.next = state.next.wrapping_add(1);
        state.pending = Some((token, effects));
        let air = super::addon_send::send_air(&job.input.machine.values, &self.output.send.addons);
        let written =
            curvyo_laser_core::job::write_with_marks(format, &job.built.job, air.as_ref());
        // S1b-C20: a machine whose connector holds the laser section is sent canonical text, which
        // the connector translates with its config; a job the text cannot say as the config does
        // (it homes first, or it has reference marks whose map cannot name blocks) is sent as
        // dialect text from the copy, as before **(Proposal)**.
        let canonical = (written.marks.is_none()
            && self.config_sends_canonical(&profile_id, Mode::Laser))
        .then(|| curvyo_laser_core::job::canonical_text(&job.built.job, air.as_ref()))
        .flatten();
        // The marks' lines and centres in the bytes sent: the connector takes them as the job's
        // reference points after the first Start (`specs/x0k2-continue-job` criterion 38).
        let map = written.marks.map(|marks| curvyo_connector_core::JobMap {
            operations: Vec::new(),
            references: Some(
                marks
                    .centres
                    .map(|c| c.map(curvyo_connector_core::Millimetres)),
            ),
            marks: Some(marks.lines),
        });
        let (bytes, shape) = match canonical {
            Some(text) => (text.into_bytes(), SendShape::LASER.canonical()),
            None => (written.bytes, SendShape::LASER),
        };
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
