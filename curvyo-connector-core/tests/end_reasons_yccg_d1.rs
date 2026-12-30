//! `specs/yccg-cloud` criterion 119 in the job machine (adrs §d.2.11, §d.7 A2): a stop names who
//! stopped the job, the operator's second signal and an unclean end name themselves, and the job
//! list carries the cause beside `interrupted_at`; an older app reads both messages unchanged.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::Arc;

use curvyo_connector_core::{
    Event, InterruptCause, JobKind, JobResult, ListEntry, Machine, Message, Options, Peer, Role,
    State, Uuid, restore,
};

const TEXT: &str = "G21\nG90\nG0 X0 Y0\nG1 X5 F600\n";

fn laptop() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn sha(text: &str) -> String {
    use sha2::Digest as _;
    use std::fmt::Write as _;
    sha2::Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn run(m: &mut Machine, event: Event) -> Vec<Message> {
    let mut messages = Vec::new();
    let mut queue = vec![event];
    while let Some(event) = queue.pop() {
        let out = m.handle(event);
        messages.extend(out.messages);
        queue.extend(out.follow_up);
    }
    messages
}

fn running() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    let submit = Message::SubmitJob {
        job_id: id(1),
        name: "lid.gcode".to_owned(),
        kind: JobKind::Job,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: TEXT.len() as u64,
        sha256: sha(TEXT),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    run(&mut m, Event::Message(submit, laptop()));
    let chunk = Message::JobChunk {
        job_id: id(1),
        index: 0,
        text: TEXT.to_owned(),
    };
    run(&mut m, Event::Message(chunk, laptop()));
    run(
        &mut m,
        Event::Message(Message::Start { job_id: id(1) }, laptop()),
    );
    assert_eq!(m.state(), State::Running);
    m
}

fn stopped_by(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { stopped_by, .. } => stopped_by,
        _ => None,
    }
}

fn listed(m: &Machine) -> Vec<ListEntry> {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_clients_stop_names_the_client_and_the_entry_says_stop() {
    let mut m = running();
    assert_eq!(stopped_by(&m), None, "no stopper while it runs");
    run(&mut m, Event::Message(Message::Stop, laptop()));
    assert_eq!(
        m.state(),
        State::Done {
            result: JobResult::Stopped
        }
    );
    assert_eq!(stopped_by(&m).as_deref(), Some("Laptop"));
    let entry = &listed(&m)[0];
    assert!(entry.interrupted_at.is_some());
    assert_eq!(entry.interrupt_cause, Some(InterruptCause::Stop));
}

#[test]
fn the_terminals_stop_is_named_terminal() {
    let mut m = running();
    run(&mut m, Event::Message(Message::Stop, Peer::host()));
    assert_eq!(stopped_by(&m).as_deref(), Some("terminal"));
}

#[test]
fn a_completed_or_failed_job_names_no_stopper() {
    let mut m = running();
    run(&mut m, Event::JobFinished { elapsed_ms: 5 });
    assert_eq!(
        m.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(stopped_by(&m), None);
    assert!(listed(&m).is_empty(), "a completed job is not interrupted");
}

/// The second signal: the stored list written before the stop carries `signal`, so the next
/// start does not take the end for an unclean one; the entry says `signal`.
#[test]
fn the_second_signal_is_its_own_cause_in_the_entry_and_the_stored_list() {
    let mut m = running();
    m.mark_exit_stop(InterruptCause::Signal);
    let stored = m.stored_at(true);
    let current = stored.current.as_ref().unwrap();
    assert!(current.started);
    assert_eq!(current.entry.interrupt_cause, Some(InterruptCause::Signal));
    run(&mut m, Event::Message(Message::Stop, Peer::host()));
    assert_eq!(listed(&m)[0].interrupt_cause, Some(InterruptCause::Signal));
    let texts: HashMap<Uuid, Arc<str>> = [(id(1), Arc::from(TEXT))].into_iter().collect();
    let back = restore(&stored, &texts);
    assert_eq!(back.unclean, None, "a second signal is not an unclean end");
    assert_eq!(
        back.items[0].entry.interrupt_cause,
        Some(InterruptCause::Signal)
    );
}

/// SIGKILL or a power loss: the stored list shows the job running with no cause; the next start
/// finds it `unclean` at its last recorded line, and nothing starts.
#[test]
fn a_job_found_running_at_a_start_is_unclean_at_its_last_line() {
    let m = running();
    let stored = m.stored();
    assert_eq!(stored.current.as_ref().unwrap().entry.interrupt_cause, None);
    let texts: HashMap<Uuid, Arc<str>> = [(id(1), Arc::from(TEXT))].into_iter().collect();
    let back = restore(&stored, &texts);
    let line = stored.current.as_ref().unwrap().line;
    assert_eq!(back.unclean, Some(("lid.gcode".to_owned(), line)));
    let entry = &back.items[0].entry;
    assert_eq!(entry.interrupted_at, Some(line));
    assert_eq!(entry.interrupt_cause, Some(InterruptCause::Unclean));
    let mut fresh = Machine::new(Options::default());
    fresh.restore(back.items);
    fresh.handle(Event::ControllerConnected);
    assert_eq!(fresh.state(), State::Idle, "nothing starts by itself");
    assert_eq!(
        listed(&fresh)[0].interrupt_cause,
        Some(InterruptCause::Unclean)
    );
}

/// An alarm interrupts the job with no cause of this list: the end is the alarm's (`0127`).
#[test]
fn an_alarm_names_no_interrupt_cause() {
    let mut m = running();
    run(
        &mut m,
        Event::Alarm {
            text: "Hard limit".to_owned(),
        },
    );
    let entry = &listed(&m)[0];
    assert!(entry.interrupted_at.is_some());
    assert_eq!(entry.interrupt_cause, None);
}

/// Older apps: the new fields are left out when absent, so the bytes stay as before, and a
/// message that carries them still reads for a reader that ignores unknown fields.
/// An entry as an app before slice d reads it.
#[derive(serde::Deserialize)]
struct OldEntry {
    interrupted_at: Option<u32>,
}

#[test]
fn the_new_fields_are_additive_on_the_wire() {
    let mut m = running();
    let before = serde_json::to_string(&m.status()).unwrap();
    assert!(!before.contains("stopped_by"));
    run(&mut m, Event::Message(Message::Stop, laptop()));
    let status = serde_json::to_value(m.status()).unwrap();
    assert_eq!(status["stopped_by"], "Laptop");
    let list = serde_json::to_value(m.job_list()).unwrap();
    assert_eq!(list["waiting"][0]["interrupt_cause"], "stop");
    // The shape an app before slice d knows: a reader with only the old fields of an entry.
    let old: OldEntry = serde_json::from_value(list["waiting"][0].clone()).unwrap();
    assert!(old.interrupted_at.is_some());
    // A status of a connector before slice d reads with none.
    let mut older = status.clone();
    older.as_object_mut().unwrap().remove("stopped_by");
    let back: Message = serde_json::from_value(older).unwrap();
    assert!(matches!(
        back,
        Message::Status {
            stopped_by: None,
            ..
        }
    ));
}
