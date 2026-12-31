//! `fixed on|off`: sets or lifts the fixed-machine mark of a connector (`specs/crx6` slice 2, ADR
//! crx6 C13).

use curvyo_connector_core::{ErrorCode, Message};

use crate::connect;
use crate::context::Context;
use crate::error::CtlError;

/// `fixed on` or `fixed off`.
///
/// # Errors
/// The refusal in words: not an owner, not on the connector's host, a job in hand.
pub fn fixed(
    ctx: &mut Context,
    connector: Option<&str>,
    machine: Option<&str>,
    on: bool,
) -> Result<String, CtlError> {
    let mut owner = connect::machine_owner(ctx, connector, machine)?;
    let who = owner.entry.name.clone();
    let id = owner.connection.machine();
    let subject = if owner.has_several() {
        format!("{} on {who}", owner.machine_name())
    } else {
        who.clone()
    };
    let Message::Config { mut config } =
        connect::call(&mut owner.connection, &Message::GetConfig, &who)?
    else {
        return Err(CtlError::refused(format!("{who} gave no configuration")));
    };
    let Some(machine) = config.machines.iter_mut().find(|m| m.id == id) else {
        return Err(CtlError::refused(format!("{who} has no such machine")));
    };
    if machine.fixed == on {
        let state = if on { "fixed" } else { "not fixed" };
        return Ok(format!("{subject} is {state} already.\n"));
    }
    machine.fixed = on;
    let message = Message::ApplyConfig {
        config,
        client_name: ctx.client_name(),
    };
    match connect::request(&mut owner.connection, &message, &who)? {
        Message::ConfigApplied { .. } => Ok(if on {
            format!("{subject} is fixed to this machine.\n")
        } else {
            format!("{subject} is no longer fixed.\n")
        }),
        Message::Error {
            code:
                ErrorCode::WrongState
                | ErrorCode::InvalidConfig
                | ErrorCode::UnlockLocalOnly
                | ErrorCode::LockedAtConnector,
            message,
        } => Err(CtlError::refused(format!("{who}: {message}"))),
        Message::Error { code, .. } => Err(crate::connect::refusal(
            code,
            &who,
            &owner.connection.greeting.version,
        )),
        other => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
    }
}
