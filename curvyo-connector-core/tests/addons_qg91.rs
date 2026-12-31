//! `specs/qg91-machine-heads` slice 4 in the connector core (ADR gy9m R1, R3, R5, R6, R8): the
//! `[[addons]]` checks (criteria 45, 47), the hook environment (48), the marker grammar and the
//! values before a restart line (40, 50), the failure decision (52, 54) and the message and
//! configuration goldens (57).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::fixture;
use curvyo_connector_core::addon::{
    AddonConfig, AddonEntry, AddonFailure, EndResult, FailureAction, HookCause, HookEvent,
    MarkerRead, environment, on_failure, read_marker, values_before,
};
use curvyo_connector_core::{ConnectorConfig, MachineId, Message, State, Uuid, decode, encode};

fn air() -> AddonConfig {
    AddonConfig {
        id: "air".to_owned(),
        kind: "air-pump".to_owned(),
        flow: true,
        hook: "pwm-sysfs".to_owned(),
        args: vec![0, 0, 40_000],
    }
}

/// Criterion 45: one configuration per line and the field and rule it breaks; format 4 only for
/// a file with add-ons, and a connector of format 3 would refuse it as newer.
#[test]
fn c45_the_addon_entries_and_the_format() {
    for line in fixture("config_failures_addons.txt").lines() {
        let (json, expected) = line.split_once(" -> ").unwrap();
        let got = match serde_json::from_str::<ConnectorConfig>(json) {
            Err(_) => "refused".to_owned(),
            Ok(config) => config
                .validate()
                .map_or_else(|e| e.to_string(), |()| "valid".to_owned()),
        };
        assert_eq!(got, expected, "{json}");
    }
    let golden = fixture("config/connector_addons.json");
    let config: ConnectorConfig = serde_json::from_str(&golden).unwrap();
    assert_eq!(config.machines[0].addons, [air()]);
    assert_eq!(serde_json::to_string(&config).unwrap(), golden);
    let mut plain = config.clone();
    plain.machines[0].addons.clear();
    assert!(!serde_json::to_string(&plain).unwrap().contains("addons"));
}

/// Criterion 47: no key names a path or a command: a path-like hook or id is refused, and an
/// entry has no key for a path.
#[test]
fn c47_no_configuration_names_a_path() {
    for bad in ["/bin/sh", "../x", "x/y", "./x", "a b", "x;y", ""] {
        let mut config: ConnectorConfig =
            serde_json::from_str(&fixture("config/connector_addons.json")).unwrap();
        config.machines[0].addons[0].hook = bad.to_owned();
        assert!(config.validate().is_err(), "hook {bad:?}");
        config.machines[0].addons[0].hook = "pwm-sysfs".to_owned();
        config.machines[0].addons[0].id = bad.to_owned();
        assert!(config.validate().is_err(), "id {bad:?}");
    }
}

/// Criterion 48: the environment is exactly the seven variables, the value an integer or a result
/// word, nothing from a job.
#[test]
fn c48_the_environment_of_each_event() {
    let names = |event| {
        environment(event, &air(), MachineId::new(Uuid::from_u128(7)))
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(HookEvent::Set(40)),
        [
            "PATH=/usr/bin:/bin",
            "CURVYO_HOOK_PROTOCOL=1",
            "CURVYO_EVENT=set",
            "CURVYO_ADDON=air",
            "CURVYO_MACHINE=00000000-0000-0000-0000-000000000007",
            "CURVYO_VALUE=40",
            "CURVYO_ARGS=0 0 40000"
        ]
    );
    assert!(
        !names(HookEvent::Start)
            .iter()
            .any(|v| v.starts_with("CURVYO_VALUE"))
    );
    assert!(names(HookEvent::End(EndResult::Stopped)).contains(&"CURVYO_VALUE=stopped".to_owned()));
    assert!(names(HookEvent::End(EndResult::Done)).contains(&"CURVYO_VALUE=done".to_owned()));
    assert!(names(HookEvent::End(EndResult::Failed)).contains(&"CURVYO_VALUE=failed".to_owned()));
}

/// Criteria 40, 50: the strict marker grammar (`fixtures/addon/markers.txt`), and each add-on's
/// last value before a restart line.
#[test]
fn c40_c50_the_marker_grammar_and_the_values_before_a_line() {
    for line in fixture("addon/markers.txt").lines() {
        let (text, expected) = line.rsplit_once(" -> ").unwrap();
        let got = match read_marker(text) {
            MarkerRead::Line => "line".to_owned(),
            MarkerRead::Bad => "bad".to_owned(),
            MarkerRead::Marker { id, value } => format!("{id} {value}"),
        };
        assert_eq!(got, expected, "{text}");
    }
    let job = "G21\nG4 P0\n(curvyo addon air 40)\nG1 X1\nG4 P0\n(curvyo addon air 80)\nG1 X2\n";
    assert_eq!(values_before(job, 1), []);
    assert_eq!(values_before(job, 4), [("air".to_owned(), 40)]);
    assert_eq!(values_before(job, 7), [("air".to_owned(), 80)]);
}

/// Criteria 51, 52, 54: a failed call while a job runs pauses; a failed `end` is a notice; the
/// cause reads "exit 1" or "timed out".
#[test]
fn c51_c52_c54_the_failure_decision() {
    assert_eq!(on_failure(true), FailureAction::Pause);
    assert_eq!(on_failure(false), FailureAction::Notice);
    assert_eq!(HookCause::Exit(Some(1)).text(), "exit 1");
    assert_eq!(HookCause::TimedOut.text(), "timed out");
}

/// Criterion 57: `GetAddons`, `Addons`, the pause cause in `Status` and `Resume` with
/// `skip_addons` have golden files; a plain `Resume` stays as it was.
#[test]
fn c57_the_addon_messages_match_their_goldens() {
    let failure = AddonFailure {
        id: "air".to_owned(),
        cause: "exit 1".to_owned(),
    };
    let messages = [
        ("get_addons", Message::GetAddons),
        (
            "addons",
            Message::Addons {
                addons: vec![
                    AddonEntry {
                        id: "air".to_owned(),
                        kind: "air-pump".to_owned(),
                        flow: true,
                        usable: true,
                        cause: None,
                        value: None,
                    },
                    AddonEntry {
                        id: "fan".to_owned(),
                        kind: "air-pump".to_owned(),
                        flow: false,
                        usable: false,
                        cause: Some("missing".to_owned()),
                        value: None,
                    },
                ],
                end_failed: None,
                pins: Vec::new(),
            },
        ),
        (
            "addons_end_failed",
            Message::Addons {
                addons: vec![AddonEntry {
                    id: "air".to_owned(),
                    kind: "air-pump".to_owned(),
                    flow: true,
                    usable: true,
                    cause: None,
                    value: None,
                }],
                end_failed: Some(failure.clone()),
                pins: Vec::new(),
            },
        ),
        ("resume_skip_addons", Message::Resume { skip_addons: true }),
        ("resume", Message::Resume { skip_addons: false }),
        (
            "status_paused_addon",
            Message::Status {
                state: State::Paused,
                job: None,
                position: None,
                alarm: None,
                detail: None,
                pause_pending: false,
                requested_by: None,
                job_name: None,
                sent_by: None,
                homed: false,
                machine_position: None,
                work_offset: None,
                frame_id: None,
                target: None,
                tool_change: None,
                addon_failure: Some(failure),
                hook_armed: false,
                stopped_at: None,
                wait: None,
                change: None,
                exit_after_job: false,
                stopped_by: None,
            },
        ),
    ];
    for (name, message) in messages {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}
