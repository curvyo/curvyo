//! The Maintenance section's words and rules for the page (`specs/zxzg-machine-maintenance`
//! criteria 2 and 15): pass-throughs to `session::machines::service`, which holds the logic.

use curvyo_connector_core::MAX_SERVICE_NAME;
use wasm_bindgen::prelude::*;

use crate::session::machines::service::{check, picks};

/// The prepared tasks of the section key `family` (`laser`, `plotter`, ...) as a JSON array of
/// `{ name, tenths }`; empty for a family without any yet.
#[wasm_bindgen]
#[must_use]
pub fn service_picks_json(family: &str) -> String {
    serde_json::to_string(picks(family)).unwrap_or_else(|_| "[]".to_owned())
}

/// Checks a typed name and interval (hours): `{ name, tenths }` when both are valid, otherwise
/// `nameError` and `intervalError` with the words of the chips.
#[wasm_bindgen]
#[must_use]
pub fn service_check_json(name: &str, interval: &str) -> String {
    serde_json::to_string(&check(name, interval)).unwrap_or_default()
}

/// The longest task name, for the field's `maxlength`.
#[wasm_bindgen]
#[must_use]
pub fn service_name_limit() -> usize {
    MAX_SERVICE_NAME
}
