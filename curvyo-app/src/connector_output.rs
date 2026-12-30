//! How the app switches a hook or pin output of its connector by hand (`specs/bkdk-canonical-machine-interface`
//! S2-C12, S2b-C14): one `SetOutput` over a fresh connection, the refusal read. The switched value follows on
//! the watcher's `Addons`.

use curvyo_connector_core::ErrorCode;
use curvyo_connector_io::client::DEFAULT_PORT;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::connector_link::LinkError;
use crate::device_keys::OpenStore;

/// How the switch ended, in the words the Outputs group shows after "Not switched: ".
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum SwitchAnswer {
    /// Sent; the connector refused nothing.
    Sent,
    /// The connector refused it, with its words.
    Refused { message: String },
    /// The connection failed.
    Failed { error: LinkError },
}

/// The connector's refusal as the words the group shows: its own sentence when it gives one (a
/// `Busy` that says "The controller is still taking the job's lines", S2b-C11), and for a `Busy`
/// without one, "the machine is busy" (a call in flight, a job that started, S2b-C14).
fn words(code: ErrorCode, message: String) -> String {
    match code {
        ErrorCode::Busy if message.is_empty() => "the machine is busy".to_owned(),
        ErrorCode::OwnerRequired => "This app is a member".to_owned(),
        _ if message.is_empty() => format!("{code:?}"),
        _ => message,
    }
}

/// Switches output `output` of the connector at `address` to `value`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_set_output(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    output: u16,
    value: u8,
) -> SwitchAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return SwitchAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((mut connection, _status)) => match connection.set_output_call(output, value) {
            Ok(Some((code, message))) => SwitchAnswer::Refused {
                message: words(code, message),
            },
            Ok(None) => SwitchAnswer::Sent,
            Err(e) => SwitchAnswer::Failed { error: e.into() },
        },
        Err(e) => SwitchAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S2-C12, S2b-C14: a busy connector without words reads as "the machine is busy", a member as the role,
    /// any other refusal in the connector's own words.
    #[test]
    fn s2_c12_a_refusal_reads_in_the_groups_words() {
        assert_eq!(words(ErrorCode::Busy, String::new()), "the machine is busy");
        assert_eq!(
            words(
                ErrorCode::Busy,
                "The controller is still taking the job's lines".to_owned()
            ),
            "The controller is still taking the job's lines"
        );
        assert_eq!(
            words(ErrorCode::OwnerRequired, String::new()),
            "This app is a member"
        );
        assert_eq!(
            words(
                ErrorCode::InvalidConfig,
                "output 9 is not mapped".to_owned()
            ),
            "output 9 is not mapped"
        );
    }
}
