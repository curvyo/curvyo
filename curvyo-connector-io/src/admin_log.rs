//! `admin.log`: one line per owner action, append only, `0600`, never leaving the host (A18;
//! addendum D9). Five tab-separated fields: time, event, by, subject, detail; each line chained
//! (`crate::chained_log`, `specs/yccg-cloud` criterion 81).

use std::net::IpAddr;
use std::path::{Path, PathBuf};

use curvyo_connector_core::log_chain::{self, LogHead};
use curvyo_connector_core::{ConfirmLog, EntryKind, MachineId, Millimetres, Role, ToolLog};
use time::OffsetDateTime;

use crate::job_log::log_time;

/// The file name in the state directory.
pub const ADMIN_LOG_FILE: &str = "admin.log";

/// The word of [`AdminEvent::MachineRemoved`].
const MACHINE_REMOVED: &str = "machine-removed";

/// One owner action; `by` (the acting client, empty for the host) is given beside it.
#[derive(Debug, Clone, PartialEq)]
pub enum AdminEvent {
    /// The first configuration, from this peer.
    Configured {
        /// The sender's address.
        peer: IpAddr,
    },
    /// The first configuration, written into the state directory by the desktop app under the
    /// connector's lock (ADR 0107 decision 5): the address is `local file`.
    ConfiguredLocally,
    /// A later configuration changed these top-level fields.
    ConfigChanged {
        /// `controller`, `listen`, `require_home`, `log_level`, `name`, `owner`, in that order.
        fields: Vec<&'static str>,
    },
    /// A machine was added (`specs/0177` MM6).
    MachineAdded {
        /// Its id.
        id: MachineId,
        /// Its name.
        name: String,
    },
    /// A machine got another name.
    MachineRenamed {
        /// Its id.
        id: MachineId,
        /// The name it had.
        from: String,
        /// Its name.
        name: String,
    },
    /// A machine was removed, and its job log with it (criterion 45).
    MachineRemoved {
        /// Its id.
        id: MachineId,
        /// Its name.
        name: String,
        /// The last head of its job log; none without a line.
        head: Option<LogHead>,
        /// Found at the start: the file on this computer no longer names it.
        local_file: bool,
    },
    /// An owner's `Shutdown` ended the connector.
    Shutdown,
    /// A pairing code was issued for this name and role; never the code.
    CodeIssued {
        /// The name the pairing will be recorded under.
        name: String,
        /// Its role.
        role: Role,
    },
    /// The acting client paired with this role.
    Paired {
        /// Its role.
        role: Role,
    },
    /// A client was unpaired.
    Revoked {
        /// Its name.
        name: String,
        /// Its role.
        role: Role,
    },
    /// The controller's alarm lock was left.
    Unlocked,
    /// A start or resume that waited was confirmed.
    StartConfirmed {
        /// Who asked for it.
        requester: String,
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// A resume rather than a start.
        resume: bool,
    },
    /// A member's Home that waited was confirmed (`specs/0118` 37); the line names Home.
    HomeConfirmed {
        /// Who asked for it.
        requester: String,
    },
    /// An owner removed a job another client sent from the job list.
    JobRemoved {
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// Who sent it.
        sent_by: String,
    },
    /// "Run next automatically" was set or cleared on a listed job.
    RunNextSet {
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// The new value.
        on: bool,
    },
    /// An owner continued an interrupted job at a line (`specs/0132` criterion 13,
    /// `specs/x0k2-continue-job` criterion 9).
    ContinueJob {
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// The line.
        line: u32,
        /// The proposed entry, or how many steps earlier.
        kind: EntryKind,
        /// What the owner confirmed with it: the work offset he set up again, the reference
        /// point he put the head on (`specs/x0k2-continue-job` criteria 12, 25).
        confirmed: ConfirmLog,
    },
    /// An owner pressed Set reference 1 or 2: the head's place for a job's entry (`specs/x0k2-continue-job`
    /// criterion 27).
    JobReference {
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// 1 or 2.
        index: u8,
        /// The head's machine X and Y.
        machine: [Millimetres; 2],
        /// The same place in work coordinates.
        work: [Millimetres; 2],
    },
    /// A stored job did not come back after a restart: its name, then its id and the cause.
    JobDropped {
        /// The job's name.
        job_name: String,
        /// `<id> <cause>`.
        detail: String,
    },
    /// The connector does not announce itself on the local network (`specs/0173`): why.
    AdvertiseUnavailable {
        /// The reason, as a fact.
        reason: String,
    },
    /// The stored job list could not be read: every stored job was dropped.
    JobListDropped {
        /// The cause.
        detail: String,
    },
    /// A maintenance task was added (`specs/zxzg-machine-maintenance`).
    ServiceAdded {
        /// Its name.
        name: String,
        /// Its interval in words ("100 tenths of an hour", "30 days").
        interval: String,
    },
    /// A maintenance task was renamed or got another interval.
    ServiceEdited {
        /// Its new name.
        name: String,
        /// Its new interval in words.
        interval: String,
    },
    /// A maintenance task was removed.
    ServiceRemoved {
        /// Its name.
        name: String,
    },
    /// A maintenance task was marked done.
    ServiceDone {
        /// Its name.
        name: String,
        /// The counter it had, in words ("counter 37800 s", "counter 31 days").
        counter: String,
    },
    /// `service.json` could not be read: every task was dropped.
    ServiceDropped {
        /// The cause.
        detail: String,
    },
    /// An owner stored the machine config (`specs/bkdk` S1b-C2): the new file's `base`.
    MachineConfigSet {
        /// The SHA-256 of the stored file.
        base: String,
    },
    /// `machine-config.json` could not be read: it is kept as `.damaged` and none is held.
    MachineConfigDropped {
        /// The cause.
        detail: String,
    },
    /// An owner stored the machine's tool table (`specs/cac8` criterion 36): the new file's `base`
    /// and what changed, `T5 length_mm`, `T3 added`, `T2 removed`.
    ToolTableSet {
        /// The SHA-256 of the stored file.
        base: String,
        /// The rows and fields that changed, in table order.
        changes: Vec<String>,
    },
    /// `tool-table.json` could not be read: it is kept as `.damaged` and none is held.
    ToolTableDropped {
        /// The cause.
        detail: String,
    },
    /// A configured hook at the connector's start (ADR gy9m R7): its add-on, name, path and
    /// SHA-256, or why it cannot run.
    Hook {
        /// The add-on id.
        id: String,
        /// `<hook> <path> sha256=<hex>`, or `<hook> <cause>`.
        detail: String,
    },
    /// A hook call failed: `<event> <cause>`.
    HookFailed {
        /// The add-on id.
        id: String,
        /// `<event> <cause>`.
        detail: String,
    },
    /// An owner resumed without the add-ons for the rest of the job.
    AddonSkipped {
        /// The add-on id.
        id: String,
    },
    /// The controller took a setting from its old value to a new one (ADR fv64); the old value is
    /// the connector's own fresh read, empty when the controller had not listed the setting.
    SettingWritten {
        /// The setting, `$110`.
        key: String,
        /// The value before.
        old: String,
        /// The value after.
        new: String,
        /// Why it was written, when more than a table edit: `calibration` ends the detail.
        reason: Option<curvyo_connector_core::WriteReason>,
    },
    /// A file source (`LinuxCNC`'s INI) took a key from an old value to a new one (ADR rgmg
    /// decision 5): the file, the key, both values and the backup's path.
    FileSettingWritten {
        /// The file's path.
        file: String,
        /// The key, `ini:AXIS_X.MAX_VELOCITY`.
        key: String,
        /// The value before.
        old: String,
        /// The value after.
        new: String,
        /// The verified backup of the file before the write.
        backup: String,
    },
    /// The controller took a point line from an owner (`specs/3q0n` slice 4c, ADR sznq).
    PointSet {
        /// The line written, `G10 L20 P1 X0 Y0`.
        line: String,
    },
    /// An owner locked settings with `curvyoctl` (ADR xw54).
    SettingsLocked {
        /// The keys, `$110 $111`, or `all, 74 keys`.
        keys: String,
        /// The call came from the connector's own host.
        local: bool,
    },
    /// `curvyoctl jog arm` was taken: the connector's input hook may jog (ADR 2sak).
    JogArmed,
    /// The input hook was disarmed, by `command`, `expired`, `state` or `device-gone`.
    JogDisarmed {
        /// The cause's word.
        cause: String,
    },
    /// An owner asked whether the input hook is armed.
    JogArmStatus,
    /// An owner confirmed a row of a tool change or released it (`specs/3q0n` S7-C20).
    ChangeConfirm {
        /// The change's number, its tool and the row's key.
        detail: String,
    },
    /// An `ApplyConfig` added the input hook `id`; its client is `client`.
    InputHookAdded {
        /// The `[[inputs]]` id.
        id: String,
        /// The client the connector minted.
        client: String,
    },
    /// A fire step of a laser power test started (`specs/3q0n` S12-C5, ADR p4a3 decision 10):
    /// the power `S` and the dwell in milliseconds; the client is `by`.
    FireTest {
        /// The `S` value written.
        s: u32,
        /// The dwell in milliseconds.
        dwell_ms: u32,
    },
    /// An owner lifted locks with `curvyoctl` on the host (ADR xw54).
    SettingsUnlocked {
        /// The keys, or `all, n keys`.
        keys: String,
        /// The call came from the connector's own host (always true: a remote lift is refused).
        local: bool,
    },
    /// A pairing attempt from this address failed (`specs/yccg-cloud` criterion 81); never the
    /// code.
    PairFailed {
        /// The address.
        peer: IpAddr,
        /// `wrong-code`, `no-code`, `expired`, `timed-out`.
        reason: &'static str,
    },
    /// An `Auth` from this address was refused; never the token.
    AuthFailed {
        /// The address.
        peer: IpAddr,
        /// `unknown-token` or `expired`.
        reason: &'static str,
    },
    /// A command of the acting client was refused.
    CommandRefused {
        /// The message type.
        kind: String,
        /// The error code.
        code: String,
    },
    /// The acting client's token was renewed (criterion 80).
    TokenRenewed,
    /// The acting client (`terminal` for the connector's own) stopped this running job
    /// (criterion 119); `jobs.log` keeps its fixed word "Stopped".
    JobStopped {
        /// The job's name.
        job_name: String,
    },
    /// Rotate credentials: the clients whose pairing ended.
    Rotated {
        /// How many must pair again.
        unpaired: usize,
    },
    /// The cloud link changed its state (`specs/yccg-cloud` adrs.md §d.2.5): the state's word and
    /// the cloud's address.
    CloudState {
        /// `connecting`, `linked`, `owner-disabled`, `cloud-too-old`, `login-required`,
        /// `deleted`, `removed`, `certificate`.
        state: &'static str,
        /// The cloud's address (not secret).
        url: String,
    },
    /// An owner started an enrolment in the cloud at `url` (`specs/yccg-cloud` adrs.md §d.2.4).
    Enrol {
        /// The cloud's address (not secret).
        url: String,
    },
    /// The cloud gave the enrolment its slot; the code itself is in no log.
    EnrolCodeIssued,
    /// The enrolment is done: the machine room's first 8 hex and the app's fingerprint.
    Enrolled {
        /// The machine room's first 8 hex.
        room: String,
        /// The enrolling app's identity fingerprint.
        app: String,
    },
    /// The enrolment ended without one; the reason's word.
    EnrolFailed {
        /// `expired`, `wrong-code`, `mismatch`, `cancelled`, `unreachable`, ...
        reason: &'static str,
    },
    /// Before a move the connector removed itself from its machine room (criterion 77):
    /// whether the cloud took the removal.
    CloudLeft {
        /// The old machine room's first 8 hex.
        room: String,
        /// The cloud took the self-removal.
        told: bool,
    },
    /// A channel through the cloud was refused (criterion 73): the opener's member id in 8 hex.
    /// At most one line per opener and reason a minute (review S4).
    ChannelRefused {
        /// The first 8 hex of the opener's member id.
        member: String,
        /// `not-a-member`, `limit`, `handshake`, `starting` or `rotation`.
        reason: &'static str,
        /// This refusal and the ones of the minute before that were not written; written as
        /// ` count=<n>` only above 1.
        count: u32,
    },
}

fn origin_word(local: bool) -> &'static str {
    if local { "local" } else { "remote" }
}

/// `owner` or `member`, as the file and `curvyoctl` write a role.
#[must_use]
pub fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Member => "member",
    }
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// "800.000 -> 811.359 (calibration)": the old value (or "(not listed)"), the new one and, when
/// the write had one, its reason.
fn written_words(
    old: &str,
    new: &str,
    reason: Option<curvyo_connector_core::WriteReason>,
) -> String {
    let old = if old.is_empty() { "(not listed)" } else { old };
    let why = reason.map_or_else(String::new, |r| format!(" ({})", r.word()));
    format!("{old} -> {new}{why}")
}

impl AdminEvent {
    // One arm per event: the table of the log's words, which reads as a table or not at all.
    #[allow(clippy::too_many_lines)]
    fn fields(&self) -> (&'static str, String, String) {
        match self {
            Self::Configured { peer } => ("configured", String::new(), peer.to_string()),
            Self::ConfiguredLocally => ("configured", String::new(), "local file".to_owned()),
            Self::MachineAdded { id, name } => ("machine-added", name.clone(), id.to_string()),
            Self::MachineRenamed { id, from, name } => {
                ("machine-renamed", name.clone(), format!("{id} was {from}"))
            }
            Self::MachineRemoved {
                id,
                name,
                head,
                local_file,
            } => {
                let last = head.as_ref().map_or_else(String::new, |h| {
                    format!(" last job log line n={} hash={}", h.n, h.hash)
                });
                let from = if *local_file { " local file" } else { "" };
                (MACHINE_REMOVED, name.clone(), format!("{id}{last}{from}"))
            }
            Self::Shutdown => ("shutdown", String::new(), String::new()),
            Self::ConfigChanged { fields } => ("config-changed", String::new(), fields.join(", ")),
            Self::CodeIssued { name, role } => {
                ("code-issued", name.clone(), role_word(*role).to_owned())
            }
            Self::Paired { role } => ("paired", String::new(), role_word(*role).to_owned()),
            Self::Revoked { name, role } => ("revoked", name.clone(), role_word(*role).to_owned()),
            Self::Unlocked => ("unlocked", String::new(), String::new()),
            Self::StartConfirmed {
                requester,
                job_name,
                job_id,
                resume,
            } => {
                let tail = if *resume { " resume" } else { "" };
                (
                    "start-confirmed",
                    requester.clone(),
                    format!("{job_name} {job_id}{tail}"),
                )
            }
            Self::HomeConfirmed { requester } => {
                ("start-confirmed", requester.clone(), "Home".to_owned())
            }
            Self::JobRemoved {
                job_name,
                job_id,
                sent_by,
            } => (
                "job-removed",
                job_name.clone(),
                format!("{job_id} sent by {sent_by}"),
            ),
            Self::RunNextSet {
                job_name,
                job_id,
                on,
            } => (
                "run-next-set",
                job_name.clone(),
                format!("{job_id} {}", if *on { "on" } else { "off" }),
            ),
            Self::ContinueJob {
                job_name,
                job_id,
                line,
                kind,
                confirmed,
            } => (
                "continue-job",
                job_name.clone(),
                format!(
                    "{}{}",
                    match kind {
                        EntryKind::Proposed => format!("{job_id} line {line} proposed"),
                        EntryKind::Earlier(n) => format!("{job_id} line {line} earlier by {n}"),
                    },
                    confirmed_words(confirmed)
                ),
            ),
            Self::JobReference {
                job_name,
                job_id,
                index,
                machine,
                work,
            } => {
                let xy = |v: &[Millimetres; 2]| format!("X{} Y{}", mm(v[0]), mm(v[1]));
                (
                    "job-reference",
                    job_name.clone(),
                    format!(
                        "{job_id} reference {index} machine {} work {}",
                        xy(machine),
                        xy(work)
                    ),
                )
            }
            Self::JobDropped { job_name, detail } => {
                ("job-dropped", job_name.clone(), detail.clone())
            }
            Self::AdvertiseUnavailable { reason } => {
                ("advertise-unavailable", String::new(), reason.clone())
            }
            Self::JobListDropped { detail } => ("job-list-dropped", String::new(), detail.clone()),
            Self::ServiceAdded { name, interval } => {
                ("service-added", name.clone(), interval.clone())
            }
            Self::ServiceEdited { name, interval } => {
                ("service-edited", name.clone(), interval.clone())
            }
            Self::ServiceRemoved { name } => ("service-removed", name.clone(), String::new()),
            Self::ServiceDone { name, counter } => ("service-done", name.clone(), counter.clone()),
            Self::ServiceDropped { detail } => ("service-dropped", String::new(), detail.clone()),
            Self::MachineConfigSet { base } => {
                ("machine-config-set", String::new(), format!("base {base}"))
            }
            Self::MachineConfigDropped { detail } => {
                ("machine-config-dropped", String::new(), detail.clone())
            }
            Self::ToolTableSet { base, changes } => (
                "tool-table-set",
                String::new(),
                if changes.is_empty() {
                    format!("base {base}")
                } else {
                    format!("{}; base {base}", changes.join(", "))
                },
            ),
            Self::ToolTableDropped { detail } => {
                ("tool-table-dropped", String::new(), detail.clone())
            }
            Self::Hook { id, detail } => ("hook", id.clone(), detail.clone()),
            Self::HookFailed { id, detail } => ("hook-failed", id.clone(), detail.clone()),
            Self::AddonSkipped { id } => ("addon-skipped", id.clone(), String::new()),
            Self::SettingWritten {
                key,
                old,
                new,
                reason,
            } => (
                "setting-written",
                key.clone(),
                written_words(old, new, *reason),
            ),
            Self::FileSettingWritten {
                file,
                key,
                old,
                new,
                backup,
            } => (
                "setting-written",
                key.clone(),
                format!("{old} -> {new} in {file}, backup {backup}"),
            ),
            Self::PointSet { line } => ("point-set", line.clone(), String::new()),
            Self::SettingsLocked { keys, local } => (
                "settings-locked",
                keys.clone(),
                origin_word(*local).to_owned(),
            ),
            Self::JogArmed => ("jog-armed", String::new(), String::new()),
            Self::JogDisarmed { cause } => ("jog-disarmed", cause.clone(), String::new()),
            Self::JogArmStatus => ("jog-arm-status", String::new(), String::new()),
            Self::ChangeConfirm { detail } => ("change-confirm", detail.clone(), String::new()),
            Self::InputHookAdded { id, client } => ("input-hook-added", id.clone(), client.clone()),
            Self::FireTest { s, dwell_ms } => {
                ("fire-test", format!("S{s}"), format!("{dwell_ms} ms"))
            }
            Self::SettingsUnlocked { keys, local } => (
                "settings-unlocked",
                keys.clone(),
                origin_word(*local).to_owned(),
            ),
            Self::PairFailed { peer, reason } => {
                ("pair-failed", peer.to_string(), (*reason).to_owned())
            }
            Self::AuthFailed { peer, reason } => {
                ("auth-failed", peer.to_string(), (*reason).to_owned())
            }
            Self::CommandRefused { kind, code } => ("command-refused", kind.clone(), code.clone()),
            Self::TokenRenewed => ("token-renewed", String::new(), String::new()),
            Self::JobStopped { job_name } => ("job-stopped", job_name.clone(), String::new()),
            Self::CloudState { state, url } => ("cloud", (*state).to_owned(), url.clone()),
            Self::Enrol { url } => ("enrol", url.clone(), String::new()),
            Self::EnrolCodeIssued => ("enrol-code-issued", String::new(), String::new()),
            Self::Enrolled { room, app } => {
                ("enrolled", format!("room={room}"), format!("app={app}"))
            }
            Self::EnrolFailed { reason } => {
                ("enrol-failed", String::new(), format!("reason={reason}"))
            }
            Self::CloudLeft { room, told } => (
                "cloud-left",
                format!("room={room}"),
                if *told { "told" } else { "not-told" }.to_owned(),
            ),
            Self::ChannelRefused {
                member,
                reason,
                count,
            } => (
                "channel-refused",
                format!("member={member}"),
                if *count > 1 {
                    format!("reason={reason} count={count}")
                } else {
                    format!("reason={reason}")
                },
            ),
            Self::Rotated { unpaired } => (
                "rotated",
                String::new(),
                format!("{unpaired} must pair again"),
            ),
        }
    }
}

/// `<time> TAB <event> TAB <by> TAB <subject> TAB <detail>`, control characters as a space.
#[must_use]
pub fn format_line(at: OffsetDateTime, by: &str, event: &AdminEvent) -> String {
    let (name, subject, detail) = event.fields();
    format!(
        "{}\t{name}\t{}\t{}\t{}",
        log_time(at),
        clean(by),
        clean(&subject),
        clean(&detail)
    )
}

/// The admin log of one state directory.
#[derive(Debug, Clone)]
pub struct AdminLog {
    path: PathBuf,
}

impl AdminLog {
    /// The log in `dir`.
    #[must_use]
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join(ADMIN_LOG_FILE),
        }
    }

    /// Where the log is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether a line tells of the removal of the machine `id`.
    pub(crate) fn tells_removal(&self, id: MachineId) -> bool {
        let id = id.to_string();
        let text = std::fs::read(&self.path).unwrap_or_default();
        String::from_utf8_lossy(&text)
            .lines()
            .filter_map(log_chain::entry)
            .any(|line| {
                let mut fields = line.split('\t');
                fields.nth(1) == Some(MACHINE_REMOVED)
                    && fields.nth(2).is_some_and(|detail| detail.starts_with(&id))
            })
    }

    /// Appends one line.
    ///
    /// # Errors
    /// The I/O error.
    pub fn append(&self, at: OffsetDateTime, by: &str, event: &AdminEvent) -> std::io::Result<()> {
        self.write(&format_line(at, by, event))
    }

    /// Appends the line of a change made in the files of this computer while no connector runs:
    /// its detail ends with the address `local file` (`specs/0177` MM6).
    ///
    /// # Errors
    /// The I/O error.
    pub(crate) fn append_local(
        &self,
        at: OffsetDateTime,
        by: &str,
        event: &AdminEvent,
    ) -> std::io::Result<()> {
        self.write(&format!("{} local file", format_line(at, by, event)))
    }

    fn write(&self, line: &str) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            crate::identity::make_dir(dir)?;
        }
        crate::chained_log::append(&self.path, line)
    }
}

#[cfg(test)]
mod tests;

/// A coordinate of a log line: three decimals, a sign only when negative.
fn mm(value: Millimetres) -> String {
    let text = format!("{:.3}", value.0);
    if text == "-0.000" {
        "0.000".to_owned()
    } else {
        text
    }
}

/// The words a continue's confirmations add to its `continue-job` line: the work offset old and
/// new, then the reference point with the head's machine XY and the shift, then whose word the
/// tool length rests on (Frage d3et B).
fn confirmed_words(confirmed: &ConfirmLog) -> String {
    use std::fmt::Write as _;
    let mut words = String::new();
    if let Some((old, new)) = confirmed.workpiece {
        let axes = |v: [Millimetres; 3]| format!("X{} Y{} Z{}", mm(v[0]), mm(v[1]), mm(v[2]));
        let _ = write!(words, " workpiece {} -> {}", axes(old), axes(new));
    }
    if let Some(r) = confirmed.reference {
        let xy = |v: [Millimetres; 2]| format!("X{} Y{}", mm(v[0]), mm(v[1]));
        let _ = write!(
            words,
            " reference {} machine {} shift {}",
            xy(r.point),
            xy(r.machine),
            xy(r.shift)
        );
    }
    if let Some(pair) = confirmed.pair {
        let xy = |v: [Millimetres; 2]| format!("X{} Y{}", mm(v[0]), mm(v[1]));
        let _ = write!(
            words,
            " references {} then {}, {} now {}, {} apart {} turn {:.2} deg shift {}",
            pair.source.word(),
            xy(pair.then[0]),
            xy(pair.then[1]),
            xy(pair.now[0]),
            xy(pair.now[1]),
            mm(pair.difference),
            pair.degrees,
            xy(pair.shift)
        );
    }
    match confirmed.tool {
        Some(ToolLog::Same) => words.push_str(" tool same"),
        Some(ToolLog::Measured) => words.push_str(" tool measured"),
        None => {}
    }
    words
}
