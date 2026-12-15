//! `admin.log`: one line per owner action, append only, `0600`, never leaving the host (A18;
//! addendum D9). Five tab-separated fields: time, event, by, subject, detail.

use std::net::IpAddr;
use std::path::{Path, PathBuf};

use curvyo_connector_core::Role;
use time::OffsetDateTime;

use crate::job_log::{append_private, log_time};

/// The file name in the state directory.
pub const ADMIN_LOG_FILE: &str = "admin.log";

/// One owner action; `by` (the acting client, empty for the host) is given beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// An owner restarted an interrupted job from a line (`specs/0132` criterion 13).
    RestartFromLine {
        /// The job's name.
        job_name: String,
        /// The job's id.
        job_id: String,
        /// The line.
        line: u32,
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
            Self::RestartFromLine {
                job_name,
                job_id,
                line,
            } => (
                "restart-from-line",
                job_name.clone(),
                format!("{job_id} line {line}"),
            ),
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

    /// Appends one line.
    ///
    /// # Errors
    /// The I/O error.
    pub fn append(&self, at: OffsetDateTime, by: &str, event: &AdminEvent) -> std::io::Result<()> {
        append_private(&self.path, &format_line(at, by, event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_local_configuration_and_the_shutdown_of_0169_have_their_lines() {
        let at = OffsetDateTime::from_unix_timestamp(1_795_010_771).unwrap();
        let local = format_line(at, "marc-laptop", &AdminEvent::ConfiguredLocally);
        assert_eq!(
            local,
            "2026-11-18T14:06:11Z\tconfigured\tmarc-laptop\t\tlocal file"
        );
        let off = format_line(at, "marc-laptop", &AdminEvent::Shutdown);
        assert_eq!(off, "2026-11-18T14:06:11Z\tshutdown\tmarc-laptop\t\t");
    }

    #[test]
    fn a18_the_log_matches_its_golden_file() {
        let dir = tempfile::tempdir().unwrap();
        let log = AdminLog::new(dir.path());
        let t = |s: i64| OffsetDateTime::from_unix_timestamp(1_795_010_771 + s).unwrap();
        let ctl = "curvyoctl@marc-laptop";
        let events = [
            (
                0,
                ctl,
                AdminEvent::Configured {
                    peer: "192.168.1.30".parse().unwrap(),
                },
            ),
            (
                149,
                ctl,
                AdminEvent::CodeIssued {
                    name: "Laptop".into(),
                    role: Role::Owner,
                },
            ),
            (171, "Laptop", AdminEvent::Paired { role: Role::Owner }),
            (
                369,
                ctl,
                AdminEvent::CodeIssued {
                    name: "Phone".into(),
                    role: Role::Member,
                },
            ),
            (414, "Phone", AdminEvent::Paired { role: Role::Member }),
            (
                830,
                "Laptop",
                AdminEvent::StartConfirmed {
                    requester: "Phone".into(),
                    job_name: "sign.gcode".into(),
                    job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
                    resume: false,
                },
            ),
            (
                1493,
                ctl,
                AdminEvent::Revoked {
                    name: "Phone".into(),
                    role: Role::Member,
                },
            ),
            (1729, "Laptop", AdminEvent::Unlocked),
            (
                3229,
                ctl,
                AdminEvent::ConfigChanged {
                    fields: vec!["controller", "name"],
                },
            ),
            (
                3300,
                "",
                AdminEvent::StartConfirmed {
                    requester: "odd\tname".into(),
                    job_name: "cut.gcode".into(),
                    job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
                    resume: true,
                },
            ),
        ];
        for (s, by, event) in events {
            log.append(t(s), by, &event).unwrap();
        }
        let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
        assert_eq!(text, include_str!("../tests/fixtures/admin.log"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(log.path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    /// `specs/0118` slice 2a: a confirmed Home is the same event with the detail `Home`; its
    /// golden is a file of its own, the first one stays as it was.
    #[test]
    fn a_confirmed_home_is_a_start_confirmed_line_that_names_home() {
        let dir = tempfile::tempdir().unwrap();
        let log = AdminLog::new(dir.path());
        let t = |s: i64| OffsetDateTime::from_unix_timestamp(1_795_010_771 + s).unwrap();
        log.append(
            t(0),
            "Laptop",
            &AdminEvent::HomeConfirmed {
                requester: "Phone".into(),
            },
        )
        .unwrap();
        log.append(
            t(60),
            "",
            &AdminEvent::HomeConfirmed {
                requester: "odd\tname".into(),
            },
        )
        .unwrap();
        let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
        assert_eq!(text, include_str!("../tests/fixtures/admin_home.log"));
    }

    /// `specs/0132` criterion 13 (`specs/0118` adrs R10): a restart from a line names the owner,
    /// the job and the line; a golden of its own.
    #[test]
    fn a_restart_from_a_line_names_owner_job_and_line() {
        let dir = tempfile::tempdir().unwrap();
        let log = AdminLog::new(dir.path());
        let t = OffsetDateTime::from_unix_timestamp(1_795_014_131).unwrap();
        let event = AdminEvent::RestartFromLine {
            job_name: "sign.gcode".into(),
            job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
            line: 1234,
        };
        log.append(t, "Laptop", &event).unwrap();
        let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
        assert_eq!(text, include_str!("../tests/fixtures/admin_restart.log"));
    }
}
