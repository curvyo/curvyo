//! `rotate --confirm <name>` (`specs/yccg-cloud` criteria 80 and 89): a new key and new tokens
//! for a connector; this computer keeps its pairing under the new key.

use std::fmt::Write as _;

use curvyo_connector_core::{Message, Role};

use crate::connect::{self, Owner, refusal, request};
use crate::context::Context;
use crate::error::CtlError;
use crate::known::Known;
use crate::secrets;
use crate::texts::usage_of;
use curvyo_connector_io::spki::SpkiHash;
use curvyo_connector_io::token::Token;

/// `rotate`.
///
/// # Errors
/// A usage error for a name that does not match, or the failure in words.
pub fn rotate(
    ctx: &mut Context,
    connector: Option<&str>,
    confirm: &str,
) -> Result<String, CtlError> {
    let entry = connect::resolve(ctx, connector)?;
    if confirm != entry.name {
        return Err(CtlError::Usage {
            text: format!("--confirm {confirm} does not match {}", entry.name),
            usage: usage_of("rotate"),
        });
    }
    let mut owner = connect::owner(ctx, Some(&entry.name))?;
    let who = owner.entry.name.clone();
    match request(&mut owner.connection, &Message::Rotate, &who)? {
        Message::Rotated {
            token,
            spki_sha256,
            unpaired,
            ..
        } => keep(&mut owner, ctx, token, &spki_sha256, &unpaired),
        Message::Error { code, .. } => Err(refusal(code, &who, &owner.connection.greeting.version)),
        other => Err(CtlError::refused(format!("{who} refused: {other:?}"))),
    }
}

/// Keeps a `Rotated` answer: the new token and pin replace this computer's, and the text names
/// the new key and every client that must pair again (also for `enrol --replace`).
///
/// # Errors
/// A missing token or key hash, or the store's failure.
pub fn keep(
    owner: &mut Owner,
    ctx: &mut Context,
    token: Option<curvyo_connector_core::Secret>,
    spki_sha256: &str,
    unpaired: &[curvyo_connector_core::Unpaired],
) -> Result<String, CtlError> {
    let who = owner.entry.name.clone();
    let spki = SpkiHash::from_hex(spki_sha256)
        .ok_or_else(|| CtlError::refused(format!("{who} sent no valid key hash")))?;
    let token = token
        .and_then(|t| Token::from_hex(t.expose()))
        .ok_or_else(|| CtlError::refused(format!("{who} sent no new token")))?;
    if let Ok(old) = owner.entry.spki() {
        secrets::remove(ctx.store()?, &old)?;
    }
    secrets::put(ctx.store()?, &spki, &token)?;
    ctx.known().put(Known {
        spki_sha256: spki.to_hex(),
        ..owner.entry.clone()
    })?;
    let mut text = format!(
        "Rotated {who}: new key fingerprint {}\n",
        spki.fingerprint()
    );
    for client in unpaired {
        let role = match client.role {
            Role::Owner => "owner",
            Role::Member => "member",
        };
        let _ = writeln!(text, "Must pair again: {} ({role})", client.name);
    }
    Ok(text)
}
