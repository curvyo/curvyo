//! The words of reaching a connector through the cloud (`specs/yccg-cloud` ux-notes 22.4 to 22.11,
//! 22.14; criteria 69, 71, 76, 77, 82 to 84, 87, 92, 117, 119).

use crate::library_browser_text::grouped;

/// The Machines tab section's heading.
pub const CONNECTORS_HEADING: &str = "Connectors";
/// The path word: the job goes through the cloud.
pub const PATH_CLOUD: &str = "Through the cloud";
/// The path word: the job goes over the local network.
pub const PATH_LAN: &str = "On the local network";
/// The link line and state line when the channel failed to verify (criterion 71).
pub const NOT_VERIFIED: &str = "The connection to this machine could not be verified.";
/// The row's word and the greyed cause for [`NOT_VERIFIED`].
pub const NOT_VERIFIED_WORD: &str = "Not verified";
/// The state line and a racing send's refusal when the connector is not connected (criterion 84).
pub const MACHINE_OFFLINE: &str = "Machine offline";
/// The row's word for [`MACHINE_OFFLINE`].
pub const OFFLINE_WORD: &str = "Offline";
/// A channel was open and dropped (`0064`'s word, criterion 82).
pub const CONNECTION_LOST: &str = "Connection lost";
/// The first channel of this session is being opened.
pub const CONNECTING: &str = "Connecting...";
/// The greyed cause while the first channel opens.
pub const CONNECTING_CAUSE: &str = "Connecting";
/// The row's word and cause when the room's account is disabled (criterion 76).
pub const OWNER_DISABLED_WORD: &str = "Owner disabled";
/// The row's word and cause when the operator deleted the machine room (criterion 87).
pub const DELETED_WORD: &str = "Deleted on the server";
/// The row's word and cause when the connector's version is older than the app's minimum
/// (`curvyo-connector-core::CONNECTOR_MIN_VERSION`, criterion 83).
pub const UPDATE_WORD: &str = "Update the connector";
/// The greyed cause on a device removed from the maker's devices (criterion 74).
pub const REMOVED_WORD: &str = "Removed from your devices";
/// The state line on a removed device (0096's first sentence).
pub const REMOVED_LINE: &str = "This device was removed from your devices.";
/// The row's word when another owner enrolled the connector (criterion 77).
pub const ENROLLED_ELSEWHERE_WORD: &str = "Enrolled elsewhere";
/// The Enrol button's cause on a cloud that speaks a relay protocol below 6.
pub const CLOUD_TOO_OLD: &str = "This cloud must be updated for machines";
/// The cause and second line while the connector exits after its job (criterion 124 a).
pub const EXITS_AFTER_JOB: &str = "The connector exits after this job";
/// The armed Start's sentence of the first start through the cloud (Frage 1tx9 A).
pub const START_WARNING: &str = "If the connection drops, Curvyo cannot stop this job from here. Start only when someone can stop it at the machine.";
/// A command the cloud path does not carry in slice d (adrs.md §d.2.12).
pub const USE_THE_LAN: &str = "Use the local network for this";
/// Rotate credentials, its name and tooltip.
pub const ROTATE: &str = "Rotate credentials";
/// The Connector pick's first row (ux-notes 22.5).
pub const PICK_BY_ADDRESS: &str = "By address";
/// Why the Connector pick is greyed while the connector holds a job for the machine (S5).
pub const JOB_RUNNING: &str = "A job is running";
/// Rotate credentials while armed (S2: the job goes on).
pub const ROTATE_ARMED: &str =
    "Rotate credentials. Apps paired on the local network must pair again; a running job goes on.";
/// The keyring line after 5 s without the connector catching up (criterion 75).
pub const KEYRING_BEHIND: &str = "This machine has not seen your latest change.";
/// The trust block's and body's labels.
pub const LABEL_CONNECTOR: &str = "Connector";
/// "Belongs to".
pub const LABEL_BELONGS_TO: &str = "Belongs to";
/// "This app".
pub const LABEL_THIS_APP: &str = "This app";
/// "Path".
pub const LABEL_PATH: &str = "Path";
/// "Key".
pub const LABEL_KEY: &str = "Key";
/// "Version".
pub const LABEL_VERSION: &str = "Version";
/// The role words (`0128`).
pub const ROLE_OWNER: &str = "Owner";
/// The role word of a member device.
pub const ROLE_MEMBER: &str = "Member";
/// The log warning's button.
pub const LOG_OK: &str = "OK";

/// The connector's end of a job, as its `Status` and job list say (ux-notes 22.6, 22.15 A2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobEnd {
    /// The program's end.
    Completed {
        /// Lines sent.
        lines: u64,
    },
    /// A client's stop.
    Stopped {
        /// The line it stopped at.
        line: u64,
        /// Who stopped it, as the job log names the client.
        by: Option<String>,
    },
    /// The machine's alarm.
    Alarm {
        /// Its meaning.
        meaning: String,
        /// Its number.
        number: u32,
    },
    /// The controller's error.
    Failed {
        /// The line.
        line: u64,
        /// The controller's cause.
        cause: String,
    },
    /// The machine's power or its link.
    LostController {
        /// The line.
        line: u64,
    },
    /// The operator's second signal (criterion 124 b).
    InterruptedStopped {
        /// The line.
        line: u64,
    },
    /// A kill, crash or power loss of the connector's host (criterion 124 d).
    InterruptedUnclean {
        /// The line.
        line: u64,
    },
}

/// "Stopped at line 1,204 by Laptop", or without a name "Stopped at line 1,204".
#[must_use]
pub fn stopped_by(line: u64, client: Option<&str>) -> String {
    match client.filter(|c| !c.is_empty()) {
        Some(client) => format!("Stopped at line {} by {client}", grouped(line)),
        None => format!("Stopped at line {}", grouped(line)),
    }
}

/// "Interrupted at line 1,204: the connector was stopped".
#[must_use]
pub fn interrupted_stopped(line: u64) -> String {
    format!(
        "Interrupted at line {}: the connector was stopped",
        grouped(line)
    )
}

/// "Interrupted near line 1,204: the connector ended without a stop".
#[must_use]
pub fn interrupted_unclean(line: u64) -> String {
    format!(
        "Interrupted near line {}: the connector ended without a stop",
        grouped(line)
    )
}

/// The state line of a job that ended (criterion 119): a closed list that names no cloud, app,
/// token, account or log.
#[must_use]
pub fn job_end_text(end: &JobEnd) -> String {
    match end {
        JobEnd::Completed { lines } => format!("Completed, {} lines", grouped(*lines)),
        JobEnd::Stopped { line, by } => stopped_by(*line, by.as_deref()),
        JobEnd::Alarm { meaning, number } => format!("Alarm: {meaning} (alarm {number})"),
        JobEnd::Failed { line, cause } => format!("Failed at line {}: {cause}", grouped(*line)),
        JobEnd::LostController { line } => {
            format!("Lost the controller at line {}", grouped(*line))
        }
        JobEnd::InterruptedStopped { line } => interrupted_stopped(*line),
        JobEnd::InterruptedUnclean { line } => interrupted_unclean(*line),
    }
}

/// "Owner disabled: Laser PC takes no start through the cloud."
#[must_use]
pub fn owner_disabled(connector: &str) -> String {
    format!("Owner disabled: {connector} takes no start through the cloud.")
}

/// "Laser PC was deleted on the server. Enrol it again to reach it through the cloud."
#[must_use]
pub fn room_deleted(connector: &str) -> String {
    format!("{connector} was deleted on the server. Enrol it again to reach it through the cloud.")
}

/// "Update the connector: Laser PC runs 0.4.2, this app needs 0.5.0 or newer."
#[must_use]
pub fn update_connector(connector: &str, has: &str, needs: &str) -> String {
    format!("{UPDATE_WORD}: {connector} runs {has}, this app needs {needs} or newer.")
}

/// "Laser PC was enrolled by another owner. It takes no jobs from your devices now."
#[must_use]
pub fn enrolled_elsewhere(connector: &str) -> String {
    format!("{connector} was enrolled by another owner. It takes no jobs from your devices now.")
}

/// "Stop did not reach Laser PC: it cannot be reached." (`what` is "Stop" or "Pause").
#[must_use]
pub fn stop_not_sent(what: &str, connector: &str) -> String {
    format!("{what} did not reach {connector}: it cannot be reached.")
}

/// "Not received completely (50 %)".
#[must_use]
pub fn not_received(percent: u8) -> String {
    format!("Not received completely ({} %)", percent.min(100))
}

/// The row's machine state: `0064`'s state word, "Running 42 %" with the line count's percent.
#[must_use]
pub fn machine_state_text(state: &str, percent: Option<u8>) -> String {
    match state {
        "Idle" | "Done" => "Idle".into(),
        "Receiving" => "Sending".into(),
        "Ready" => "Ready".into(),
        "AwaitingLocalStart" => "Waiting for the start at the machine".into(),
        "Running" => match percent {
            Some(p) => format!("Running {} %", p.min(100)),
            None => "Running".into(),
        },
        "Paused" => "Paused".into(),
        "Alarm" => "Alarm".into(),
        "NoController" => "No controller".into(),
        other => other.to_owned(),
    }
}

/// The path word of a reachable connector.
#[must_use]
pub fn path_word(cloud: bool) -> &'static str {
    if cloud { PATH_CLOUD } else { PATH_LAN }
}

/// The row's line 2 of a reachable connector: "Through the cloud · Idle".
#[must_use]
pub fn reachable_line(cloud: bool, machine_state: &str) -> String {
    format!("{} · {machine_state}", path_word(cloud))
}

/// The row's accessible name: "Laser PC, connector, through the cloud, idle".
#[must_use]
pub fn connector_row_name(connector: &str, line: &str) -> String {
    format!(
        "{connector}, connector, {}",
        line.replace(" · ", ", ").to_lowercase()
    )
}

/// The Connector pick's label: "Connector: by address" or "Connector: Laser PC".
#[must_use]
pub fn connector_pick_label(connector: Option<&str>) -> String {
    match connector {
        Some(name) => format!("Connector: {name}"),
        None => "Connector: by address".into(),
    }
}

/// The Connector pick's accessible name: "Connector of Ortur LM3".
#[must_use]
pub fn connector_pick_name(machine: &str) -> String {
    format!("Connector of {machine}")
}

/// "Must pair again: Laptop, Workshop PC" (the LAN apps a rotation unpaired).
#[must_use]
pub fn must_pair_again(names: &[String]) -> String {
    format!("Must pair again: {}", names.join(", "))
}

/// The owner's Remove of a connector the server deleted or another owner enrolled (ux-notes 22.11):
/// "Remove Laser PC from your devices".
#[must_use]
pub fn remove_connector_name(connector: &str) -> String {
    format!("Remove {connector} from your devices")
}

/// "Could not rotate the credentials: `<cause>`."
#[must_use]
pub fn could_not_rotate(cause: &str) -> String {
    format!("Could not rotate the credentials: {cause}.")
}

/// Which of the connector's logs no longer extends what this device saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogWhich {
    /// `admin.log`.
    Admin,
    /// `jobs.log`.
    Jobs,
    /// Both.
    Both,
}

/// "Laser PC's admin log changed: it no longer continues the log this device saw on 22 Dec at
/// 14:03. Check it on that computer with curvyoctl log verify."
#[must_use]
pub fn log_changed(connector: &str, which: LogWhich, seen_at: &str) -> String {
    let (what, them) = match which {
        LogWhich::Admin => ("admin log", "the log"),
        LogWhich::Jobs => ("job log", "the log"),
        LogWhich::Both => ("admin and job logs", "the logs"),
    };
    let verb = if which == LogWhich::Both {
        "changed: they no longer continue"
    } else {
        "changed: it no longer continues"
    };
    format!(
        "{connector}'s {what} {verb} {them} this device saw on {seen_at}. Check it on that computer with curvyoctl log verify."
    )
}

/// When this device saw a log head, for [`log_changed`]: "22 Dec at 14:03" (seconds since the
/// Unix epoch, local time `offset_minutes` east of UTC).
#[must_use]
pub fn seen_at_text(seconds: u64, offset_minutes: i32) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let local = i64::try_from(seconds).unwrap_or(i64::MAX / 2) + i64::from(offset_minutes) * 60;
    let (_, month, day) = crate::workspace_text::civil_date(local.div_euclid(86_400));
    let clock = local.rem_euclid(86_400);
    // invariant: `civil_date` gives a month in 1..=12.
    let month = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    format!(
        "{day} {month} at {:02}:{:02}",
        clock / 3600,
        clock % 3600 / 60
    )
}

/// "Waits until Laser PC has seen your latest change".
#[must_use]
pub fn start_waits(connector: &str) -> String {
    format!("Waits until {connector} has seen your latest change")
}

/// "Laser PC refused: a job is running." (S5).
#[must_use]
pub fn refused_job_running(connector: &str) -> String {
    format!("{connector} refused: a job is running.")
}

/// "Sent by Laptop · A7KQ" in the job log: the sending device and the first group of its
/// fingerprint (criterion 93).
#[must_use]
pub fn sent_by(device: &str, fingerprint: &str) -> String {
    let group: String = fingerprint
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(4)
        .collect();
    if group.is_empty() {
        format!("Sent by {device}")
    } else {
        format!("Sent by {device} · {group}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_end() -> Vec<JobEnd> {
        vec![
            JobEnd::Completed { lines: 5000 },
            JobEnd::Stopped {
                line: 1204,
                by: Some("Laptop".into()),
            },
            JobEnd::Stopped {
                line: 1204,
                by: None,
            },
            JobEnd::Alarm {
                meaning: "Hard limit".into(),
                number: 1,
            },
            JobEnd::Failed {
                line: 12,
                cause: "Unsupported command (error 20)".into(),
            },
            JobEnd::LostController { line: 9 },
            JobEnd::InterruptedStopped { line: 1204 },
            JobEnd::InterruptedUnclean { line: 1204 },
        ]
    }

    #[test]
    fn d3_119_no_end_word_names_the_cloud_the_app_a_token_an_account_or_a_log() {
        for end in every_end() {
            let text = job_end_text(&end).to_lowercase();
            for word in ["cloud", " app", "token", "log ", "account"] {
                assert!(!text.contains(word), "{text} names {word}");
            }
        }
    }

    #[test]
    fn d3_the_end_words_of_22_6() {
        let texts: Vec<String> = every_end().iter().map(job_end_text).collect();
        assert_eq!(
            texts,
            [
                "Completed, 5,000 lines",
                "Stopped at line 1,204 by Laptop",
                "Stopped at line 1,204",
                "Alarm: Hard limit (alarm 1)",
                "Failed at line 12: Unsupported command (error 20)",
                "Lost the controller at line 9",
                "Interrupted at line 1,204: the connector was stopped",
                "Interrupted near line 1,204: the connector ended without a stop",
            ]
        );
    }

    #[test]
    fn d3_the_formatted_states_of_22_14() {
        assert_eq!(
            update_connector("Laser PC", "0.4.2", "0.5.0"),
            "Update the connector: Laser PC runs 0.4.2, this app needs 0.5.0 or newer."
        );
        assert_eq!(
            owner_disabled("Laser PC"),
            "Owner disabled: Laser PC takes no start through the cloud."
        );
        assert_eq!(
            room_deleted("Laser PC"),
            "Laser PC was deleted on the server. Enrol it again to reach it through the cloud."
        );
        assert_eq!(
            stop_not_sent("Stop", "Laser PC"),
            "Stop did not reach Laser PC: it cannot be reached."
        );
        assert_eq!(not_received(50), "Not received completely (50 %)");
        assert_eq!(
            reachable_line(true, &machine_state_text("Idle", None)),
            "Through the cloud · Idle"
        );
        assert_eq!(
            reachable_line(false, &machine_state_text("Running", Some(42))),
            "On the local network · Running 42 %"
        );
        assert_eq!(
            connector_row_name("Laser PC", "Through the cloud · Idle"),
            "Laser PC, connector, through the cloud, idle"
        );
        assert_eq!(
            remove_connector_name("Laser PC"),
            "Remove Laser PC from your devices"
        );
        assert_eq!(connector_pick_label(None), "Connector: by address");
        assert_eq!(
            connector_pick_label(Some("Laser PC")),
            "Connector: Laser PC"
        );
        assert_eq!(
            must_pair_again(&["Laptop".into(), "Workshop PC".into()]),
            "Must pair again: Laptop, Workshop PC"
        );
        assert_eq!(
            log_changed("Laser PC", LogWhich::Admin, "22 Dec at 14:03"),
            "Laser PC's admin log changed: it no longer continues the log this device saw on 22 Dec at 14:03. Check it on that computer with curvyoctl log verify."
        );
        // 2026-12-22 13:03 UTC, shown one hour east.
        assert_eq!(seen_at_text(1_797_944_580, 60), "22 Dec at 14:03");
        assert_eq!(
            sent_by("Laptop", "A7KQ 3MZT 9XWD 4PLR"),
            "Sent by Laptop · A7KQ"
        );
    }

    #[test]
    fn d3_every_sentence_naming_a_button_contains_its_constant() {
        assert!(ROTATE_ARMED.starts_with(ROTATE));
        assert!(update_connector("a", "1", "2").starts_with(UPDATE_WORD));
        assert!(owner_disabled("a").starts_with(OWNER_DISABLED_WORD));
    }
}
