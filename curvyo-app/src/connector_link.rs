//! What the connector commands answer: plain data for the webview, and the mapping from the
//! client's errors. No Tauri here, so the tables are tested without a window.

use curvyo_connector_core::{
    ConnectorMode, ControllerInfo, MachineId, MachineSummary, Message, RejectReason, Role,
};
use curvyo_connector_io::client::ClientError;
use curvyo_connector_io::frames::RefusalReason;
use curvyo_connector_io::job_send::SendError;
use curvyo_connector_io::pairing::PairError;
use serde::Serialize;

/// Why the connector could not be used; one line of the row each (`ux-notes.md` section 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum LinkError {
    /// No pairing is stored for this profile.
    NotPaired,
    /// This computer has no credential store to keep a pairing in.
    NoCredentialStore,
    /// The typed address is none of `host`, `host:port`, `[v6]:port`.
    BadAddress,
    /// Nothing listens at the address.
    Unreachable { address: String },
    /// No answer in 5 s.
    TimedOut,
    /// The key changed; both fingerprints are in the printed form.
    KeyChanged { stored: String, presented: String },
    /// The connector no longer knows the token.
    NoLongerPaired,
    /// Another protocol version.
    ProtocolMismatch { connector: u32 },
    /// The connector is in maintenance mode and takes no login (`specs/0128` A26).
    InMaintenance,
    /// The connector refused a call only an owner may make: this app is a member (A26).
    MemberOnly,
    /// The profile holds no machine of the connector: nothing was sent (`specs/0177` criterion 41).
    NoMachinePicked,
    /// The connector no longer has the profile's machine (`specs/0177` criterion 21).
    MachineRemoved,
    /// Anything else, as the one fixed text [`OTHER_TEXT`]; the detail goes to the log only.
    Other { message: String },
}

/// What the row says of an error it has no words for.
pub(crate) const OTHER_TEXT: &str = "Connector error";

impl LinkError {
    /// An unmapped error: the detail is logged, the row gets the fixed short text.
    pub(crate) fn other(detail: &impl std::fmt::Display) -> Self {
        eprintln!("curvyo connector: {detail}");
        Self::Other {
            message: OTHER_TEXT.to_owned(),
        }
    }
}

impl From<ClientError> for LinkError {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::BadAddress(_) => Self::BadAddress,
            ClientError::Unreachable(address) => Self::Unreachable { address },
            ClientError::TimedOut => Self::TimedOut,
            ClientError::KeyChanged { stored, presented } => Self::KeyChanged {
                stored: stored.fingerprint(),
                presented: presented.fingerprint(),
            },
            ClientError::NoLongerPaired => Self::NoLongerPaired,
            ClientError::ProtocolMismatch { connector } => Self::ProtocolMismatch { connector },
            ClientError::InMaintenance => Self::InMaintenance,
            ClientError::NoMachinePicked => Self::NoMachinePicked,
            ClientError::MachineRemoved => Self::MachineRemoved,
            // It went between the list and the message.
            ClientError::Protocol(code) if code == "UnknownMachine" => Self::MachineRemoved,
            other => Self::other(&other),
        }
    }
}

/// The answer of a connection test or a status read.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum TestAnswer {
    /// Connected and authenticated.
    Connected {
        controller: Option<String>,
        /// What the controller reported (`specs/0127` G19): the Controller block's rows.
        controller_info: Option<Box<ControllerInfo>>,
        protocol: u32,
        version: String,
        connector_name: String,
        /// The connector's machines (`specs/0177` criterion 19).
        machines: Vec<MachineSummary>,
        /// The profile's machine as it stands; absent while `machine_error` says why.
        status: Option<Box<Message>>,
        /// `noMachinePicked` or `machineRemoved`: the connector answers, the profile has no
        /// machine there.
        machine_error: Option<LinkError>,
        /// This app's role, from `Authenticated` (`specs/0128` A26); absent from an older connector.
        role: Option<Role>,
        /// This app's name in the connector's client list.
        client_name: Option<String>,
        /// The connector's owner label ("Belongs to"), from `Welcome`.
        owner_label: Option<String>,
        /// The canonical versions the connector reads (`formats.canonical` of the machine in `Machines`); absent from
        /// an older connector and from one whose controller takes no canonical job.
        canonical: Option<Vec<u32>>,
        /// The machine config versions the connector reads (`formats.config` of the machine in `Machines`); absent
        /// from a connector before bkdk slice 2, which reads format 1 only.
        config_formats: Option<Vec<u32>>,
        /// Whether the connector loops a frame with its controller (`frame.looped` of the machine,
        /// ADR zc4t); `None` from an older connector, which sends no `frame`.
        frame_loop: Option<bool>,
        /// The connector's frame power cap in per mille of `$30` (`frame` of the machine, `specs/0140`
        /// criterion 2): above 0 only where frame power may go out; `None` from an older one.
        frame_power_cap: Option<u16>,
    },
    /// A connector in maintenance mode, reached without a pairing (`specs/0128` UX notes 8.4): the
    /// key it shows, how long its setup window stays open and the ports of its computer
    /// (`specs/crx6` criterion 6).
    Maintenance {
        protocol: u32,
        version: String,
        fingerprint: String,
        closes_in_s: u64,
        ports: Vec<String>,
    },
    /// Not connected.
    Failed { error: LinkError },
}

/// The owner label a `Welcome` mode carries.
pub(crate) fn owner_label(mode: Option<&ConnectorMode>) -> Option<String> {
    match mode {
        Some(ConnectorMode::Configured { owner }) => owner.clone(),
        _ => None,
    }
}

/// The role the connector grants this app: a foreground connector has no owners, so every paired
/// app acts as owner there (`specs/0132` ADR L4); the UI follows that, not the paired label.
pub(crate) fn effective_role(mode: Option<&ConnectorMode>, role: Option<Role>) -> Option<Role> {
    match (mode, role) {
        (Some(ConnectorMode::Foreground), Some(_)) => Some(Role::Owner),
        _ => role,
    }
}

impl TestAnswer {
    pub(crate) fn controller_name(controller: Option<ControllerInfo>) -> Option<String> {
        controller.map(|c| c.name)
    }
}

/// The answer of pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PairAnswer {
    /// Paired; the row shows the name and the key.
    Paired {
        connector_name: String,
        fingerprint: String,
        /// The ids of the connector's machines, for the profile's pick (`specs/0177` MM13).
        machines: Vec<MachineId>,
        /// The connector shows another key than the pairing before: it was reset.
        new_key: bool,
    },
    /// A wrong code (or another key in between).
    WrongCode { attempts_left: u8 },
    /// The third wrong attempt: the code is spent.
    CodeSpent,
    /// The code is older than 10 minutes.
    CodeExpired,
    /// There is no such code (used, or none issued).
    CodeNotValid,
    /// The connection failed.
    Failed { error: LinkError },
}

impl From<PairError> for PairAnswer {
    fn from(error: PairError) -> Self {
        match error {
            PairError::Refused {
                reason: RefusalReason::WrongCode,
                attempts_left: 0,
            } => Self::CodeSpent,
            PairError::Refused {
                reason: RefusalReason::WrongCode,
                attempts_left,
            } => Self::WrongCode { attempts_left },
            PairError::Refused {
                reason: RefusalReason::CodeExpired,
                ..
            } => Self::CodeExpired,
            PairError::Refused {
                reason: RefusalReason::NoCode,
                ..
            }
            | PairError::BadCode => Self::CodeNotValid,
            PairError::Unverified => Self::WrongCode { attempts_left: 0 },
            PairError::Client(e) => Self::Failed { error: e.into() },
        }
    }
}

/// The answer of Send job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum SendAnswer {
    /// The file dialog was cancelled.
    Cancelled,
    /// The connector holds the job.
    Ready {
        name: String,
        lines: u32,
        bytes: u64,
    },
    /// The connector refused it.
    Rejected { name: String, reason: String },
    /// The connector refused it and said why: the page shows `text` as sent (`specs/bkdk` S1-C28).
    #[serde(rename = "rejected")]
    RejectedSaying {
        name: String,
        reason: String,
        text: String,
    },
    /// The chosen file could not be read; nothing was sent.
    Unreadable { name: String },
    /// The connection failed.
    Failed { error: LinkError },
}

/// Why sending a picked file failed: the file itself, or the transfer.
#[derive(Debug)]
pub(crate) enum FileSendError {
    /// Reading the file failed (missing, no permission); the connector was not involved.
    Unreadable,
    Send(SendError),
}

impl From<SendError> for FileSendError {
    fn from(error: SendError) -> Self {
        Self::Send(error)
    }
}

/// The words of a refusal, for the wire (`RejectReason` names).
pub(crate) fn reject_name(reason: RejectReason) -> String {
    format!("{reason:?}")
}

impl SendAnswer {
    pub(crate) fn from_error(name: &str, error: FileSendError) -> Self {
        match error {
            FileSendError::Unreadable => Self::Unreadable {
                name: name.to_owned(),
            },
            FileSendError::Send(SendError::Rejected(reason)) => Self::Rejected {
                name: name.to_owned(),
                reason: reject_name(reason),
            },
            FileSendError::Send(SendError::RejectedSaying(reason, text)) => Self::RejectedSaying {
                name: name.to_owned(),
                reason: reject_name(reason),
                text,
            },
            FileSendError::Send(SendError::Client(e)) => Self::Failed { error: e.into() },
        }
    }
}

/// The answer of a job command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum CommandAnswer {
    /// Sent; the new state arrives as a status.
    Done,
    /// The state does not allow it.
    WrongState,
    /// The connector refused with words of its own ("`LinuxCNC` is off", `specs/bkdk` S1-C42): shown
    /// as `Not started: <text>` for a Start or Resume.
    Refused { text: String },
    /// The job is not the one the connector holds, or this app does not know it.
    UnknownJob,
    /// `require_home` is set and the machine has not been homed (`specs/0169` criterion 19).
    HomeRequired,
    /// The connector is older than the message (`UnknownType`): a typed jog is not offered.
    Unsupported,
    /// A path's target lies outside the travel; nothing was sent (`specs/3q0n` S4c-C10).
    OutsideTravel,
    /// The connection failed.
    Failed { error: LinkError },
}

impl CommandAnswer {
    pub(crate) fn from_error(error: ClientError) -> Self {
        match &error {
            ClientError::Protocol(text) if text == "WrongState" => Self::WrongState,
            ClientError::Said { text } => Self::Refused { text: text.clone() },
            ClientError::Protocol(text) if text == "UnknownJob" => Self::UnknownJob,
            ClientError::Protocol(text) if text == "HomeRequired" => Self::HomeRequired,
            ClientError::Protocol(text) if text == "UnknownType" => Self::Unsupported,
            ClientError::Protocol(text) if text == "OutsideTravel" => Self::OutsideTravel,
            ClientError::Protocol(text) if text == "OwnerRequired" => Self::Failed {
                error: LinkError::MemberOnly,
            },
            _ => Self::Failed {
                error: error.into(),
            },
        }
    }
}

/// What the row shows of a stored pairing without a connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PairingView {
    pub(crate) connector_name: String,
    pub(crate) fingerprint: String,
    /// The app's pairing with the connector on this computer: no row's Forget removes it.
    pub(crate) this_computer: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_io::spki::SpkiHash;

    #[test]
    fn a_refused_start_of_an_unhomed_machine_has_its_own_answer() {
        let refused = ClientError::Protocol("HomeRequired".to_owned());
        assert!(matches!(
            CommandAnswer::from_error(refused),
            CommandAnswer::HomeRequired
        ));
    }

    #[test]
    fn a_foreground_connector_treats_every_paired_app_as_owner() {
        let configured = ConnectorMode::Configured { owner: None };
        assert_eq!(
            effective_role(Some(&ConnectorMode::Foreground), Some(Role::Member)),
            Some(Role::Owner)
        );
        assert_eq!(effective_role(Some(&ConnectorMode::Foreground), None), None);
        assert_eq!(
            effective_role(Some(&configured), Some(Role::Member)),
            Some(Role::Member)
        );
        assert_eq!(effective_role(None, Some(Role::Member)), Some(Role::Member));
    }

    #[test]
    fn pairing_refusals_become_the_texts_of_the_row() {
        let refused = |reason, attempts_left| PairError::Refused {
            reason,
            attempts_left,
        };
        assert_eq!(
            PairAnswer::from(refused(RefusalReason::WrongCode, 2)),
            PairAnswer::WrongCode { attempts_left: 2 }
        );
        assert_eq!(
            PairAnswer::from(refused(RefusalReason::WrongCode, 0)),
            PairAnswer::CodeSpent
        );
        assert_eq!(
            PairAnswer::from(refused(RefusalReason::CodeExpired, 0)),
            PairAnswer::CodeExpired
        );
        assert_eq!(
            PairAnswer::from(refused(RefusalReason::NoCode, 0)),
            PairAnswer::CodeNotValid
        );
    }

    #[test]
    fn an_unreadable_file_is_not_a_lost_connection() {
        let answer = SendAnswer::from_error("job.gcode", FileSendError::Unreadable);
        assert_eq!(
            answer,
            SendAnswer::Unreadable {
                name: "job.gcode".to_owned()
            }
        );
        let json = serde_json::to_value(answer).unwrap();
        assert_eq!(json["kind"], "unreadable");
    }

    #[test]
    fn an_unmapped_error_shows_the_fixed_text_not_the_rust_text() {
        let error = LinkError::from(ClientError::Protocol("secret detail".to_owned()));
        assert_eq!(
            error,
            LinkError::Other {
                message: "Connector error".to_owned()
            }
        );
    }

    #[test]
    fn every_enumerated_failure_reaches_its_own_variant() {
        use curvyo_connector_io::spki::SpkiHash;
        let key = SpkiHash::of_spki_der(b"a");
        let cases = [
            (ClientError::BadAddress("x y".to_owned()), "badAddress"),
            (ClientError::Unreachable("h:1".to_owned()), "unreachable"),
            (ClientError::TimedOut, "timedOut"),
            (
                ClientError::KeyChanged {
                    stored: key,
                    presented: key,
                },
                "keyChanged",
            ),
            (ClientError::NoLongerPaired, "noLongerPaired"),
            (ClientError::InMaintenance, "inMaintenance"),
            (
                ClientError::ProtocolMismatch { connector: 3 },
                "protocolMismatch",
            ),
            (ClientError::NoMachinePicked, "noMachinePicked"),
            (ClientError::MachineRemoved, "machineRemoved"),
            (
                ClientError::Protocol("UnknownMachine".to_owned()),
                "machineRemoved",
            ),
            (ClientError::Closed("x".to_owned()), "other"),
            (ClientError::Tls("x".to_owned()), "other"),
            (ClientError::Io("x".to_owned()), "other"),
        ];
        for (error, kind) in cases {
            let json = serde_json::to_value(LinkError::from(error)).unwrap();
            assert_eq!(json["kind"], kind);
        }
    }

    #[test]
    fn a_changed_key_carries_both_fingerprints() {
        let stored = SpkiHash::of_spki_der(b"a");
        let presented = SpkiHash::of_spki_der(b"b");
        let error = LinkError::from(ClientError::KeyChanged { stored, presented });
        assert_eq!(
            error,
            LinkError::KeyChanged {
                stored: stored.fingerprint(),
                presented: presented.fingerprint()
            }
        );
    }

    #[test]
    fn the_wire_shape_is_tagged_camel_case() {
        let json = serde_json::to_value(PairAnswer::WrongCode { attempts_left: 2 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "wrongCode", "attemptsLeft": 2})
        );
    }

    #[test]
    fn command_errors_map_to_their_answers() {
        assert_eq!(
            CommandAnswer::from_error(ClientError::Protocol("WrongState".to_owned())),
            CommandAnswer::WrongState
        );
        assert_eq!(
            CommandAnswer::from_error(ClientError::Protocol("UnknownJob".to_owned())),
            CommandAnswer::UnknownJob
        );
        // A member's Home under the owner rule (`specs/0128`): "This app is a member".
        assert_eq!(
            CommandAnswer::from_error(ClientError::Protocol("OwnerRequired".to_owned())),
            CommandAnswer::Failed {
                error: LinkError::MemberOnly
            }
        );
        assert!(matches!(
            CommandAnswer::from_error(ClientError::TimedOut),
            CommandAnswer::Failed {
                error: LinkError::TimedOut
            }
        ));
    }
}
