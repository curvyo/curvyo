//! `specs/0177` criteria 4, 5, 6 and 17 over a socket: a client of protocol 1 is refused, a
//! request naming another machine changes nothing and events name their machine.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::raw_client::{Raw, raw};
use common::{WAIT, rig, state_of, wait_for, wait_state};
use curvyo_connector_core::{Message, State};
use curvyo_connector_io::record::PairingRecord;

fn say(socket: &mut Raw, text: String) {
    socket.send(tungstenite::Message::text(text)).unwrap();
}

/// The next frame of type `kind`.
fn hear(socket: &mut Raw, kind: &str) -> serde_json::Value {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        if let tungstenite::Message::Text(text) = socket.read().unwrap() {
            let value: serde_json::Value = serde_json::from_str(text.as_str()).unwrap();
            if value["type"] == kind {
                return value;
            }
        }
    }
    panic!("no {kind}");
}

fn hello(protocol: u32) -> String {
    format!(r#"{{"type":"Hello","protocol":{protocol},"software":"curvyo-app","version":"1"}}"#)
}

/// A raw socket logged in as the paired client of `record`, with its machine.
fn login(address: &str, record: &PairingRecord) -> (Raw, String) {
    let mut socket = raw(address);
    hear(&mut socket, "Hello");
    say(&mut socket, hello(2));
    let welcome = hear(&mut socket, "Welcome");
    assert!(welcome.get("controller").is_none(), "{welcome}");
    say(
        &mut socket,
        format!(
            r#"{{"type":"Auth","token":"{}"}}"#,
            record.token.to_hex().as_str()
        ),
    );
    hear(&mut socket, "Authenticated");
    let list = hear(&mut socket, "Machines");
    let machines = list["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 1);
    let id = machines[0]["id"].as_str().unwrap().to_owned();
    (socket, id)
}

#[test]
fn a_client_of_protocol_one_is_told_to_update_curvyo() {
    let rig = rig(20);
    let mut socket = raw(&rig.address());
    hear(&mut socket, "Hello");
    say(&mut socket, hello(1));
    let error = hear(&mut socket, "Error");
    assert_eq!(error["code"], "UnsupportedProtocol");
    assert_eq!(
        error["message"],
        "This connector speaks protocol 2. Update Curvyo."
    );
}

#[test]
fn a_stop_for_another_machine_is_unknown_and_the_job_goes_on() {
    let rig = rig(20);
    let record = rig.pair("Laptop");
    let (mut owner, _) = rig.open(&record);
    let text = "G1 X1 F1000\n".repeat(400);
    let job = owner
        .send_job("long.gcode", &text, Instant::now() + WAIT)
        .unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(&mut owner, State::Running);

    let (mut other, id) = login(&rig.address(), &record);
    say(&mut other, r#"{"type":"GetStatus"}"#.to_owned());
    let status = hear(&mut other, "Status");
    assert_eq!(status["machine"], id.as_str(), "an event names its machine");

    let unknown = "33333333-3333-4333-8333-333333333333";
    assert_ne!(id, unknown);
    say(
        &mut other,
        format!(r#"{{"type":"Stop","machine":"{unknown}"}}"#),
    );
    let error = hear(&mut other, "Error");
    assert_eq!(error["code"], "UnknownMachine");
    assert_eq!(error["message"], "Unknown machine.");
    owner.send(&Message::GetStatus).unwrap();
    let after = wait_state(&mut owner, State::Running);
    assert_eq!(state_of(&after), State::Running);

    // Without a machine, the only one is meant.
    say(&mut other, r#"{"type":"Stop"}"#.to_owned());
    wait_for(&mut owner, |m| state_of(m) != State::Running);
}
