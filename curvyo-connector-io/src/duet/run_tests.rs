//! The run on its own (pure): the gate, the end, the Stop before anything ran.

use std::time::Duration;

use curvyo_connector_core::Event;

use super::http::{Req, Response};
use super::run::{JOB_FILE, Run};

const T0: Duration = Duration::ZERO;

fn json(body: &str) -> Response {
    Response {
        code: 200,
        close: false,
        body: body.as_bytes().to_vec(),
    }
}

fn status(word: &str) -> Response {
    json(&format!(r#"{{"result":"{word}"}}"#))
}

fn job(pos: usize, last: Option<&str>, cancelled: bool) -> Response {
    let name = last.map_or(String::new(), |n| format!(r#""lastFileName":"{n}","#));
    json(&format!(
        r#"{{"result":{{"filePosition":{pos},{name}"lastFileAborted":false,"lastFileCancelled":{cancelled}}}}}"#
    ))
}

/// Drives a run through the gate, the upload, the read-back and `M32` to the first poll.
fn started(text: &str) -> Run {
    let mut run = Run::begin(text, None, T0);
    assert_eq!(run.next(T0), Some(Req::Model("state.status")));
    run.answer(&Req::Model("state.status"), &status("idle"), T0);
    assert_eq!(run.next(T0), Some(Req::Model("job")));
    run.answer(&Req::Model("job"), &job(0, None, false), T0);
    let upload = run.next(T0).unwrap();
    assert!(
        matches!(&upload, Req::Upload { name, body } if name == JOB_FILE && body == text.as_bytes())
    );
    run.answer(&upload, &json(r#"{"err":0}"#), T0);
    let download = run.next(T0).unwrap();
    run.answer(
        &download,
        &Response {
            code: 200,
            close: false,
            body: text.as_bytes().to_vec(),
        },
        T0,
    );
    let m32 = run.next(T0).unwrap();
    assert_eq!(m32, Req::Gcode(format!("M32 \"{JOB_FILE}\"")));
    run.answer(&m32, &json(r#"{"buff":240}"#), T0);
    run
}

fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn s3j_c11_a_board_that_is_not_idle_is_not_started_and_nothing_is_uploaded() {
    for (word, text) in [
        ("processing", "The Duet is busy: processing"),
        ("halted", "Duet is halted"),
    ] {
        let mut run = Run::begin("G0 X1\n", None, T0);
        let req = run.next(T0).unwrap();
        let events = run.answer(&req, &status(word), T0);
        assert_eq!(
            events,
            vec![Event::StartRefused {
                text: text.to_owned()
            }]
        );
        assert!(run.is_over() && run.next(at(1_000)).is_none());
    }
}

#[test]
fn s3j_c12_done_needs_idle_after_processing_the_file_named_and_neither_aborted_nor_cancelled() {
    for (last, cancelled, done) in [
        (Some(JOB_FILE), false, true),
        (Some(JOB_FILE), true, false),
        (Some("0:/gcodes/other.g"), false, false),
        (None, false, false),
    ] {
        let mut run = started("G0 X1\n");
        run.answer(&Req::Model("state.status"), &status("processing"), at(100));
        // Starting hands over to Running at the first non-idle status; the next status is idle.
        let mut events = Vec::new();
        events.extend(run.answer(&Req::Model("state.status"), &status("idle"), at(200)));
        events.extend(run.answer(&Req::Reply, &json(""), at(210)));
        events.extend(run.answer(&Req::Model("job"), &job(6, last, cancelled), at(220)));
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. })),
            done,
            "{last:?} {cancelled}: {events:?}"
        );
        assert!(run.is_over(), "{last:?} {cancelled}: {events:?}");
        assert!(
            done || events
                .iter()
                .any(|e| matches!(e, Event::JobInterrupted { .. })),
            "{events:?}"
        );
    }
}

#[test]
fn s3j_c12_an_error_reply_during_the_run_is_never_done_even_when_the_board_ends_idle() {
    let mut run = started("G0 X1\n");
    run.answer(&Req::Model("state.status"), &status("processing"), at(100));
    run.answer(&Req::Reply, &json("Error: Bad thing\n"), at(150));
    // The Stop runs: `M25` is the next request, `M0` once paused, the end is interrupted.
    assert_eq!(run.next(at(150)), Some(Req::Gcode("M25".into())));
    run.answer(&Req::Gcode("M25".into()), &json("{}"), at(160));
    let mut events = run.answer(&Req::Model("state.status"), &status("paused"), at(170));
    assert_eq!(run.next(at(170)), Some(Req::Gcode("M0".into())));
    events.extend(run.answer(&Req::Model("state.status"), &status("idle"), at(190)));
    let detail = events.iter().find_map(|e| match e {
        Event::JobInterrupted { detail, .. } => Some(detail.clone()),
        _ => None,
    });
    assert_eq!(detail.as_deref(), Some("Failed at line 1: Bad thing"));
}

#[test]
fn s3j_c12_stop_before_the_upload_ran_sends_nothing_and_a_start_that_never_shows_processing_is_refused()
 {
    let mut run = Run::begin("G0 X1\n", None, T0);
    assert_eq!(run.stop(T0), vec![Event::StoppedBeforeStart]);
    assert!(run.next(at(500)).is_none());
    let mut run = started("G0 X1\n");
    assert!(run.tick(at(4_000)).is_empty());
    assert_eq!(
        run.tick(at(6_000)),
        vec![Event::StartRefused {
            text: "The Duet did not start the file".to_owned()
        }]
    );
}
