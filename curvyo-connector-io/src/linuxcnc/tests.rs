use super::*;

#[test]
fn replies_are_split_into_lines_across_reads_and_a_long_line_is_dropped() {
    let mut lines = rsh::Lines::default();
    assert!(lines.feed(b"ESTOP O").is_empty());
    assert_eq!(
        lines.feed(b"FF\r\nMACHINE ON\r\nPART"),
        ["ESTOP OFF", "MACHINE ON"]
    );
    assert_eq!(lines.feed(b"IAL\n"), ["PARTIAL"]);
    let long = vec![b'x'; 600];
    assert!(lines.feed(&long).is_empty());
    assert_eq!(lines.feed(b"\nOK\n"), ["OK"]);
}

#[test]
fn the_polls_are_the_fields_the_facts_table_reports_and_no_switch_on() {
    let polls = status::poll_lines();
    assert!(polls.contains(&"get estop") && polls.contains(&"get machine"));
    for line in polls {
        assert!(line.starts_with("get "), "{line}");
    }
}

#[test]
fn the_backup_folder_name_is_made_safe() {
    let dir = backup_dir(std::path::Path::new("/s"), "../Mill 1/x");
    assert_eq!(dir, std::path::Path::new("/s/backups/.._Mill_1_x"));
    assert_eq!(
        backup_dir(std::path::Path::new("/s"), "..")
            .file_name()
            .unwrap(),
        "machine"
    );
}

use std::fmt::Write as _;

fn controller() -> LinuxcncController {
    LinuxcncController::new("rsh", None, Box::new(String::new))
}

fn homed_replies(states: [&str; 3]) -> Vec<u8> {
    let mut text = String::from("MACHINE ON\r\nESTOP OFF\r\n");
    for (joint, state) in states.iter().enumerate() {
        let _ = write!(text, "JOINT_HOMED {joint} {state}\r\n");
    }
    text.into_bytes()
}

#[test]
fn homed_is_a_level_told_when_the_joints_say_yes_and_taken_back_when_one_says_no() {
    let mut c = controller();
    c.link(true);
    let ms = std::time::Duration::from_millis;
    let up = c.advance(&homed_replies(["YES", "YES", "YES"]), ms(10));
    assert!(up.events.contains(&Event::Homed), "{:?}", up.events);
    let again = c.advance(&homed_replies(["YES", "YES", "YES"]), ms(20));
    assert!(
        !again.events.contains(&Event::Homed),
        "an edge, not a stream"
    );
    let down = c.advance(&homed_replies(["YES", "NO", "YES"]), ms(30));
    assert!(down.events.contains(&Event::NotHomed), "{:?}", down.events);
    let back = c.advance(&homed_replies(["YES", "YES", "YES"]), ms(40));
    assert!(back.events.contains(&Event::Homed), "{:?}", back.events);
}

#[test]
fn a_cleared_alarm_says_homed_again_because_it_took_the_machines_flag() {
    let mut c = controller();
    c.link(true);
    let ms = std::time::Duration::from_millis;
    c.advance(&homed_replies(["YES", "YES", "YES"]), ms(10));
    // An end by E-stop: the controller kept its alarm word for the machine.
    c.alarm = Some("E-stop");
    let out = c.advance(&homed_replies(["YES", "YES", "YES"]), ms(20));
    let cleared = out.events.iter().position(|e| *e == Event::AlarmCleared);
    let homed = out.events.iter().position(|e| *e == Event::Homed);
    assert!(
        matches!((cleared, homed), (Some(a), Some(b)) if a < b),
        "{:?}",
        out.events
    );
}

#[test]
fn a_controller_without_the_adapter_names_no_dialect_key_so_the_app_can_grey_send() {
    let info = controller().info().unwrap();
    assert_eq!(info.dialect_keys, Some(Vec::new()));
}

fn a_job() -> Job {
    Job {
        job_id: uuid::Uuid::from_u128(7),
        name: "part".to_owned(),
        kind: curvyo_connector_core::JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Spindle),
        text: "G0 X1\n".into(),
    }
}

/// What a Start at `at` ms wrote once the gate's `replies` came, as text.
fn start_writes(c: &mut LinuxcncController, at: u64, replies: &[u8]) -> String {
    let ms = std::time::Duration::from_millis;
    let job = a_job();
    let start = ControllerCommand::Start { job_id: job.job_id };
    c.command(&start, Some(&job), ms(at));
    let out = c.advance(replies, ms(at + 10));
    String::from_utf8(out.write).unwrap()
}

#[test]
fn every_start_takes_control_first_because_another_session_may_have_taken_it_silently() {
    // F9, seen on the simulator: the operator's `set enable EMCTOO` takes control from this
    // connector without a word (`get enable` says OFF, `set mode auto` is a NAK, also after that
    // session closed); the first Start after it answered "No control of LinuxCNC".
    const ON: &[u8] = b"ESTOP OFF\r\nMACHINE ON\r\n";
    let dir = tempfile::tempdir().unwrap();
    let mut c = controller().with_runs(
        dir.path().to_path_buf(),
        Box::new(crate::settings_file::RealFs),
    );
    c.link(true);
    let first = start_writes(&mut c, 1000, ON);
    assert!(
        first.contains("set enable EMCTOO\r\nset mode auto\r\n"),
        "{first:?}"
    );
    // A Start the gate refused (machine off) must not use up the enable of the next one.
    c.run = None;
    let refused = start_writes(&mut c, 5000, b"ESTOP ON\r\nMACHINE OFF\r\n");
    assert!(!refused.contains("set "), "{refused:?}");
    c.run = None;
    let next = start_writes(&mut c, 9000, ON);
    assert!(
        next.contains("set enable EMCTOO\r\nset mode auto\r\n"),
        "{next:?}"
    );
}
