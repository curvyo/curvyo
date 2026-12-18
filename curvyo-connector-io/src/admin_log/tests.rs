use super::*;
use curvyo_connector_core::EntryKind;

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
    let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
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
    let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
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
    };
    log.append(t, "Laptop", &event(EntryKind::Proposed))
        .unwrap();
    log.append(t, "Laptop", &event(EntryKind::Earlier(2)))
        .unwrap();
    let text = std::fs::read_to_string(dir.path().join(ADMIN_LOG_FILE)).unwrap();
    assert_eq!(
        text,
        include_str!("../../tests/fixtures/admin_continue.log")
    );
}
