//! The Duet controller on its own (pure): Stop with no job, and the facts it tells.

use std::time::Duration;

use curvyo_connector_core::{ControllerCommand, Event};

use super::DuetController;
use crate::controller::Controller;

const T0: Duration = Duration::ZERO;

fn controller() -> DuetController {
    DuetController::new(
        "duet.local:80",
        "duet.local",
        None,
        Box::new(|| "20261215T101530Z".to_owned()),
    )
}

fn answer(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

#[test]
fn s10c_c08_stop_with_no_job_is_one_m112_on_the_session_stream_and_names_the_host() {
    let mut c = controller();
    c.link(true);
    c.command(&ControllerCommand::Stop, None, T0);
    let first = String::from_utf8(c.advance(&[], T0).write).unwrap();
    assert_eq!(
        first,
        "GET /rr_connect?password=reprap HTTP/1.1\r\nHost: duet.local\r\n\r\n"
    );
    let second = c.advance(&answer(r#"{"err":0,"sessionKey":7}"#), T0).write;
    assert_eq!(
        String::from_utf8(second).unwrap(),
        "GET /rr_gcode?gcode=M112 HTTP/1.1\r\nHost: duet.local\r\nX-Session-Key: 7\r\n\r\n"
    );
    let after = c.advance(&answer(r#"{"buff":240}"#), T0).write;
    assert!(
        !String::from_utf8(after).unwrap().contains("rr_gcode"),
        "one Stop only"
    );
}

#[test]
fn s3j_c10_a_stop_on_a_lost_link_sends_nothing_and_the_held_stop_sends_nothing_either() {
    let mut c = controller();
    c.command(&ControllerCommand::Stop, None, T0);
    assert!(c.advance(&[], T0).write.is_empty());
    c.link(true);
    c.abort_held(T0);
    assert!(
        c.advance(&[], T0).write.starts_with(b"GET /rr_connect"),
        "only the axes poll's connect"
    );
}

#[test]
fn s3j_c13_the_axes_tell_the_homed_level_and_the_z_top() {
    let mut c = controller();
    let up = c.link(true);
    assert!(up.iter().any(|e| matches!(e, Event::ControllerFacts(_))));
    c.advance(&[], T0);
    c.advance(&answer(r#"{"err":0,"sessionKey":7}"#), T0);
    let axes = r#"{"result":[{"letter":"X","homed":true,"min":0,"max":300},{"letter":"Y","homed":true,"min":0,"max":200},{"letter":"Z","homed":true,"min":0,"max":60}]}"#;
    let got = c.advance(&answer(axes), T0).events;
    assert!(got.contains(&Event::Homed), "{got:?}");
    assert!(
        got.iter()
            .any(|e| matches!(e, Event::Travel(Some(t)) if t.z == Some([0.0, 60.0]))),
        "{got:?}"
    );
    // A reopen of the link tells the facts only the first time.
    assert!(c.link(true).is_empty());
}
