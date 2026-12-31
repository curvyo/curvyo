//! `curvyoctl goto`: type X, Y and Z as work coordinates and send the head there (`specs/kf5v`
//! GP7), through the legs of the app's Go to position.

use curvyo_connector_core::{FALLBACK_FEED, Here, Millimetres, position_legs, travel_and_homing};

use crate::connect::{self, Owner};
use crate::context::Context;
use crate::error::CtlError;
use crate::help::usage_of;
use crate::points::{run_path, settings, status};

fn usage(text: impl Into<String>) -> CtlError {
    CtlError::Usage {
        text: text.into(),
        usage: usage_of("goto"),
    }
}

/// The typed work coordinates of a `goto` line: at least one axis, each a finite number in mm.
///
/// # Errors
/// A usage error (exit 2) naming the fault.
pub fn parse(
    positionals: &[String],
    xyz: &[Option<String>; 3],
) -> Result<[Option<Millimetres>; 3], CtlError> {
    if let Some(extra) = positionals.first() {
        return Err(usage(format!("unexpected argument {extra}")));
    }
    if xyz.iter().all(Option::is_none) {
        return Err(usage("goto needs --x, --y or --z"));
    }
    let one = |name: &str, text: &Option<String>| {
        text.as_deref()
            .map(|t| {
                t.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(Millimetres)
                    .ok_or_else(|| usage(format!("{name} needs a number in mm")))
            })
            .transpose()
    };
    Ok([
        one("--x", &xyz[0])?,
        one("--y", &xyz[1])?,
        one("--z", &xyz[2])?,
    ])
}

fn go(owner: &mut Owner, typed: [Option<Millimetres>; 3]) -> Result<(), CtlError> {
    let who = owner.entry.name.clone();
    let table = settings(owner)?;
    let message = status(owner)?;
    let (travel, homing_on) = travel_and_homing(&table);
    let here = Here::of_status(&message, homing_on, travel)
        .ok_or_else(|| CtlError::refused("no status from the controller"))?;
    let legs = position_legs(typed, &here, FALLBACK_FEED)
        .map_err(|e| CtlError::refused(format!("{who}: {e}")))?;
    if legs.is_empty() {
        return Ok(());
    }
    run_path(owner, legs)
}

/// `goto`: sends the legs and prints nothing when the head arrived.
///
/// # Errors
/// The refusal or the failure in words.
pub fn goto(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    typed: [Option<Millimetres>; 3],
) -> Result<(String, Option<CtlError>), CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    go(&mut owner, typed)?;
    Ok((String::new(), None))
}
