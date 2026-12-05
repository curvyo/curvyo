//! The decoder test as a free function for the scan worker (`specs/0170-qr-studio` slice 4, ADR
//! 0108 amendment A3): a request in, a report out, no session, nothing read from or sent anywhere.

use wasm_bindgen::prelude::*;

/// The decoder test of a request the session made (`WasmSession::code_scan_request_json`), see
/// [`crate::run_code_scan`]. Runs in the scan worker; a newer request ends the worker, a
/// synchronous call cannot be interrupted.
#[wasm_bindgen]
#[must_use]
pub fn code_scan_job(text: &str) -> String {
    crate::run_code_scan(text)
}
