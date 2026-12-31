//! P1 to P5: encoding, golden files, typed decode errors and the frame limit.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

mod common;

use common::{fixture, job_id};
use curvyo_connector_core::{
    CodecError, ControllerInfo, ErrorCode, JobKind, JobResult, JogAxis, JogDirection, JogStep,
    MAX_FRAME_BYTES, Message, Millimetres, Progress, RejectReason, State, decode, encode,
};

const HASH: &str = "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd";

fn submit(kind: JobKind, name: &str) -> Message {
    Message::SubmitJob {
        job_id: job_id(),
        name: name.to_owned(),
        kind,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: 52,
        sha256: HASH.to_owned(),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    }
}

fn status(
    state: State,
    job: Option<Progress>,
    position: Option<[f64; 3]>,
    alarm: Option<&str>,
) -> Message {
    Message::Status {
        state,
        job,
        position: position.map(|p| p.map(Millimetres)),
        alarm: alarm.map(str::to_owned),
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
        addon_failure: None,
        hook_armed: false,
        stopped_at: None,
        wait: None,
        change: None,
        exit_after_job: false,
        stopped_by: None,
    }
}

fn progress(line: u32, elapsed_ms: u64) -> Progress {
    Progress {
        job_id: job_id(),
        line,
        lines: 6,
        elapsed_ms,
        from_line: None,
        entering: false,
    }
}

fn controller() -> ControllerInfo {
    ControllerInfo {
        dialect_keys: None,
        name: "/dev/ttyUSB0".to_owned(),
        firmware: "Grbl 1.1h".to_owned(),
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        port: None,
        baud: None,
        settings: None,
    }
}

/// One value per golden file under `tests/fixtures/messages/`; the 21 types all appear.
#[allow(clippy::too_many_lines)] // one flat table, a split would only hide a row
fn all() -> Vec<(&'static str, Message)> {
    vec![
        (
            "hello",
            Message::Hello {
                protocol: 2,
                software: "curvyo-app".into(),
                version: "0.1.0".into(),
                client_name: None,
                keyring_heads: Vec::new(),
            },
        ),
        (
            "pair",
            Message::Pair {
                code: "K7M2QX9P".into(),
                client_name: "Workshop laptop".into(),
            },
        ),
        (
            "auth",
            Message::Auth {
                token: "c2VjcmV0LXRva2Vu".into(),
                member: None,
            },
        ),
        ("get_status", Message::GetStatus),
        ("submit_job", submit(JobKind::Job, "coaster.gcode")),
        ("submit_job_frame", submit(JobKind::Frame, "coaster frame")),
        (
            "job_chunk",
            Message::JobChunk {
                job_id: job_id(),
                index: 0,
                text: "G21\nG90\nG0 X0 Y0\n".into(),
            },
        ),
        ("start", Message::Start { job_id: job_id() }),
        ("pause", Message::Pause),
        ("resume", Message::Resume { skip_addons: false }),
        ("stop", Message::Stop),
        ("command_unlock", Message::Unlock),
        ("command_home", Message::Home),
        (
            "command_jog",
            Message::Jog {
                axis: JogAxis::X,
                direction: JogDirection::Plus,
                step: JogStep::One,
                hold: false,
            },
        ),
        (
            "command_jog_hold",
            Message::Jog {
                axis: JogAxis::Y,
                direction: JogDirection::Minus,
                step: JogStep::Tenth,
                hold: true,
            },
        ),
        (
            "command_jog_by",
            Message::JogBy {
                axis: JogAxis::Z,
                direction: JogDirection::Minus,
                distance: Millimetres(2.5),
                feed: curvyo_connector_core::Feed(600.0),
                hold: false,
            },
        ),
        ("command_jog_keep", Message::JogKeep),
        ("command_jog_stop", Message::JogStop),
        (
            "welcome",
            Message::Welcome {
                connector_name: "Workshop Pi".into(),
                mode: None,
                log_heads: None,
                cloud: None,
            },
        ),
        ("machines_controller", one_machine(Some(controller()), None)),
        (
            "welcome_no_controller",
            Message::Welcome {
                connector_name: "Workshop Pi".into(),
                mode: None,
                log_heads: None,
                cloud: None,
            },
        ),
        (
            "paired",
            Message::Paired {
                token: "c2VjcmV0LXRva2Vu".into(),
            },
        ),
        (
            "job_accepted",
            Message::JobAccepted {
                warnings: Vec::new(),
                job_id: job_id(),
                position: None,
            },
        ),
        (
            "job_rejected",
            Message::JobRejected {
                detail: None,
                job_id: job_id(),
                reason: RejectReason::HashMismatch,
            },
        ),
        // Protocol 1 (`specs/0159` criterion 94): a GP-GL job, an HPGL cutter, the refusal.
        (
            "submit_job_gpgl",
            Message::SubmitJob {
                job_id: job_id(),
                name: "square.gpgl".into(),
                kind: JobKind::Job,
                dialect: curvyo_connector_core::Dialect::Gpgl,
                mode: None,
                bytes: 52,
                sha256: HASH.to_owned(),
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
        ),
        (
            "machines_hpgl",
            one_machine(
                Some(ControllerInfo {
                    dialect_keys: None,
                    name: "HPGL cutter".to_owned(),
                    firmware: "flow control xon-xoff".to_owned(),
                    dialect: curvyo_connector_core::Dialect::Hpgl,
                    mode: None,
                    port: None,
                    baud: Some(9_600),
                    settings: None,
                }),
                None,
            ),
        ),
        (
            "job_rejected_dialect_mismatch",
            Message::JobRejected {
                detail: None,
                job_id: job_id(),
                reason: RejectReason::DialectMismatch,
            },
        ),
        ("status_idle", status(State::Idle, None, None, None)),
        (
            "status_ready",
            status(State::Ready, Some(progress(0, 0)), None, None),
        ),
        (
            "status_running",
            status(
                State::Running,
                Some(progress(3, 1500)),
                Some([12.5, 0.0, -1.25]),
                None,
            ),
        ),
        (
            "status_done",
            status(
                State::Done {
                    result: JobResult::Completed,
                },
                Some(progress(6, 4200)),
                None,
                None,
            ),
        ),
        ("status_jogging", status(State::Jogging, None, None, None)),
        (
            "status_homed_positions",
            Message::Status {
                state: State::Idle,
                job: None,
                position: Some([-12.5, -30.0, 0.0].map(Millimetres)),
                alarm: None,
                detail: None,
                pause_pending: false,
                requested_by: None,
                job_name: None,
                sent_by: None,
                homed: true,
                machine_position: Some([-112.5, -130.0, 0.0].map(Millimetres)),
                work_offset: Some([100.0, 100.0, 0.0].map(Millimetres)),
                frame_id: None,
                target: None,
                tool_change: None,
                addon_failure: None,
                hook_armed: false,
                stopped_at: None,
                wait: None,
                change: None,
                exit_after_job: false,
                stopped_by: None,
            },
        ),
        (
            "status_awaiting_home",
            Message::Status {
                state: State::AwaitingLocalStart,
                job: None,
                position: None,
                alarm: None,
                detail: None,
                pause_pending: false,
                requested_by: Some("Phone".into()),
                job_name: None,
                sent_by: None,
                homed: false,
                machine_position: None,
                work_offset: None,
                frame_id: None,
                target: None,
                tool_change: None,
                addon_failure: None,
                hook_armed: false,
                stopped_at: None,
                wait: None,
                change: None,
                exit_after_job: false,
                stopped_by: None,
            },
        ),
        (
            "status_alarm",
            status(State::Alarm, None, None, Some("ALARM:1 Hard limit")),
        ),
        (
            "error",
            Message::Error {
                code: ErrorCode::WrongState,
                message: "Start needs a job that is ready.".into(),
            },
        ),
    ]
}

#[test]
fn every_message_matches_its_golden_file_and_round_trips() {
    for (name, message) in all() {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

#[test]
fn the_goldens_cover_all_twenty_three_types() {
    let mut types: Vec<String> = all()
        .iter()
        .map(|(_, m)| {
            let v: serde_json::Value = serde_json::from_str(&encode(m).unwrap()).unwrap();
            v["type"].as_str().unwrap().to_owned()
        })
        .collect();
    types.sort();
    types.dedup();
    assert_eq!(types.len(), 23);
}

#[test]
fn status_shows_empty_fields_as_null_not_omitted() {
    let golden = fixture("messages/status_idle.json");
    let v: serde_json::Value = serde_json::from_str(&golden).unwrap();
    for key in ["job", "position", "alarm"] {
        assert!(v.get(key).is_some_and(serde_json::Value::is_null), "{key}");
    }
}

#[test]
fn every_error_code_is_fixed_by_the_golden_file() {
    // `codes.json` holds the codes up to slice 4, `codes_0128.json` the ones `specs/0128` added, `codes_0169.json` those of `specs/0169`;
    // together, in order, they are every code.
    // `codes_0177.json` holds the refusals of `specs/0177`, the last three.
    let (before, machines) = ErrorCode::ALL.split_at(30);
    assert_eq!(
        serde_json::to_string(machines).unwrap(),
        fixture("errors/codes_0177.json")
    );
    let (old, rest) = before.split_at(9);
    let (added, later) = rest.split_at(5);
    let (later, newest) = later.split_at(1);
    let (newest, service) = newest.split_at(2);
    let (service, locks) = service.split_at(1);
    let (locks, points) = locks.split_at(2);
    let (points, arm) = points.split_at(1);
    let (arm, change) = arm.split_at(2);
    let (change, probe) = change.split_at(1);
    let (probe, linuxcnc) = probe.split_at(1);
    // `codes_yccg_d1.json` (`TokenExpired`) is checked in `golden_yccg_d1.rs`.
    let (linuxcnc, _yccg_d1) = linuxcnc.split_at(1);
    assert_eq!(
        serde_json::to_string(old).unwrap(),
        fixture("errors/codes.json")
    );
    assert_eq!(
        serde_json::to_string(added).unwrap(),
        fixture("errors/codes_0128.json")
    );
    assert_eq!(
        serde_json::to_string(later).unwrap(),
        fixture("errors/codes_0169.json")
    );
    assert_eq!(
        serde_json::to_string(newest).unwrap(),
        fixture("errors/codes_0174.json")
    );
    assert_eq!(
        serde_json::to_string(service).unwrap(),
        fixture("errors/codes_zxzg.json")
    );
    assert_eq!(
        serde_json::to_string(locks).unwrap(),
        fixture("errors/codes_3q0n_s2.json")
    );
    assert_eq!(
        serde_json::to_string(points).unwrap(),
        fixture("errors/codes_3q0n_s4c.json")
    );
    assert_eq!(
        serde_json::to_string(arm).unwrap(),
        fixture("errors/codes_3q0n_s6.json")
    );
    assert_eq!(
        serde_json::to_string(change).unwrap(),
        fixture("errors/codes_3q0n_s7.json")
    );
    assert_eq!(
        serde_json::to_string(probe).unwrap(),
        fixture("errors/codes_3q0n_s16.json")
    );
    assert_eq!(
        serde_json::to_string(linuxcnc).unwrap(),
        fixture("errors/codes_3q0n_s10a.json")
    );
}

#[test]
fn bad_frames_give_typed_errors_with_distinct_codes() {
    let malformed = [
        "not json",
        "{\"type\":\"Pause\"",
        "{\"type\":\"Start\"}",
        "{\"type\":\"Start\",\"job_id\":7}",
        "[1]",
        "{}",
        "{\"type\":7}",
    ];
    for text in malformed {
        let err = decode(text).unwrap_err();
        assert!(matches!(err, CodecError::Malformed(_)), "{text}: {err:?}");
        assert_eq!(
            encode(&err.to_error_message()).unwrap(),
            fixture("errors/malformed.json")
        );
    }
    let err = decode("{\"type\":\"Reboot\"}").unwrap_err();
    assert_eq!(err, CodecError::UnknownType("Reboot".to_owned()));
    assert_eq!(
        encode(&err.to_error_message()).unwrap(),
        fixture("errors/unknown_type.json")
    );
}

#[test]
fn a_frame_is_refused_above_one_mebibyte_before_parsing_and_taken_at_exactly_one() {
    let over = "x".repeat(MAX_FRAME_BYTES + 1);
    let err = decode(&over).unwrap_err();
    assert_eq!(
        err,
        CodecError::FrameTooLarge {
            len: MAX_FRAME_BYTES + 1
        }
    );
    assert_eq!(
        encode(&err.to_error_message()).unwrap(),
        fixture("errors/frame_too_large.json")
    );

    let head = "{\"type\":\"Auth\",\"token\":\"";
    let tail = "\"}";
    let token = "a".repeat(MAX_FRAME_BYTES - head.len() - tail.len());
    let frame = format!("{head}{token}{tail}");
    assert_eq!(frame.len(), MAX_FRAME_BYTES);
    assert!(matches!(decode(&frame), Ok(Message::Auth { .. })));
}

/// `specs/yccg-cloud` criterion 93 (plan D2b.3): an app's `Hello` through the cloud carries its
/// own name; a `Hello` without one stays the bytes of before, and a `Peer` without a member too.
#[test]
fn a_hello_may_name_the_client_and_a_peer_its_member() {
    let named: Message = serde_json::from_str(
        r#"{"type":"Hello","protocol":4,"software":"curvyo-app","version":"1","client_name":"Marc's browser"}"#,
    )
    .unwrap();
    assert!(matches!(
        named,
        Message::Hello { client_name: Some(ref n), .. } if n == "Marc's browser"
    ));
    let plain = Message::Hello {
        protocol: 4,
        software: "curvyo-app".into(),
        version: "1".into(),
        client_name: None,
        keyring_heads: Vec::new(),
    };
    assert!(
        !serde_json::to_string(&plain)
            .unwrap()
            .contains("client_name")
    );
    let peer = curvyo_connector_core::Peer::new("Laptop", curvyo_connector_core::Role::Member);
    assert_eq!(
        serde_json::to_string(&peer).unwrap(),
        r#"{"name":"Laptop","role":"Member"}"#
    );
}

/// A `Machines` of one machine, where the controller and the formats travel since protocol 2.
fn one_machine(
    controller: Option<curvyo_connector_core::ControllerInfo>,
    formats: Option<curvyo_connector_core::Formats>,
) -> Message {
    Message::Machines {
        machines: vec![curvyo_connector_core::MachineSummary {
            id: curvyo_connector_core::MachineId::new(curvyo_connector_core::Uuid::from_u128(
                0x1111_1111_1111_4111_8111_1111_1111_1111,
            )),
            name: "Laser".into(),
            kind: "grbl-serial".into(),
            spindle: false,
            fixed: false,
            controller,
            formats,
            frame: None,
            jobs_head: None,
            state: curvyo_connector_core::State::Idle,
            alarm: None,
            detail: None,
            job: None,
            job_name: None,
            waiting: 0,
        }],
    }
}
