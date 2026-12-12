//! Machine add-ons driven by connector hooks (ADR gy9m, refined R1 to R8; `specs/qg91-machine-heads`
//! criteria 40, 45, 47 to 54, 57): the pure half shared by the connector and the editor.

mod config;
mod event;
mod failure;
mod marker;
mod wire;

pub use config::{
    AddonConfig, MAX_ADDONS, MAX_HOOK_ARG, MAX_HOOK_ARGS, check_addons, is_addon_id, is_hook_name,
};
pub use event::{EndResult, HOOK_PATH, HOOK_PROTOCOL, HookEvent, environment};
pub use failure::{FailureAction, HookCause, on_failure};
pub use marker::{MAX_MARKER_BYTES, MarkerRead, read_marker, values_before};
pub use wire::{AddonEntry, AddonFailure, KIND_AIR_PUMP, with_failure};
