//! The one request sent to a Duet (unverified, see `http.rs`).

use super::http::stop_request;

#[test]
fn s10c_c08_stop_is_one_request_and_names_the_host() {
    assert_eq!(
        stop_request("duet.local"),
        "GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: duet.local\r\nConnection: close\r\n\r\n"
    );
}
