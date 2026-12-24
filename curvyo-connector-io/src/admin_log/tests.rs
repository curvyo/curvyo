use super::*;
use curvyo_connector_core::{
    ConfirmLog, EntryKind, Millimetres, PairLog, PointSource, ReferenceLog, ToolLog,
};

#[test]
fn the_local_configuration_and_the_shutdown_of_0169_have_their_lines() {
    let at = OffsetDateTime::from_unix_timestamp(1_795_010_771).unwrap();
    let local = format_line(at, "marc-laptop", &AdminEvent::ConfiguredLocally);
    assert_eq!(
        local,
        "2026-11-18T14:06:11Z\tconfigured\tmarc-laptop\t\tlocal file"
    );
    let off = format_line(at, "marc-laptop", &AdminEvent::Shutdown);
    assert_eq!(off, "2026-11-18T14:06:11Z\tshutdown\tmarc-laptop\t\t");
}

#[test]
fn a18_the_log_matches_its_golden_file() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = |s: i64| OffsetDateTime::from_unix_timestamp(1_795_010_771 + s).unwrap();
    let ctl = "curvyoctl@marc-laptop";
    let events = [
        (
            0,
            ctl,
            AdminEvent::Configured {
                peer: "192.168.1.30".parse().unwrap(),
            },
        ),
        (
            149,
            ctl,
            AdminEvent::CodeIssued {
                name: "Laptop".into(),
                role: Role::Owner,
            },
        ),
        (171, "Laptop", AdminEvent::Paired { role: Role::Owner }),
        (
            369,
            ctl,
            AdminEvent::CodeIssued {
                name: "Phone".into(),
                role: Role::Member,
            },
        ),
        (414, "Phone", AdminEvent::Paired { role: Role::Member }),
        (
            830,
            "Laptop",
            AdminEvent::StartConfirmed {
                requester: "Phone".into(),
                job_name: "sign.gcode".into(),
                job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
                resume: false,
            },
        ),
        (
            1493,
            ctl,
            AdminEvent::Revoked {
                name: "Phone".into(),
                role: Role::Member,
            },
        ),
        (1729, "Laptop", AdminEvent::Unlocked),
        (
            3229,
            ctl,
            AdminEvent::ConfigChanged {
                fields: vec!["controller", "name"],
            },
        ),
        (
            3300,
            "",
            AdminEvent::StartConfirmed {
                requester: "odd\tname".into(),
                job_name: "cut.gcode".into(),
                job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
                resume: true,
            },
        ),
    ];
    for (s, by, event) in events {
        log.append(t(s), by, &event).unwrap();
    }
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    assert_eq!(text, include_str!("../../tests/fixtures/admin.log"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(log.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// `specs/0118` slice 2a: a confirmed Home is the same event with the detail `Home`; its
/// golden is a file of its own, the first one stays as it was.
#[test]
fn a_confirmed_home_is_a_start_confirmed_line_that_names_home() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = |s: i64| OffsetDateTime::from_unix_timestamp(1_795_010_771 + s).unwrap();
    log.append(
        t(0),
        "Laptop",
        &AdminEvent::HomeConfirmed {
            requester: "Phone".into(),
        },
    )
    .unwrap();
    log.append(
        t(60),
        "",
        &AdminEvent::HomeConfirmed {
            requester: "odd\tname".into(),
        },
    )
    .unwrap();
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    assert_eq!(text, include_str!("../../tests/fixtures/admin_home.log"));
}

/// `specs/x0k2-continue-job` criterion 9: a continue names the owner, the job, the line and
/// whether it is the proposed entry or earlier; a golden of its own.
#[test]
fn a_continue_names_owner_job_line_and_kind() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = OffsetDateTime::from_unix_timestamp(1_795_014_131).unwrap();
    let event = |kind| AdminEvent::ContinueJob {
        job_name: "sign.gcode".into(),
        job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
        line: 1234,
        kind,
        confirmed: ConfirmLog::default(),
    };
    log.append(t, "Laptop", &event(EntryKind::Proposed))
        .unwrap();
    log.append(t, "Laptop", &event(EntryKind::Earlier(2)))
        .unwrap();
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    assert_eq!(
        text,
        include_str!("../../tests/fixtures/admin_continue.log")
    );
}

/// `specs/x0k2-continue-job` criteria 12 and 25: the confirmations of a continue go into its
/// `continue-job` line with the old and the new values; a golden of its own.
#[test]
fn a_continue_logs_the_workpiece_and_the_reference_it_was_given() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = OffsetDateTime::from_unix_timestamp(1_795_014_131).unwrap();
    let mm = |v: f64| Millimetres(v);
    let event = |confirmed| AdminEvent::ContinueJob {
        job_name: "box.gcode".into(),
        job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
        line: 1180,
        kind: EntryKind::Proposed,
        confirmed,
    };
    let mill = ConfirmLog {
        workpiece: Some(([mm(10.0), mm(5.0), mm(-2.0)], [mm(12.5), mm(5.0), mm(-1.5)])),
        reference: None,
        pair: None,
        tool: Some(ToolLog::Same),
    };
    let laser = ConfirmLog {
        workpiece: None,
        reference: Some(ReferenceLog {
            point: [mm(40.0), mm(12.25)],
            machine: [mm(141.5), mm(62.25)],
            shift: [mm(1.5), mm(-0.75)],
        }),
        pair: None,
        tool: None,
    };
    let two = ConfirmLog {
        workpiece: None,
        reference: None,
        pair: Some(PairLog {
            source: PointSource::Hand,
            then: [[mm(40.0), mm(30.0)], [mm(240.0), mm(180.0)]],
            now: [[mm(41.5), mm(29.25)], [mm(241.0), mm(182.0)]],
            difference: mm(0.12),
            degrees: 0.42,
            shift: [mm(1.25), mm(0.5)],
        }),
        tool: None,
    };
    let measured = ConfirmLog {
        workpiece: None,
        reference: None,
        pair: None,
        tool: Some(ToolLog::Measured),
    };
    for confirmed in [mill, laser, two, measured] {
        log.append(t, "Laptop", &event(confirmed)).unwrap();
    }
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    assert_eq!(
        text,
        include_str!("../../tests/fixtures/admin_continue_confirmed.log")
    );
}

/// `specs/x0k2-continue-job` criterion 27: each press of Set reference is one `job-reference` line
/// with the owner, the job, the number, the machine and the work place.
#[test]
fn a_set_reference_is_one_line_with_machine_and_work_place() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = OffsetDateTime::from_unix_timestamp(1_795_014_131).unwrap();
    let mm = Millimetres;
    log.append(
        t,
        "Laptop",
        &AdminEvent::JobReference {
            job_name: "box.gcode".into(),
            job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
            index: 2,
            machine: [mm(141.5), mm(62.25)],
            work: [mm(40.0), mm(12.25)],
        },
    )
    .unwrap();
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    assert_eq!(
        text,
        include_str!("../../tests/fixtures/admin_job_reference.log")
    );
}

/// Slice 7 (architect review, should 7): the `continue-job` line names where two points came from.
#[test]
fn the_line_of_two_points_says_marks_or_hand() {
    let dir = tempfile::tempdir().unwrap();
    let log = AdminLog::new(dir.path());
    let t = OffsetDateTime::from_unix_timestamp(1_795_014_131).unwrap();
    let mm = |v: f64| Millimetres(v);
    for source in [PointSource::Marks, PointSource::Hand] {
        let confirmed = ConfirmLog {
            pair: Some(PairLog {
                source,
                then: [[mm(40.0), mm(30.0)], [mm(240.0), mm(180.0)]],
                now: [[mm(40.0), mm(30.0)], [mm(240.0), mm(180.0)]],
                difference: mm(0.0),
                degrees: 0.0,
                shift: [mm(0.0), mm(0.0)],
            }),
            ..ConfirmLog::default()
        };
        let event = AdminEvent::ContinueJob {
            job_name: "box.gcode".into(),
            job_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".into(),
            line: 1180,
            kind: EntryKind::Proposed,
            confirmed,
        };
        log.append(t, "Laptop", &event).unwrap();
    }
    let text = curvyo_connector_core::log_chain::entries(
        &std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap(),
    );
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].contains(" references marks then X40.000 Y30.000"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(" references hand then X40.000 Y30.000"),
        "{}",
        lines[1]
    );
}
