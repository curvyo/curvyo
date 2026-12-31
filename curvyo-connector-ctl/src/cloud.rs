//! `enrol` and `cloud`, and the Cloud and Owner rows of `status` (`specs/yccg-cloud` criteria
//! 67, 77, 87, 89; ux-notes 22.12): the connector's enrolment in a machine room of the cloud,
//! printed line by line while it waits for a device, and the link's state.

use std::io::Write;
use std::time::{Duration, Instant};

use curvyo_connector_core::cloud::{CloudState, EnrolFailure};
use curvyo_connector_core::{ErrorCode, Message};
use curvyo_connector_io::client::{ClientError, Connection};
use curvyo_connector_io::cloud::{NOT_ENCRYPTED_TEXT, check_encrypted, normalize_server_address};
use curvyo_connector_io::frames::Frame;

use crate::connect::{self, refusal};
use crate::context::Context;
use crate::error::CtlError;
use crate::texts::labelled;

/// How long `enrol` waits for its last answer: the code's 5 minutes, then the first admission.
const ENROL_ANSWER: Duration = Duration::from_mins(6);
/// How long `GetCloud` may take.
const CLOUD_ANSWER: Duration = Duration::from_secs(5);

/// The cloud's host as the texts name it: the address without its scheme and last slash.
#[must_use]
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.trim_end_matches('/')
}

/// "2026-12-23 09:14 UTC" from an RFC 3339 UTC time; the text as it came otherwise.
fn minute(since: &str) -> String {
    match (since.get(..10), since.get(11..16)) {
        (Some(day), Some(time)) if since.ends_with('Z') => format!("{day} {time} UTC"),
        _ => since.to_owned(),
    }
}

/// The Cloud row's value for a state; `None` when the connector is in no cloud.
#[must_use]
pub fn cloud_row(state: CloudState, url: &str, since: Option<&str>) -> Option<String> {
    let host = host(url);
    Some(match state {
        CloudState::None => return None,
        CloudState::Linked => match since {
            Some(since) => format!("{host}, online since {}", minute(since)),
            None => format!("{host}, online"),
        },
        CloudState::Connecting => format!("{host}, link lost, trying again"),
        CloudState::OwnerDisabled => format!("{host}, owner disabled"),
        CloudState::Deleted => format!("{host}, room deleted: local network only"),
        CloudState::Removed => format!("{host}, removed from its room: local network only"),
        CloudState::CloudTooOld => {
            format!("{host} must be updated for machines: local network only")
        }
        CloudState::NotEncrypted => format!("{host} is not encrypted: local network only"),
        CloudState::RotationPending => {
            format!("{host}, online; the new cloud key waits for an owner's Curvyo app")
        }
        CloudState::Certificate => format!("{host}, certificate not trusted, trying again"),
        CloudState::LoginRequired => format!("{host}, waits for an owner to link the room"),
    })
}

/// The Cloud and Owner rows of a `Cloud` answer (none for a connector in no cloud).
#[must_use]
pub fn rows(answer: &Message) -> Vec<(&'static str, String)> {
    let Message::Cloud {
        url: Some(url),
        owner,
        state,
        since,
        ..
    } = answer
    else {
        return Vec::new();
    };
    let Some(cloud) = cloud_row(*state, url, since.as_deref()) else {
        return Vec::new();
    };
    let mut rows = vec![("Cloud", cloud)];
    if let Some(owner) = owner.as_ref().filter(|o| !o.is_empty()) {
        rows.push(("Owner", owner.clone()));
    }
    rows
}

/// Asks for the link's state; `None` from a connector that does not know `GetCloud`.
pub fn ask(connection: &mut Connection) -> Option<Message> {
    match connection.request(&Message::GetCloud, Instant::now() + CLOUD_ANSWER) {
        Ok(answer @ Message::Cloud { .. }) => Some(answer),
        _ => None,
    }
}

/// `cloud [<connector>]`: the link's address, room, state and owner.
///
/// # Errors
/// The connection's failure in words; "connector too old" when it knows no cloud.
pub fn cloud(ctx: &mut Context, name: Option<&str>) -> Result<String, CtlError> {
    let mut owner = connect::owner(ctx, name)?;
    let who = owner.entry.name.clone();
    let Some(answer) = ask(&mut owner.connection) else {
        return Err(refusal(
            ErrorCode::UnknownType,
            &who,
            &owner.connection.greeting.version,
        ));
    };
    let mut rows = rows(&answer);
    if rows.is_empty() {
        return Ok(format!("{who} is in no cloud\n"));
    }
    if let Message::Cloud {
        room_short: Some(room),
        ..
    } = &answer
    {
        rows.insert(1, ("Room", room.clone()));
    }
    Ok(labelled(&rows))
}

/// What `enrol` was told so far, for the failure texts.
struct Seen {
    who: String,
    host: String,
    device: Option<String>,
}

/// The text and exit of an `EnrolFailed`.
fn failure(
    reason: EnrolFailure,
    busy: &[String],
    seen: &Seen,
    cloud: Option<&Message>,
) -> CtlError {
    let Seen { who, host, device } = seen;
    match reason {
        EnrolFailure::Expired => CtlError::refused("The code expired. Nothing was enrolled."),
        EnrolFailure::WrongCode => {
            CtlError::refused("Too many wrong tries. The code no longer works.")
        }
        EnrolFailure::Mismatch => CtlError::refused(format!(
            "Words differ on {}. Nothing was enrolled.",
            device.as_deref().unwrap_or("the device")
        )),
        EnrolFailure::Unreachable | EnrolFailure::Cancelled => CtlError::refused(format!(
            "Lost the connection to {host}. Nothing was enrolled."
        )),
        EnrolFailure::JobRunning if busy.is_empty() => {
            CtlError::refused(format!("{who} refused: a job is running"))
        }
        EnrolFailure::JobRunning => CtlError::refused(format!(
            "{who} refused: a job is running on {}",
            busy.join(", ")
        )),
        EnrolFailure::NotEncrypted => CtlError::usage(NOT_ENCRYPTED_TEXT),
        EnrolFailure::CloudTooOld => CtlError::refused(format!(
            "{host} must be updated for machines. Nothing was enrolled."
        )),
        EnrolFailure::AlreadyEnrolled => {
            let (at, owner) = match cloud {
                Some(Message::Cloud { url, owner, .. }) => (
                    url.as_deref()
                        .map_or_else(|| host.clone(), |u| self::host(u).to_owned()),
                    owner.clone().filter(|o| !o.is_empty()),
                ),
                _ => (host.clone(), None),
            };
            let owner = owner.map(|o| format!(", owner {o}")).unwrap_or_default();
            CtlError::usage(format!(
                "{who} is enrolled in {at}{owner}. Enrol with --replace to move it; that binding ends."
            ))
        }
    }
}

/// `enrol [<connector>] --cloud <url> [--replace]`: prints each step as it comes (the code must
/// be read while the command waits).
///
/// # Errors
/// A plain address (exit 2) before anything is sent, every refusal in 22.12's words.
pub fn enrol(
    ctx: &mut Context,
    name: Option<&str>,
    url: &str,
    replace: bool,
    out: &mut dyn Write,
) -> Result<(), CtlError> {
    let url = normalize_server_address(url)
        .ok_or_else(|| CtlError::usage(format!("{url} is not a cloud address")))?;
    check_encrypted(&url).map_err(|_| CtlError::usage(NOT_ENCRYPTED_TEXT))?;
    let mut owner = connect::owner(ctx, name)?;
    let mut seen = Seen {
        who: owner.entry.name.clone(),
        host: host(&url).to_owned(),
        device: None,
    };
    let _ = writeln!(out, "Enrolling {} in {}", seen.who, seen.host);
    let _ = out.flush();
    owner
        .connection
        .send(&Message::Enrol {
            url: url.clone(),
            replace,
        })
        .map_err(|e| CtlError::refused(format!("{}: {e}", seen.who)))?;
    let until = Instant::now() + ENROL_ANSWER;
    loop {
        let message = match owner.connection.recv(until) {
            Ok(Frame::Core(message)) => message,
            Ok(Frame::Io(_)) => continue,
            Err(ClientError::TimedOut) => {
                return Err(CtlError::refused(format!("no answer from {}", seen.who)));
            }
            Err(e) => return Err(CtlError::refused(format!("{}: {e}", seen.who))),
        };
        match message {
            Message::Rotated {
                token,
                spki_sha256,
                unpaired,
                ..
            } => {
                let text = crate::rotate::keep(&mut owner, ctx, token, &spki_sha256, &unpaired)?;
                let _ = write!(out, "{text}");
            }
            Message::EnrolCode { code, .. } => {
                let _ = writeln!(out, "Code:        {}, valid for 5 minutes", code.expose());
                let _ = writeln!(out, "Waiting for one of your devices to enter the code");
            }
            Message::EnrolCheck {
                words,
                app_fingerprint,
                app_name,
            } => {
                let device = app_name.unwrap_or_else(|| app_fingerprint.clone());
                let _ = writeln!(out, "Device:      {device}");
                let _ = writeln!(out, "Its key:     {app_fingerprint}");
                let _ = writeln!(out, "Check words: {}", words.join(" "));
                let _ = writeln!(out, "Waiting for Pair on {device}");
                seen.device = Some(device);
            }
            Message::Enrolled { owner: named, .. } => {
                let _ = if named.is_empty() {
                    writeln!(out, "Enrolled in {}", seen.host)
                } else {
                    writeln!(out, "Enrolled in {}, owner {named}", seen.host)
                };
                return Ok(());
            }
            Message::EnrolFailed { reason, busy } => {
                let cloud = (reason == EnrolFailure::AlreadyEnrolled)
                    .then(|| ask(&mut owner.connection))
                    .flatten();
                return Err(failure(reason, &busy, &seen, cloud.as_ref()));
            }
            Message::Error { code, .. } => {
                return Err(refusal(code, &seen.who, &owner.connection.greeting.version));
            }
            _ => continue,
        }
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloud_row_names_the_host_and_the_state_in_22_12s_words() {
        let url = "wss://cloud.example.org/";
        assert_eq!(
            cloud_row(CloudState::Linked, url, Some("2026-12-23T09:14:00Z")).unwrap(),
            "cloud.example.org, online since 2026-12-23 09:14 UTC"
        );
        assert_eq!(
            cloud_row(CloudState::Connecting, url, None).unwrap(),
            "cloud.example.org, link lost, trying again"
        );
        assert_eq!(
            cloud_row(CloudState::OwnerDisabled, url, None).unwrap(),
            "cloud.example.org, owner disabled"
        );
        assert_eq!(
            cloud_row(CloudState::Deleted, url, None).unwrap(),
            "cloud.example.org, room deleted: local network only"
        );
        assert_eq!(
            cloud_row(CloudState::CloudTooOld, url, None).unwrap(),
            "cloud.example.org must be updated for machines: local network only"
        );
        assert!(cloud_row(CloudState::None, url, None).is_none());
    }

    #[test]
    fn the_owner_row_is_absent_without_a_name_and_a_connector_in_no_cloud_has_no_rows() {
        let named = Message::Cloud {
            url: Some("wss://cloud.example.org".into()),
            room_short: Some("c0c0c0c0".into()),
            owner: Some("Marc Luehr".into()),
            state: CloudState::OwnerDisabled,
            since: None,
        };
        assert_eq!(
            rows(&named),
            vec![
                ("Cloud", "cloud.example.org, owner disabled".to_owned()),
                ("Owner", "Marc Luehr".to_owned())
            ]
        );
        let unnamed = Message::Cloud {
            url: Some("wss://cloud.example.org".into()),
            room_short: None,
            owner: Some(String::new()),
            state: CloudState::Connecting,
            since: None,
        };
        assert_eq!(rows(&unnamed).len(), 1);
        let none = Message::Cloud {
            url: None,
            room_short: None,
            owner: None,
            state: CloudState::None,
            since: None,
        };
        assert_eq!(rows(&none), Vec::new());
    }

    #[test]
    fn every_enrol_failure_has_its_22_12_text() {
        let seen = Seen {
            who: "Laser PC".into(),
            host: "cloud.example.org".into(),
            device: Some("Marc's laptop".into()),
        };
        let text = |r| failure(r, &[], &seen, None).to_string();
        assert_eq!(
            text(EnrolFailure::Expired),
            "The code expired. Nothing was enrolled."
        );
        assert_eq!(
            text(EnrolFailure::WrongCode),
            "Too many wrong tries. The code no longer works."
        );
        assert_eq!(
            text(EnrolFailure::Mismatch),
            "Words differ on Marc's laptop. Nothing was enrolled."
        );
        assert_eq!(
            text(EnrolFailure::Unreachable),
            "Lost the connection to cloud.example.org. Nothing was enrolled."
        );
        assert_eq!(
            text(EnrolFailure::JobRunning),
            "Laser PC refused: a job is running"
        );
        let busy = ["Laser".to_owned(), "Router".to_owned()];
        assert_eq!(
            failure(EnrolFailure::JobRunning, &busy, &seen, None).to_string(),
            "Laser PC refused: a job is running on Laser, Router"
        );
        let cloud = Message::Cloud {
            url: Some("wss://cloud.example.org".into()),
            room_short: None,
            owner: Some("Marc Luehr".into()),
            state: CloudState::Linked,
            since: None,
        };
        let already = failure(EnrolFailure::AlreadyEnrolled, &[], &seen, Some(&cloud));
        assert_eq!(already.exit_code(), 2);
        assert_eq!(
            already.to_string(),
            "Laser PC is enrolled in cloud.example.org, owner Marc Luehr. Enrol with --replace to \
             move it; that binding ends."
        );
        assert_eq!(
            failure(EnrolFailure::NotEncrypted, &[], &seen, None).exit_code(),
            2
        );
    }
}
