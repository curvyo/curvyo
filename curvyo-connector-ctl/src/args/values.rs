//! The values of the options that need a check of their own.

use super::line::Line;
use super::usage;
use crate::error::CtlError;

/// The default of `--last`.
const DEFAULT_LAST: u32 = 20;

/// `--fingerprint`: 32 hex characters, either case, spaces or hyphens between; no prefix.
///
/// # Errors
/// A usage error for any other text.
pub fn fingerprint(text: &str) -> Result<[u8; 16], CtlError> {
    let hex: String = text.chars().filter(|c| *c != '-' && *c != ' ').collect();
    let bad = || usage("apply-config", "--fingerprint needs 32 hex characters");
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let mut out = [0; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
    }
    Ok(out)
}

pub(super) fn last(command: &'static str, line: &Line) -> Result<u32, CtlError> {
    match line.value("--last") {
        None => Ok(DEFAULT_LAST),
        Some(text) => text
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .ok_or_else(|| usage(command, "--last needs a whole number from 1 to 1000")),
    }
}

/// `--accel <x>,<y>`: two whole numbers of mm/s², 10 to 50000.
pub(super) fn accel(text: &str) -> Result<(u32, u32), CtlError> {
    let bad = || {
        usage(
            "analyse",
            "--accel needs <x>,<y> in mm/s2, 10 to 50000 each",
        )
    };
    let (x, y) = text.split_once(',').ok_or_else(bad)?;
    let take = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (10..=50_000).contains(n))
    };
    Ok((take(x).ok_or_else(bad)?, take(y).ok_or_else(bad)?))
}
