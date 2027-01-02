//! `specs/bkdk-canonical-machine-interface` S1b-C30 and S1b-C31: Send job... (a file from disk)
//! sends a file whose first line that is not blank and not `%` begins with `(curvyo canonical` as
//! the format `rs274ngc`, and every other file as G-code as before. The hand-written
//! `hello_mill.ngc` streams the text of its `mill-grbl` golden to the virtual GRBL.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::virtual_pty::connected_with;
use common::{WAIT, wait_state};
use curvyo_connector_core::{JobResult, Message, RejectReason, State};
use curvyo_connector_io::job_send::SendError;

const HELLO: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/hello_mill.ngc");
const GOLDEN: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/hello_mill.mill-grbl.gcode");

fn deadline() -> Instant {
    Instant::now() + WAIT
}

/// The lines of `text` as the GRBL streamer sends them: no comments, no blank lines, no spaces, and
/// no status requests (`?`) between the bytes. The `M0` of a manual change is the connector's
/// pause, which it holds and never sends.
fn streamed(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| {
            l.chars()
                .filter(|c| !c.is_whitespace() && *c != '?')
                .collect::<String>()
        })
        .filter(|l| !l.is_empty() && !l.starts_with('(') && l != "M0")
        .collect()
}

#[test]
fn s1b_c30_hello_mill_is_sent_as_canonical_and_streams_the_mill_grbl_golden() {
    connected_with(true, |c, pty, _| {
        let sent = c
            .send_file_text("hello_mill.ngc", HELLO, deadline())
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
        // the manual change of the golden pauses at its `M0`
        wait_state(c, State::Paused);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let end = common::wait_for(c, |s| matches!(common::state_of(s), State::Done { .. }));
        assert_eq!(
            common::state_of(&end),
            State::Done {
                result: JobResult::Completed
            }
        );
        let received = String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned();
        let mut on_the_wire = streamed(&received);
        drop_repeated_identify(&mut on_the_wire);
        // the whole wire from its first byte, as the C12 test: the soft reset and the connector's
        // two queries, then the golden, nothing before it and nothing after it
        let mut expected = vec!["\u{18}$I".to_owned(), "$$".to_owned()];
        expected.extend(streamed(GOLDEN));
        assert_eq!(on_the_wire, expected, "the whole wire");
    });
}

/// A banner that arrives late makes the identification ask `$I` once more (a restart it allows,
/// `Identify` `MAX_RESTARTS`): the repeat is the connector's own, not the file's.
fn drop_repeated_identify(wire: &mut Vec<String>) {
    while wire.get(1).is_some_and(|l| l == "$I") {
        wire.remove(1);
    }
}

/// Stores `header` as the mill-grbl section's header on `base`; the base the connector answers.
fn store_header(
    c: &mut curvyo_connector_io::client::Connection,
    header: &str,
    base: Option<&str>,
) -> String {
    c.send(&Message::SetMachineConfig {
        config: serde_json::json!({
            "format": 1,
            "spindle": { "dialect": "mill-grbl", "header": [header] }
        }),
        base: base.map(str::to_owned),
    })
    .unwrap();
    loop {
        match c.recv_message(deadline()).unwrap() {
            Message::MachineConfig {
                base: Some(base), ..
            } => return base,
            Message::Error { .. } => panic!("the config was refused"),
            _ => {}
        }
    }
}

/// S1b-C12 over the service, coverage gap 3: owner A stores a header, owner B stores another on
/// the base A's store made, and a job sent after that streams B's header and never A's.
#[test]
fn s1b_c12_a_job_sent_after_a_second_store_streams_the_second_header() {
    connected_with(true, |c, pty, _| {
        let base = store_header(c, "G4 P0.1", None);
        let _ = store_header(c, "G4 P0.2", Some(&base));
        let sent = c
            .send_file_text("hello_mill.ngc", HELLO, deadline())
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
        wait_state(c, State::Paused);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        common::wait_for(c, |s| matches!(common::state_of(s), State::Done { .. }));
        let received = String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned();
        let mut wire = streamed(&received);
        drop_repeated_identify(&mut wire);
        assert!(!wire.iter().any(|l| l == "G4P0.1"), "{wire:?}");
        // the whole wire: the soft reset and the connector's two queries, then the golden with B's header line after
        // the preamble's `G21 G90 G17 G94`
        let mut expected = vec!["\u{18}$I".to_owned(), "$$".to_owned()];
        for line in streamed(GOLDEN) {
            let preamble = line == "G21G90G17G94";
            expected.push(line);
            if preamble {
                expected.push("G4P0.2".to_owned());
            }
        }
        assert_eq!(
            wire, expected,
            "the second header, and nothing of the first"
        );
    });
}

/// S1b-C30: a canonical file the connector cannot read is refused by the app, in its words, with
/// nothing sent and never as G-code; one the connector's parser refuses comes back in its words.
#[test]
fn s1b_c30_a_canonical_file_that_is_refused_shows_the_words_and_holds_nothing() {
    connected_with(true, |c, pty, _| {
        let before = pty.received.lock().unwrap().len();
        let newer = HELLO.replacen("canonical 1 spindle", "canonical 3 spindle", 1);
        let Err(SendError::RejectedSaying(reason, words)) =
            c.send_file_text("newer.ngc", &newer, deadline())
        else {
            panic!("the app refuses a version the connector does not read");
        };
        assert_eq!(reason, RejectReason::NotCanonical);
        assert_eq!(words, "Line 1: canonical 3 needs a newer connector");
        // a file the connector's parser refuses: its line and word
        let bad = HELLO.replacen("G21 G90", "G20 G90", 1);
        let Err(SendError::RejectedSaying(reason, words)) =
            c.send_file_text("bad.ngc", &bad, deadline())
        else {
            panic!("the connector refuses a word the subset does not take");
        };
        assert_eq!(reason, RejectReason::NotCanonical);
        assert!(words.starts_with("Line 3: G20"), "{words}");
        assert_eq!(
            pty.received.lock().unwrap().len(),
            before,
            "no byte went to the machine"
        );
    });
}

/// S1b-C31: a file whose first line that is not blank and not `%` is not the E1 line is G-code as
/// before, a `(curvyo canonical ...)` comment further down included.
#[test]
fn s1b_c31_a_file_with_an_e1_line_further_down_is_sent_as_gcode() {
    connected_with(true, |c, pty, _| {
        let text = "G21\n(curvyo canonical 1 spindle)\nG0 Z5\nM5\n";
        let sent = c.send_file_text("plain.nc", text, deadline()).unwrap();
        assert_eq!(sent.lines, 4, "the file's own lines, as before");
        wait_state(c, State::Ready);
        c.send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
        let end = common::wait_for(c, |s| matches!(common::state_of(s), State::Done { .. }));
        assert_eq!(
            common::state_of(&end),
            State::Done {
                result: JobResult::Completed
            }
        );
        let received = String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned();
        let mut wire = streamed(&received);
        drop_repeated_identify(&mut wire);
        assert_eq!(
            wire,
            ["\u{18}$I", "$$", "G21", "G0Z5", "M5"],
            "the whole wire: the soft reset and the connector's two queries and the file's own lines, nothing added"
        );
    });
}

/// S1b-C20: the tool table a client announces names the tools in the translation: the change
/// pause reads the tool's name where a file with no table reads `T2`.
#[test]
fn s1b_c20_the_announced_tools_name_the_change_pause() {
    use curvyo_connector_core::{Dialect, JobKind, JobMode, JobShape, JobTool};
    connected_with(true, |c, _pty, state| {
        let tool = |number, name: &str| JobTool {
            number,
            name: Some(name.to_owned()),
            description: Some(name.to_owned()),
            rpm: None,
        };
        let shape = JobShape {
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: Some(JobMode::Spindle),
        };
        let id = curvyo_connector_io::job_send::new_job_id().unwrap();
        let tools = [tool(1, "Flat 6 mm"), tool(2, "Drill 3 mm")];
        c.send_measured(
            id,
            (shape, None, &tools),
            "hello_mill.ngc",
            HELLO,
            deadline(),
        )
        .unwrap();
        wait_state(c, State::Ready);
        // the connector stores the translated text it streams
        let held = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(state, "jobs"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "gcode"))
            .expect("the held job is stored");
        let text = std::fs::read_to_string(held).unwrap();
        assert!(text.contains("(Tool change: T2 Drill 3 mm)"), "{text}");
        assert!(text.contains("(T1: Flat 6 mm)"), "{text}");
    });
}

/// The plate change of `grbl_continue_bkdk_s1b.rs`: `G53` moves and a probe at the second tool.
fn plate_config() -> serde_json::Value {
    serde_json::json!({"format": 1, "spindle": {
        "dialect": "mill-grbl",
        "change": {
            "safe_z_mm": -5.0,
            "change_at_mm": [-10.0, -10.0],
            "spin_down_s": 3.0,
            "measure": {"plate": {"at_mm": [-30.0, -30.0], "thickness_mm": 10.0}},
            "probe_feed_mm_min": 50.0,
            "max_probe_travel_mm": 45.0,
            "route_mm": []
        }
    }})
}

/// What a machine that holds `config` translates `text` to, as the text it holds.
fn translated_by_core(config: &serde_json::Value, text: &str) -> String {
    use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig};
    use curvyo_connector_core::{
        Dialect, Event, JobKind, JobMode, Machine, Options, Peer, Role, machine_config,
    };
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(Family::Grbl);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    let read = machine_config::read(config).unwrap();
    let (file, _) = machine_config::file_text(&read).unwrap();
    let base = Sha256::digest(file.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    m.set_machine_config(Some(StoredConfig { config: read, base }));
    let sha = Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    let owner = Peer::new("Laptop", Role::Owner);
    let id = uuid::Uuid::from_u128(1);
    m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id,
            name: "j.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha,
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        owner.clone(),
    ));
    m.handle(Event::Message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.to_owned(),
        },
        owner,
    ));
    m.held_job().expect("the job is held").text.to_string()
}

/// S1b-C20 over the service: a stored change description is on the wire from the first byte, the
/// probe and `G53` moves of the plate in place of the manual pause, and that is what the core
/// translates the same file to.
#[test]
fn s1b_c20_a_stored_change_description_is_on_the_wire() {
    connected_with(true, |c, pty, _| {
        let config = plate_config();
        c.send(&Message::SetMachineConfig {
            config: config.clone(),
            base: None,
        })
        .unwrap();
        loop {
            match c.recv_message(deadline()).unwrap() {
                Message::MachineConfig { base: Some(_), .. } => break,
                Message::Error { .. } => panic!("the config was refused"),
                _ => {}
            }
        }
        let sent = c
            .send_file_text("hello_mill.ngc", HELLO, deadline())
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
        // the plate asks to fit the probe clip, then runs its probe and the rest
        wait_state(c, State::Paused);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let end = common::wait_for(c, |s| {
            matches!(common::state_of(s), State::Done { .. } | State::Alarm)
        });
        // the virtual machine has no plate: its probe finds nothing and the controller alarms,
        // after the whole wire up to the probe line
        let Message::Status { alarm, .. } = &end else {
            panic!("{end:?}")
        };
        assert_eq!(alarm.as_deref(), Some("Probe did not touch (alarm 5)"));
        // the reset follows the alarm on the wire, so it may arrive after the status that reports it
        let until = deadline();
        let received = loop {
            let received = String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned();
            let after_probe = received.rsplit("G38.2").next().unwrap_or_default();
            if after_probe.contains('\u{18}') || Instant::now() > until {
                break received;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let mut wire = streamed(&received);
        drop_repeated_identify(&mut wire);
        let expected = streamed(&translated_by_core(&config, HELLO));
        assert!(
            expected.iter().any(|l| l.starts_with("G53")),
            "the description writes G53 moves: {expected:?}"
        );
        assert!(
            expected.iter().any(|l| l.contains("G38.2")),
            "the description writes the probe: {expected:?}"
        );
        let mut whole = vec!["\u{18}$I".to_owned(), "$$".to_owned()];
        whole.extend(expected);
        assert!(wire.iter().any(|l| l.starts_with("G53")), "{wire:?}");
        assert!(
            wire.iter().any(|l| l.contains("G38.2")),
            "{wire:?} after {end:?}"
        );
        let probe = whole.iter().position(|l| l.contains("G38.2")).unwrap();
        // after the probe's alarm the connector soft-resets the controller: that is its own byte
        assert_eq!(
            wire[..=probe],
            whole[..=probe],
            "the wire is the translation up to the probe"
        );
        assert_eq!(
            wire[probe + 1..],
            ["\u{18}"],
            "then the reset after the alarm"
        );
    });
}
