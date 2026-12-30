//! `specs/bkdk-canonical-machine-interface` slice 2 step P5 in the connector core: the intake
//! checks of a job's outputs (S2-C5 to S2-C7), the hand switch's rules (S2-C12) and the wire
//! (S2-C13): goldens for the message, the add-on entry's `value`, `Welcome.formats.config` and the
//! `switch` kind's config file.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{fixture, sha256_hex};
use curvyo_connector_core::addon::{
    AddonConfig, AddonEntry, HandNow, HandSwitch, KIND_SWITCH, check_addons, hand_busy_cause,
    hand_switch,
};
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig};
use curvyo_connector_core::{
    ConnectorConfig, Dialect, ErrorCode, Event, Formats, JobKind, JobMode, Machine, Message,
    Options, Peer, RejectReason, Role, State, decode, encode,
};
use machine_formats_core::gcode::{
    AirFlow, HookId, MachineConfig, OutputEntry, OutputKind, OutputNo, OutputTarget, PinNo,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn entry(output: u32, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(output).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn hook(id: &str) -> OutputTarget {
    OutputTarget::Hook {
        id: HookId::new(id).unwrap(),
        safe: AirFlow::new(0).unwrap(),
    }
}

/// Output 1 is pin 3, output 2 the digital hook `relay`.
fn config() -> MachineConfig {
    MachineConfig {
        spindle: None,
        laser: None,
        outputs: vec![
            entry(
                1,
                OutputKind::Digital,
                OutputTarget::Pin {
                    number: PinNo::new(3).unwrap(),
                },
            ),
            entry(2, OutputKind::Digital, hook("relay")),
        ],
    }
}

fn machine(family: Family, config: Option<MachineConfig>) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(1000),
    }));
    m.set_machine_config(config.map(|config| StoredConfig {
        config,
        base: "b1".to_owned(),
    }));
    m
}

fn upload(m: &mut Machine, text: &str) -> Vec<Message> {
    let mut out = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        owner(),
    ));
    out.messages.extend(
        m.handle(Event::Message(common::chunk(0, text), owner()))
            .messages,
    );
    out.messages
}

fn refusal(messages: &[Message]) -> (RejectReason, u32, String) {
    messages
        .iter()
        .find_map(|m| match m {
            Message::JobRejected {
                reason,
                detail: Some(d),
                ..
            } => Some((*reason, d.line, d.text.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal in {messages:?}"))
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

fn job() -> String {
    fixture("canonical/relay_hook.ngc")
}

#[test]
fn s2_c5_an_output_the_config_does_not_hold_is_refused_with_its_line() {
    for config in [None, Some(MachineConfig::default())] {
        let mut m = machine(Family::Grbl, config);
        let (reason, line, text) = refusal(&upload(&mut m, &job()));
        assert_eq!(reason, RejectReason::NotCanonical);
        assert_eq!(line, 7);
        assert_eq!(text, "Line 7: output 2 is not mapped on this machine");
    }
}

#[test]
fn s2_c6_a_hook_output_needs_its_add_on_announced_and_safe() {
    let mut m = machine(Family::Grbl, Some(config()));
    let (reason, line, text) = refusal(&upload(&mut m, &job()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(line, 7);
    assert_eq!(
        text,
        "Line 7: output 2: add-on relay is not available (Not configured on this connector)"
    );
    for (cause, words) in [
        ("missing", "Hook missing"),
        ("not-root-owned", "Hook not owned by root"),
        ("writable", "Hook writable by others"),
        ("not-executable", "Hook not executable"),
    ] {
        m.set_addons(vec![("relay".to_owned(), false)]);
        m.set_unavailable(vec![("relay".to_owned(), cause.to_owned())]);
        let (_, line, text) = refusal(&upload(&mut m, &job()));
        assert_eq!(line, 7, "{cause}");
        assert_eq!(
            text,
            format!("Line 7: output 2: add-on relay is not available ({words})")
        );
    }
    // a failed last call is not a refusal: the add-on is usable again after the next success
    m.set_unavailable(Vec::new());
    assert!(accepted(&upload(&mut m, &job())));
}

#[test]
fn s2_c6_a_job_that_does_not_touch_the_hook_output_is_not_affected() {
    let mut m = machine(Family::Grbl, Some(config()));
    let pin_only = job().replace("M64 P2", "G4 P0").replace("M65 P2", "G4 P0");
    assert!(accepted(&upload(&mut m, &pin_only)));
}

#[test]
fn s2_c7_linuxcnc_takes_no_outputs_yet_and_names_the_line() {
    let mut m = machine(Family::LinuxCnc, Some(config()));
    m.set_addons(vec![("relay".to_owned(), false)]);
    let (reason, line, text) = refusal(&upload(&mut m, &job()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(line, 7);
    assert_eq!(text, "Line 7: LinuxCNC takes no outputs yet");
    // without a config too: the refusal is about the controller
    let mut bare = machine(Family::LinuxCnc, None);
    let (_, line, text) = refusal(&upload(&mut bare, &job()));
    assert_eq!(
        (line, text.as_str()),
        (7, "Line 7: LinuxCNC takes no outputs yet")
    );
}

fn relay_entry(value: Option<u8>) -> AddonEntry {
    AddonEntry {
        id: "relay".to_owned(),
        kind: KIND_SWITCH.to_owned(),
        flow: false,
        usable: true,
        cause: None,
        value,
    }
}

fn at(state: &State) -> HandNow<'_> {
    HandNow {
        state,
        call_busy: false,
        held_mode: None,
    }
}

#[test]
fn s2_c12_the_hand_switch_decides_by_the_config_the_add_on_and_the_job() {
    let cfg = config();
    let add = [relay_entry(None)];
    let idle = State::Idle;
    let ok = hand_switch(Some(&cfg), &add, 2, 100, &at(&idle)).unwrap();
    assert_eq!(
        ok,
        HandSwitch::Hook {
            addon: "relay".to_owned(),
            value: 100
        }
    );

    let refuse = |output, value, state: &State| {
        let e = hand_switch(Some(&cfg), &add, output, value, &at(state)).unwrap_err();
        (e.code, e.message)
    };
    // a pin of a config with no dialect section has no word to write (S2b-C10 replaces the
    // slice 2 rule that a pin is never switched by hand)
    let (code, text) = refuse(1, 100, &idle);
    assert_eq!(code, ErrorCode::NotForController);
    assert!(text.contains("output"), "{text}");
    // an output the config does not hold
    let (code, text) = refuse(7, 100, &idle);
    assert_eq!(code, ErrorCode::InvalidConfig);
    assert!(text.contains("output"), "{text}");
    // a value out of range, or a level on an on/off output
    for value in [101, 50] {
        let (code, text) = refuse(2, value, &idle);
        assert_eq!(code, ErrorCode::InvalidConfig, "{value}");
        assert!(text.contains("value"), "{text}");
    }
    // never beside a running job
    assert_eq!(refuse(2, 100, &State::Running).0, ErrorCode::Busy);
    // no config, or an add-on this connector does not have
    let none = hand_switch(None, &add, 2, 100, &at(&idle)).unwrap_err();
    assert_eq!(none.code, ErrorCode::InvalidConfig);
    let gone = hand_switch(Some(&cfg), &[], 2, 100, &at(&idle)).unwrap_err();
    assert_eq!(gone.code, ErrorCode::InvalidConfig);
    assert!(gone.message.contains("relay"), "{}", gone.message);
}

#[test]
fn s2_c12_a_running_job_blocks_the_hand_switch_and_a_held_one_does_not() {
    for (state, blocks) in [
        (State::Idle, false),
        (State::Ready, false),
        (State::Running, true),
        // S2b-C11: a held job no longer answers Busy
        (State::Paused, false),
        (State::Homing, true),
    ] {
        assert_eq!(hand_busy_cause(&state).is_some(), blocks, "{state:?}");
    }
}

#[test]
fn s2_c13_set_output_has_a_golden_and_an_owner_only_row() {
    let message = Message::SetOutput {
        output: 2,
        value: 100,
    };
    let golden = fixture("messages/set_output.json");
    assert_eq!(encode(&message).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), message);
    // an older connector does not know the type and answers UnknownType
    assert!(
        decode(r#"{"type":"SetOutputs","output":2,"value":1}"#)
            .unwrap_err()
            .to_string()
            .contains("unknown message type")
    );
}

#[test]
fn s2_c13_the_addon_entry_carries_the_switch_kind_and_an_optional_value() {
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code)]
    struct Before {
        id: String,
        kind: String,
        flow: bool,
        usable: bool,
        cause: Option<String>,
    }
    let message = Message::Addons {
        addons: vec![
            relay_entry(Some(100)),
            AddonEntry {
                id: "air".to_owned(),
                kind: "air-pump".to_owned(),
                flow: true,
                usable: true,
                cause: None,
                value: None,
            },
        ],
        end_failed: None,
        pins: Vec::new(),
    };
    let golden = fixture("messages/addons_switch.json");
    assert_eq!(encode(&message).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), message);
    // a reader from before this slice has no `value` and no deny_unknown_fields: it ignores it
    let json: serde_json::Value = serde_json::from_str(&golden).unwrap();
    for entry in json["addons"].as_array().unwrap() {
        let before: Before = serde_json::from_value(entry.clone()).unwrap();
        assert!(before.usable);
    }
}

#[test]
fn s2_c13_welcome_formats_name_the_config_versions_and_absent_means_one() {
    let golden = fixture("messages/welcome_formats_config.json");
    let Message::Welcome { formats, .. } = decode(&golden).unwrap() else {
        panic!("not a Welcome")
    };
    let formats: Formats = formats.unwrap();
    assert_eq!(formats.config, [1, 2]);
    assert_eq!(formats.config_versions(), [1, 2]);
    assert_eq!(
        curvyo_connector_core::canonical::formats().config,
        [1, 2],
        "the connector announces what it reads"
    );
    let old: Message = decode(&fixture("messages/welcome_formats.json")).unwrap();
    let Message::Welcome { formats, .. } = old else {
        panic!()
    };
    assert_eq!(formats.unwrap().config_versions(), [1]);
    assert_eq!(
        encode(&decode(&golden).unwrap()).unwrap(),
        golden,
        "round trip"
    );
}

#[test]
fn s2_c13_the_switch_kind_is_a_config_format_eleven_and_never_takes_flow() {
    let golden = fixture("config_switch/connector_switch.json");
    let config: ConnectorConfig = serde_json::from_str(&golden).unwrap();
    config.validate().unwrap();
    assert_eq!(config.needed_format(), 11);
    assert_eq!(serde_json::to_string(&config).unwrap(), golden);
    let mut flowing = config.addons[0].clone();
    flowing.flow = true;
    let err = check_addons(&[flowing]).unwrap_err();
    assert_eq!(err.field, "addons[0].flow");
    let other = AddonConfig {
        kind: "relay".to_owned(),
        ..config.addons[0].clone()
    };
    assert_eq!(check_addons(&[other]).unwrap_err().field, "addons[0].kind");
    // a file with an air pump alone keeps format 4
    let mut air = config;
    air.addons[0].kind = "air-pump".to_owned();
    assert_eq!(air.needed_format(), 4);
}

/// A hand-written marker is a hook switch since slice 2: no add-on answering it is a refusal at
/// its line, never a comment the controller ignores (Frage r4q1).
#[test]
fn s2_c6_a_hand_written_marker_needs_its_add_on_too() {
    let text = job().replace("M64 P2", "G4 P0\n(curvyo addon light 100)");
    let mut m = machine(Family::Grbl, Some(config()));
    m.set_addons(vec![("relay".to_owned(), false)]);
    let (reason, line, words) = refusal(&upload(&mut m, &text));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(line, 8);
    assert_eq!(
        words,
        "Line 8: add-on light is not available (Not configured on this connector)"
    );
    // with no config and no add-on at all
    let mut bare = machine(Family::Grbl, None);
    let only_marker = text.replace("M65 P2\n", "");
    let (_, line, words) = refusal(&upload(&mut bare, &only_marker));
    assert_eq!(line, 8);
    assert!(
        words.starts_with("Line 8: add-on light is not available"),
        "{words}"
    );
}

#[test]
fn s2_c7_linuxcnc_takes_no_add_on_marker_either() {
    let text = job().replace("M64 P2", "G4 P0\n(curvyo addon relay 100)");
    let mut m = machine(Family::LinuxCnc, Some(config()));
    m.set_addons(vec![("relay".to_owned(), false)]);
    let (reason, line, words) = refusal(&upload(&mut m, &text));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(line, 8);
    assert_eq!(words, "Line 8: LinuxCNC takes no add-on switches yet");
}

/// An air output on a hook is held to the same rule as the format-1 marker: a switch add-on takes
/// no flow steps, so the job's flow would silently become 100.
#[test]
fn s2_c6_an_air_output_on_a_switch_add_on_is_refused_like_a_marker() {
    let config: MachineConfig = serde_json::from_str(
        r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},
        "outputs":[{"output":1,"kind":"analog","target":{"hook":{"id":"air","safe":0}}}]}"#,
    )
    .unwrap();
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Laser))
        .of_family(Family::Grbl);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    m.set_machine_config(Some(StoredConfig {
        config,
        base: "b1".to_owned(),
    }));
    m.set_addons(vec![("air".to_owned(), false)]);
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X0 Y0\nG1 X5 Y0 S500 F6000\nM5\nM2\n";
    let (reason, _, words) = refusal(&upload(&mut m, text));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(
        words,
        "The air add-on air takes no flow steps (set flow = true)"
    );
}
