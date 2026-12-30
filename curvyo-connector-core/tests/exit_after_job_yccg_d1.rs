//! `specs/yccg-cloud` criterion 124 a in the job machine: after a first termination signal the
//! running job goes on, Pause, Resume and Stop work, a new job, another start and run next are
//! refused with the connector's words, and the status says so.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    EXITS_AFTER_JOB, ErrorCode, Event, JobKind, Machine, Message, Options, Peer, Role, State, Uuid,
};

const TEXT: &str = "G21\nG90\nG0 X0 Y0\n";

fn owner() -> Peer {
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

fn send(m: &mut Machine, n: u128) -> Vec<Message> {
    let submit = Message::SubmitJob {
        job_id: id(n),
        name: format!("j{n}.gcode"),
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
    let mut answers = run(m, Event::Message(submit, owner()));
    let chunk = Message::JobChunk {
        job_id: id(n),
        index: 0,
        text: TEXT.to_owned(),
    };
    answers.extend(run(m, Event::Message(chunk, owner())));
    answers
}

fn refused(messages: &[Message]) -> bool {
    messages.iter().any(|m| {
        matches!(m, Message::Error { code: ErrorCode::WrongState, message } if message == EXITS_AFTER_JOB)
    })
}

fn exit_flag(m: &Machine) -> bool {
    matches!(
        m.status(),
        Message::Status {
            exit_after_job: true,
            ..
        }
    )
}

#[test]
fn after_a_first_signal_the_job_runs_on_and_nothing_new_starts() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    send(&mut m, 1);
    run(
        &mut m,
        Event::Message(Message::Start { job_id: id(1) }, owner()),
    );
    send(&mut m, 2);
    run(
        &mut m,
        Event::Message(
            Message::SetRunNext {
                job_id: id(2),
                on: true,
            },
            owner(),
        ),
    );
    assert_eq!(m.state(), State::Running);
    assert!(!exit_flag(&m));
    let out = m.exit_after_job();
    assert!(matches!(
        out.messages.last(),
        Some(Message::Status {
            exit_after_job: true,
            state: State::Running,
            ..
        })
    ));
    assert!(m.exits_after_job());
    // A new job and a start of a waiting one are refused with the words.
    assert!(refused(&send(&mut m, 3)));
    assert!(refused(&run(
        &mut m,
        Event::Message(Message::Start { job_id: id(2) }, owner())
    )));
    // Pause and Resume still work on the running job.
    run(&mut m, Event::Message(Message::Pause, owner()));
    assert_eq!(m.state(), State::Paused);
    run(
        &mut m,
        Event::Message(Message::Resume { skip_addons: false }, owner()),
    );
    assert_eq!(m.state(), State::Running);
    // The job ends; run next does not start the flagged job.
    run(&mut m, Event::JobFinished { elapsed_ms: 5 });
    assert!(matches!(m.state(), State::Done { .. }));
    assert_eq!(m.held_job().unwrap().job_id, id(1));
    assert!(exit_flag(&m));
}

#[test]
fn stop_still_ends_the_job_after_a_first_signal() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    send(&mut m, 1);
    run(
        &mut m,
        Event::Message(Message::Start { job_id: id(1) }, owner()),
    );
    m.exit_after_job();
    run(&mut m, Event::Message(Message::Stop, owner()));
    assert!(matches!(m.state(), State::Done { .. }));
}
