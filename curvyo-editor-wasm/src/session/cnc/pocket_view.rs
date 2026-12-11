//! A Pocket's row text in the CNC view: its line 3 and its own numbers
//! (`specs/0161-cnc-output` criteria 136 to 139, 147, `ux-notes.md` 28.1, 28.2, 29.1).

use curvyo_cnc_core::{Clearing, number};
use serde_json::Value;

use super::view_text::plural;

/// A Pocket's line 3 (UX 28.2, 29.1): its clearing with its own number, then its Leave and
/// Offset when they are not 0; the step-down count reads "levels" (N59).
pub(super) fn pocket_line3(
    s: &curvyo_cnc_core::OperationSettings,
    diameter: &str,
    depth: &str,
    levels: u32,
) -> String {
    let p = &s.pocket;
    let clearing = match p.clearing {
        Clearing::Rings => format!(
            "{}, {} %",
            plural(levels, "level", "levels"),
            number(p.step_over.get())
        ),
        Clearing::Adaptive => format!("Adaptive {} %", number(p.engagement.get())),
        Clearing::Plunge if p.finish => format!("Plunge {} %, finish", number(p.spacing.get())),
        Clearing::Plunge => format!("Plunge {} %", number(p.spacing.get())),
    };
    let leave = if p.leave.get() > 0.0 {
        format!(", leave {} mm", number(p.leave.get()))
    } else {
        String::new()
    };
    let offset = if p.offset.get().abs() < 1e-9 {
        String::new()
    } else {
        format!(", offset {} mm", signed(p.offset.get()))
    };
    format!("Ø {diameter} mm, {depth} mm deep, {clearing}{leave}{offset}")
}

/// A Pocket's own numbers (criteria 136 to 139, 147, UX 28.1, 29.1): every stored key, the
/// hidden ones with their values kept (N58).
pub(super) fn pocket_numbers(p: curvyo_cnc_core::PocketOptions, put: &mut impl FnMut(&str, Value)) {
    let mut keys = serde_json::Map::new();
    p.write(&mut keys);
    for (key, value) in keys {
        put(&key, value);
    }
}

/// `mm` with a true minus when negative (UX 29.1).
fn signed(mm: f64) -> String {
    if mm < 0.0 {
        format!("\u{2212}{}", number(-mm))
    } else {
        number(mm)
    }
}
