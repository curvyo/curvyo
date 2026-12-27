//! What the Duet's answers say (`specs/bkdk` S3j-C11, C12, ADR fmbs): the words of a failed
//! exchange, and the JSON of `rr_connect`, `rr_upload` and `rr_model`.
//!
//! **Unverified against a board:** the shapes are those the virtual Duet gives from the wiki's
//! "Object model" page (`state.status`, `job.filePosition`, `job.lastFileName`,
//! `job.lastFileAborted`, `job.lastFileCancelled`, `move.axes[].{homed,min,max}`).

use curvyo_connector_core::{Millimetres, TravelBox};
use serde_json::Value;

use super::http::Response;

/// Why an exchange failed, in the words the operator reads after "Not started:" or "Failed at
/// line n:".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fail {
    /// Not a `Content-Length` HTTP answer, or not the JSON asked for.
    Unreadable,
    /// `rr_connect` answered `err 1`.
    Password,
    /// `rr_connect` answered `err 2`.
    Sessions,
    /// A request stayed unanswered.
    Timeout,
    /// The session ended twice in a row (`401`).
    Session,
    /// The board closed the connection with a request in flight.
    Closed,
}

impl Fail {
    /// The words.
    pub(super) fn words(self) -> &'static str {
        match self {
            Self::Unreadable => "The Duet answered in a form Curvyo does not read",
            Self::Password => "The Duet asks for a password",
            Self::Sessions => "The Duet has no free session",
            Self::Timeout => "The Duet did not answer",
            Self::Session => "The Duet ended the session",
            Self::Closed => "The Duet closed the connection",
        }
    }
}

fn json(response: &Response) -> Result<Value, Fail> {
    if response.code != 200 {
        return Err(Fail::Unreadable);
    }
    serde_json::from_slice(&response.body).map_err(|_| Fail::Unreadable)
}

/// The session key of an `rr_connect` answer (`None` on a board that has none).
pub(super) fn connect(response: &Response) -> Result<Option<String>, Fail> {
    let value = json(response)?;
    match value.get("err").and_then(Value::as_i64) {
        Some(0) => Ok(value.get("sessionKey").map(|k| match k {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })),
        Some(1) => Err(Fail::Password),
        Some(2) => Err(Fail::Sessions),
        _ => Err(Fail::Unreadable),
    }
}

/// Whether `rr_upload` took the file.
pub(super) fn upload_took(response: &Response) -> bool {
    json(response).is_ok_and(|v| v.get("err").and_then(Value::as_i64) == Some(0))
}

/// The words of a refused upload with what the board answered: its `err` number, else the HTTP
/// status (ADR fmbs C29; the board's own words are not documented).
pub(super) fn upload_refusal(response: &Response) -> String {
    match json(response)
        .ok()
        .and_then(|v| v.get("err").and_then(Value::as_i64))
    {
        Some(err) => format!("The upload was refused (err {err})"),
        None => format!("The upload was refused (HTTP {})", response.code),
    }
}

fn result(response: &Response) -> Result<Value, Fail> {
    json(response)?
        .get("result")
        .cloned()
        .ok_or(Fail::Unreadable)
}

/// `state.status`.
pub(super) fn status(response: &Response) -> Result<String, Fail> {
    match result(response)? {
        Value::String(word) => Ok(word),
        _ => Err(Fail::Unreadable),
    }
}

/// `job`, as far as the run reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct JobFacts {
    /// The reader's byte in the file.
    pub(super) file_position: usize,
    /// The last file that ran.
    pub(super) last_name: Option<String>,
    /// The last file was aborted.
    pub(super) aborted: bool,
    /// The last file was cancelled.
    pub(super) cancelled: bool,
}

/// `job`.
pub(super) fn job(response: &Response) -> Result<JobFacts, Fail> {
    let value = result(response)?;
    let flag = |name: &str| value.get(name).and_then(Value::as_bool).unwrap_or(false);
    Ok(JobFacts {
        file_position: value
            .get("filePosition")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0),
        last_name: value
            .get("lastFileName")
            .and_then(Value::as_str)
            .map(str::to_owned),
        aborted: flag("lastFileAborted"),
        cancelled: flag("lastFileCancelled"),
    })
}

/// What `move.axes` says: whether X, Y and Z are homed, and the box the limits give.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Axes {
    /// All three axes are homed.
    pub(super) homed: bool,
    /// The X and Y limits and the Z top; `None` when the answer lacks one.
    pub(super) travel: Option<TravelBox>,
    /// The machine position and the user (work) position of X, Y and Z.
    pub(super) position: Option<([Millimetres; 3], [Millimetres; 3])>,
}

/// `move.axes`.
pub(super) fn axes(response: &Response) -> Result<Axes, Fail> {
    let value = result(response)?;
    let list = value.as_array().ok_or(Fail::Unreadable)?;
    let find = |letter: &str| {
        list.iter()
            .find(|a| a.get("letter").and_then(Value::as_str) == Some(letter))
    };
    let (Some(x), Some(y), Some(z)) = (find("X"), find("Y"), find("Z")) else {
        return Err(Fail::Unreadable);
    };
    let limit = |a: &Value, key: &str| a.get(key).and_then(Value::as_f64).filter(|v| v.is_finite());
    let homed = [x, y, z]
        .iter()
        .all(|a| a.get("homed").and_then(Value::as_bool) == Some(true));
    let pair = |a: &Value| Some([limit(a, "min")?, limit(a, "max")?]);
    let travel = match (pair(x), pair(y)) {
        (Some([x0, x1]), Some([y0, y1])) => Some(TravelBox {
            min: [x0, y0],
            max: [x1, y1],
            z: pair(z),
        }),
        _ => None,
    };
    let triple = |key: &str| {
        let at = |a: &Value| limit(a, key);
        Some([
            Millimetres(at(x)?),
            Millimetres(at(y)?),
            Millimetres(at(z)?),
        ])
    };
    let position = triple("machinePosition").zip(triple("userPosition"));
    Ok(Axes {
        homed,
        travel,
        position,
    })
}

/// The first `Error:` line of a reply, its text after the word.
pub(super) fn error_in(reply: &[u8]) -> Option<String> {
    String::from_utf8_lossy(reply).lines().find_map(|line| {
        let line = line.trim();
        line.get(..6)
            .filter(|w| w.eq_ignore_ascii_case("error:"))
            .map(|_| line[6..].trim().chars().take(120).collect())
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn ok(body: &str) -> Response {
        Response {
            code: 200,
            close: false,
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn s3j_c11_connect_answers_are_read_by_their_err() {
        assert_eq!(
            connect(&ok(r#"{"err":0,"sessionKey":1000002}"#)),
            Ok(Some("1000002".into()))
        );
        assert_eq!(connect(&ok(r#"{"err":0}"#)), Ok(None));
        assert_eq!(connect(&ok(r#"{"err":1}"#)), Err(Fail::Password));
        assert_eq!(connect(&ok(r#"{"err":2}"#)), Err(Fail::Sessions));
        assert_eq!(connect(&ok("<html>")), Err(Fail::Unreadable));
    }

    #[test]
    fn s3j_c12_the_model_answers_are_read() {
        assert_eq!(
            status(&ok(r#"{"key":"state.status","result":"paused"}"#)),
            Ok("paused".into())
        );
        let facts = job(&ok(
            r#"{"result":{"filePosition":42,"lastFileName":"0:/gcodes/a.g","lastFileAborted":false,"lastFileCancelled":true}}"#,
        ))
        .unwrap();
        assert_eq!(
            facts,
            JobFacts {
                file_position: 42,
                last_name: Some("0:/gcodes/a.g".into()),
                aborted: false,
                cancelled: true,
            }
        );
        let axes = axes(&ok(
            r#"{"result":[{"letter":"X","homed":true,"min":0,"max":300,"machinePosition":1.5,"userPosition":1},{"letter":"Y","homed":true,"min":0,"max":200,"machinePosition":2,"userPosition":2},{"letter":"Z","homed":false,"min":0,"max":60,"machinePosition":3,"userPosition":3}]}"#,
        ))
        .unwrap();
        assert!(!axes.homed);
        assert_eq!(
            axes.position,
            Some((
                [Millimetres(1.5), Millimetres(2.0), Millimetres(3.0)],
                [Millimetres(1.0), Millimetres(2.0), Millimetres(3.0)]
            ))
        );
        assert_eq!(axes.travel.unwrap().z, Some([0.0, 60.0]));
    }

    #[test]
    fn s3j_c12_an_error_line_is_found_in_a_reply() {
        assert_eq!(error_in(b"ok\nError: G1 bad\n"), Some("G1 bad".into()));
        assert_eq!(error_in(b"M25 done\n"), None);
    }
}
