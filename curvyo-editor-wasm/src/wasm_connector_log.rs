//! The owner app's check that a connector's chained logs continue the heads it saw
//! (`specs/yccg-cloud` criterion 81, ux-notes 22.10): a pass-through to
//! `curvyo-connector-core::log_chain::continues` and the warning's time words.

use curvyo_connector_core::log_chain::{LogHead, continues};
use wasm_bindgen::prelude::*;

/// Whether the head `now_json` (`{"n":..,"hash":".."}`) continues `seen_json` by `lines_json`, the
/// raw lines `GetLogSince { n: seen.n }` returned (a JSON array of strings); false for text that
/// is not such JSON.
#[wasm_bindgen]
#[must_use]
pub fn connector_log_continues(seen_json: &str, lines_json: &str, now_json: &str) -> bool {
    let (Ok(seen), Ok(lines), Ok(now)) = (
        serde_json::from_str::<LogHead>(seen_json),
        serde_json::from_str::<Vec<String>>(lines_json),
        serde_json::from_str::<LogHead>(now_json),
    ) else {
        return false;
    };
    continues(&seen, &lines, &now)
}

/// "22 Dec at 14:03": when this device saw a head (`seconds` since the Unix epoch, local time
/// `offset_minutes` east of UTC).
#[wasm_bindgen]
#[must_use]
pub fn connector_log_seen_at(seconds: f64, offset_minutes: i32) -> String {
    // A time in seconds since 1970 is a whole number well inside u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let seconds = seconds.max(0.0) as u64;
    curvyo_ui_core::connector_cloud_text::seen_at_text(seconds, offset_minutes)
}
