//! The events a hook is called with and the environment that carries them (ADR gy9m decision 1,
//! R3; criterion 48): every value an enum or an integer the connector formatted itself.

use super::config::AddonConfig;
use crate::machine_id::MachineId;

/// The hook contract's version, `CURVYO_HOOK_PROTOCOL`.
pub const HOOK_PROTOCOL: u32 = 1;
/// The `PATH` a hook gets.
pub const HOOK_PATH: &str = "/usr/bin:/bin";

/// How a job ended, for the `end` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndResult {
    /// The job completed.
    Done,
    /// It was stopped (also the `end` every add-on gets at the connector's start).
    Stopped,
    /// It failed (an alarm, a lost controller).
    Failed,
}

impl EndResult {
    /// The value of `CURVYO_VALUE`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}

/// One call of a hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    /// Before the job's first line.
    Start,
    /// A flow value 0 to 100, at an operation boundary.
    Set(u8),
    /// After the job ended.
    End(EndResult),
}

impl HookEvent {
    /// The value of `CURVYO_EVENT`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Set(_) => "set",
            Self::End(_) => "end",
        }
    }
}

/// The whole environment of a call of the hook of `addon` on `machine` for `event`, in a fixed order; nothing else
/// is passed (the connector clears the rest).
#[must_use]
pub fn environment(
    event: HookEvent,
    addon: &AddonConfig,
    machine: MachineId,
) -> Vec<(&'static str, String)> {
    let mut env = vec![
        ("PATH", HOOK_PATH.to_owned()),
        ("CURVYO_HOOK_PROTOCOL", HOOK_PROTOCOL.to_string()),
        ("CURVYO_EVENT", event.name().to_owned()),
        ("CURVYO_ADDON", addon.id.clone()),
        ("CURVYO_MACHINE", machine.to_string()),
    ];
    match event {
        HookEvent::Start => {}
        HookEvent::Set(value) => {
            // A switch takes 0 or 100 only (ADR 57jb decision 4): any level above 0 is 100.
            let value = if addon.flow {
                value.min(100)
            } else if value > 0 {
                100
            } else {
                0
            };
            env.push(("CURVYO_VALUE", value.to_string()));
        }
        HookEvent::End(result) => env.push(("CURVYO_VALUE", result.as_str().to_owned())),
    }
    let args: Vec<String> = addon.args.iter().map(u64::to_string).collect();
    env.push(("CURVYO_ARGS", args.join(" ")));
    env
}
