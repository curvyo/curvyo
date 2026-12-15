//! The one request Curvyo sends a Duet: Stop (ADR xc9v decision 6, slice 10c).
//!
//! **UNVERIFIED until the machine simulator (issue 58) shows it.** The assumptions, named once:
//! `RepRapFirmware`'s web interface takes a G-code line as `GET /rr_gcode?gcode=<line>` (the
//! documented HTTP request of RRF 3 in standalone mode; a board in SBC mode or with a password
//! may need `rr_connect` first, which Curvyo does not do), `M112` is the documented emergency
//! stop and needs a restart afterwards, and the documentation names no softer stop Curvyo could
//! take. The request asks the server to close the connection (`Connection: close`), so the link
//! to the Duet comes and goes with each Stop. Nothing is sent that moves, heats or changes a
//! setting; the answers are not read.

/// The request that stops the machine, for the server `host`.
#[must_use]
pub fn stop_request(host: &str) -> String {
    format!("GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
}
