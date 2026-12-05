//! The decoder test of a request the session made, as a pure function of its text (`specs/0170-qr-studio`
//! slice 4, ADR 0108 amendment A3): the scan worker's one call, also run natively by the tests.

use serde::Deserialize;

/// `{"key": ..., "request": ...}` (what `Session::code_scan_request_json` answers) in,
/// `{"key": ..., "report": ...}` out, `{"error": ...}` for text that is no request. Reads nothing
/// and sends nothing.
#[must_use]
pub fn run_code_scan(text: &str) -> String {
    #[derive(Deserialize)]
    struct Job {
        key: String,
        request: curvyo_codes_core::scan::ScanRequest,
    }
    match serde_json::from_str::<Job>(text) {
        Ok(job) => serde_json::json!({
            "key": job.key,
            "report": curvyo_codes_core::scan::run(&job.request),
        })
        .to_string(),
        Err(_) => serde_json::json!({"error": "not a request"}).to_string(),
    }
}
