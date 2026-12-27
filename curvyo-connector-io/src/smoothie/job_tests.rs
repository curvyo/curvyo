//! The run of a job, pure: replies in, bytes and events out (S3j-C3 to C5, C8).
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use curvyo_connector_core::Event;

use super::job::{Out, QUIET, Reply, Run};
use super::stream::Stream;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn text(out: &Out) -> String {
    String::from_utf8_lossy(&out.write).into_owned()
}

fn begun(job: &str, entry: &[&str], from: u32) -> (Run, Duration) {
    let entry: Vec<String> = entry.iter().map(|l| (*l).to_owned()).collect();
    let stream = Stream::new(job, &entry, from).unwrap();
    let (run, out) = Run::begin(stream, ms(0));
    assert_eq!(out.write, b"?", "the first thing sent is the status");
    (run, ms(0))
}

fn idle() -> Reply {
    Reply::parse("<Idle|MPos:0.0000,0.0000,0.0000|WPos:0,0,0|F:0.0>")
}

/// Opens the gate and answers `n` lines.
fn started(run: &mut Run, n: usize) {
    let out = run.take(&idle(), ms(10));
    assert!(!out.write.is_empty());
    for _ in 0..n {
        run.take(&Reply::Ok, ms(20));
    }
}

#[test]
fn s3j_c3_replies_are_read_by_their_first_word() {
    assert_eq!(Reply::parse("ok"), Reply::Ok);
    assert_eq!(Reply::parse("OK\r"), Reply::Ok);
    assert_eq!(
        Reply::parse("error:Unsupported command"),
        Reply::Error("Unsupported command".to_owned())
    );
    assert_eq!(Reply::parse("!!"), Reply::Halt);
    assert_eq!(Reply::parse("ALARM: Hard limit"), Reply::Halt);
    assert_eq!(
        Reply::parse("<Run|MPos:1,2,3>"),
        Reply::Status("Run".to_owned())
    );
    assert_eq!(Reply::parse("okay then"), Reply::Other);
}

#[test]
fn s3j_c3_one_line_is_in_flight_and_the_next_goes_with_the_ok() {
    let (mut run, _) = begun("G21\nG0 X1\nG0 X2\n", &[], 1);
    let out = run.take(&idle(), ms(10));
    assert_eq!(text(&out), "G21\r\n");
    // Nothing else goes while the line is unanswered, whatever else the board says.
    assert!(run.take(&Reply::Other, ms(20)).write.is_empty());
    assert!(run.tick(ms(100)).write.is_empty());
    let out = run.take(&Reply::Ok, ms(30));
    assert_eq!(text(&out), "G0 X1\r\n");
    assert!(matches!(out.events[0], Event::Progress { line: 1, .. }));
}

#[test]
fn s3j_c3_the_last_ok_is_not_done_only_idle_after_it_is() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    started(&mut run, 2);
    // Every line is answered: the run asks `?` and is not done.
    let out = run.tick(ms(400));
    assert_eq!(out.write, b"?");
    assert!(out.events.is_empty());
    assert!(
        run.take(&Reply::Status("Run".to_owned()), ms(410))
            .events
            .is_empty()
    );
    assert!(!run.is_over());
    let out = run.take(&idle(), ms(700));
    assert!(matches!(out.events[..], [Event::JobFinished { .. }]));
    assert!(run.is_over());
}

#[test]
fn s3j_c3_an_error_ends_interrupted_only_after_idle_with_the_text_and_the_line() {
    let (mut run, _) = begun("G21\nG0 X1\nG0 X2\n", &[], 1);
    started(&mut run, 1);
    let out = run.take(&Reply::parse("error:Bad word"), ms(30));
    assert!(
        out.events.is_empty(),
        "the board may still run what it queued"
    );
    assert!(!run.is_over());
    let out = run.take(&idle(), ms(300));
    let [Event::JobInterrupted { detail, .. }] = &out.events[..] else {
        panic!("{:?}", out.events)
    };
    assert_eq!(detail, "Failed at line 2: Bad word");
}

#[test]
fn s3j_c3_a_halt_ends_the_job_at_once_with_an_alarm_and_a_reset() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    started(&mut run, 1);
    let out = run.take(&Reply::Halt, ms(40));
    assert!(out.halted);
    assert!(matches!(
        &out.events[..],
        [
            Event::JobInterrupted { .. },
            Event::Alarm { .. },
            Event::ControllerReset
        ]
    ));
    assert!(run.is_over());
}

#[test]
fn s3j_c3_a_start_on_a_busy_or_halted_board_is_refused_by_its_state() {
    for (reply, words) in [
        (Reply::Halt, "Smoothieware is halted (!!)"),
        (Reply::Status("Alarm".into()), "Smoothieware is halted (!!)"),
        (Reply::Status("Run".into()), "Controller state: Run"),
    ] {
        let (mut run, _) = begun("G21\n", &[], 1);
        let out = run.take(&reply, ms(10));
        assert_eq!(
            out.events,
            vec![Event::StartRefused {
                text: words.to_owned()
            }]
        );
        assert!(out.write.is_empty());
    }
    let (mut run, _) = begun("G21\n", &[], 1);
    let out = run.tick(ms(5_000));
    assert!(matches!(out.events[..], [Event::StartRefused { .. }]));
}

#[test]
fn s3j_c4_pause_waits_for_the_line_in_flight_then_for_idle_and_resume_goes_on() {
    let (mut run, _) = begun("G21\nG0 X1\nG0 X2\n", &[], 1);
    run.take(&idle(), ms(10));
    let out = run.pause();
    assert_eq!(out.events, vec![Event::PauseDraining]);
    // The ok of the line in flight does not send the next one; the board is asked.
    let out = run.take(&Reply::Ok, ms(20));
    assert_eq!(out.write, b"?");
    assert!(out.events.iter().all(|e| !matches!(e, Event::Held)));
    let out = run.take(&Reply::Status("Run".into()), ms(30));
    assert!(out.events.is_empty());
    let out = run.take(&idle(), ms(300));
    assert_eq!(out.events, vec![Event::Held]);
    // Nothing goes while paused.
    assert!(run.tick(ms(2_000)).write.is_empty());
    let out = run.resume(ms(3_000));
    assert_eq!(out.events, vec![Event::Resumed]);
    assert_eq!(text(&out), "G0 X1\r\n");
}

#[test]
fn s3j_c4_a_pause_taken_back_before_it_is_reached_never_holds() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    run.take(&idle(), ms(10));
    run.pause();
    assert!(run.resume(ms(15)).events.is_empty());
    let out = run.take(&Reply::Ok, ms(20));
    assert_eq!(text(&out), "G0 X1\r\n");
}

#[test]
fn s3j_c4_stop_of_a_paused_job_is_m5_and_no_halt() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    started(&mut run, 1);
    run.pause();
    // (Paused was asked with a line in flight: the second line's ok drains.)
    run.take(&Reply::Ok, ms(30));
    run.take(&idle(), ms(300));
    let out = run.stop(ms(400));
    assert_eq!(text(&out), "M5\r\n");
    assert!(out.events.is_empty() && !out.quiet);
    let out = run.take(&Reply::Ok, ms(450));
    assert_eq!(out.events, vec![Event::Stopped]);
    assert!(run.is_over());
}

#[test]
fn s3j_c4_stop_while_moving_is_ctrl_x_then_m999_and_the_position_is_lost() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    run.take(&idle(), ms(10));
    let out = run.stop(ms(20));
    assert_eq!(out.write, b"\x18M999\r\n");
    assert_eq!(out.events, vec![Event::Stopped, Event::ControllerReset]);
    assert!(out.quiet);
    assert!(QUIET > Duration::ZERO);
    assert!(run.is_over());
}

#[test]
fn s3j_c5_the_pause_word_is_not_sent_the_job_holds_before_it_and_resume_goes_on_after_it() {
    let (mut run, _) = begun("G21\nM600\nG0 X1\n", &[], 1);
    started(&mut run, 1);
    let out = run.tick(ms(400));
    assert_eq!(out.write, b"?");
    let out = run.take(&idle(), ms(410));
    assert!(matches!(
        out.events[..],
        [Event::Progress { line: 1, .. }, Event::ChangeHeld]
    ));
    assert!(out.write.is_empty(), "M600 is never sent");
    let out = run.resume(ms(1_000));
    assert!(matches!(
        out.events[..],
        [Event::Progress { line: 2, .. }, Event::Resumed]
    ));
    assert_eq!(text(&out), "G0 X1\r\n");
}

#[test]
fn s3j_c8_the_entry_runs_first_then_the_board_is_idle_then_the_job_from_its_line() {
    let (mut run, _) = begun("G21\nG0 X1\nG0 X2\n", &["G0 Z5", "G0 X2"], 3);
    let out = run.take(&idle(), ms(10));
    assert_eq!(text(&out), "G0 Z5\r\n");
    let out = run.take(&Reply::Ok, ms(20));
    assert_eq!(text(&out), "G0 X2\r\n");
    assert!(out.events.is_empty(), "entry lines are no job lines");
    let out = run.take(&Reply::Ok, ms(30));
    assert_eq!(out.write, b"?");
    // The head arrives (Idle), the machine is told, and the job goes on from its line.
    let out = run.take(&idle(), ms(300));
    assert_eq!(out.events, vec![Event::EntryReached]);
    assert_eq!(text(&out), "G0 X2\r\n");
    let out = run.take(&Reply::Ok, ms(310));
    assert!(matches!(out.events[0], Event::Progress { line: 3, .. }));
}

#[test]
fn s3j_c3_a_line_never_answered_and_a_lost_link_end_the_job_interrupted() {
    let (mut run, _) = begun("G21\nG0 X1\n", &[], 1);
    run.take(&idle(), ms(10));
    let out = run.tick(Duration::from_secs(200));
    let [Event::JobInterrupted { detail, .. }] = &out.events[..] else {
        panic!("{:?}", out.events)
    };
    assert_eq!(detail, "Failed at line 1: Smoothieware did not answer");
    let (mut run, _) = begun("G21\n", &[], 1);
    run.take(&idle(), ms(10));
    let out = run.lost(ms(50));
    assert!(matches!(
        &out.events[..],
        [Event::JobInterrupted { detail, .. }] if detail.contains("Lost the link to Smoothieware")
    ));
}
