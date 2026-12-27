//! What add-ons look like on the socket (ADR gy9m R8; criteria 43, 52): the entries of `Addons`
//! and the pause cause in `Status`.

use serde::{Deserialize, Serialize};

/// The kind spelling of an air pump.
pub const KIND_AIR_PUMP: &str = "air-pump";

/// One configured add-on as `Addons` announces it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonEntry {
    /// The id the markers name.
    pub id: String,
    /// The kind (`air-pump` or `switch`).
    pub kind: String,
    /// Percent steps; `false`: on/off.
    pub flow: bool,
    /// Whether its hook is installed, safe and its last call did not fail.
    pub usable: bool,
    /// Why not: `missing`, `not-root-owned`, `writable`, `not-executable`, or the last failed
    /// call's `exit <n>` / `timed out`; left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// What the connector last set the add-on to, 0 to 100 (`SetOutput`, S2-C12); left out when
    /// unknown, for example before the first call (an older reader ignores it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u8>,
}

/// What the connector last set a pin output to (`Addons.pins`, S2b-C13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinValue {
    /// The logical output's number in the machine config.
    pub output: u16,
    /// 0 to 100 (0 or 100 for a digital pin).
    pub value: u8,
}

/// Why a job paused for an add-on, in `Status` (only for connections that asked for add-ons).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonFailure {
    /// The add-on.
    pub id: String,
    /// `exit <n>` or `timed out`.
    pub cause: String,
}

/// `message` with `failure` as its pause cause when it is a `Status`; any other message as it is.
#[must_use]
pub fn with_failure(
    message: crate::message::Message,
    failure: Option<AddonFailure>,
) -> crate::message::Message {
    match message {
        crate::message::Message::Status {
            state,
            job,
            position,
            alarm,
            detail,
            pause_pending,
            requested_by,
            job_name,
            sent_by,
            homed,
            machine_position,
            work_offset,
            frame_id,
            target,
            tool_change,
            hook_armed,
            change,
            stopped_at,
            exit_after_job,
            stopped_by,
            wait,
            ..
        } => crate::message::Message::Status {
            state,
            job,
            position,
            alarm,
            detail,
            pause_pending,
            requested_by,
            job_name,
            sent_by,
            homed,
            machine_position,
            work_offset,
            frame_id,
            target,
            tool_change,
            addon_failure: failure,
            hook_armed,
            change,
            stopped_at,
            exit_after_job,
            stopped_by,
            wait,
        },
        other => other,
    }
}
