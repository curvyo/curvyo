//! The ends of a file run the double of the hub tests does not reach: unanswered steps, an end that
//! cannot be read, a refused pause.

use std::time::Duration;

use curvyo_connector_core::Event;

use super::*;

const PATH: &str = "/run/job.ngc";

fn value(name: &str, text: &str) -> Reply {
    Reply::Value(name.to_owned(), text.to_owned())
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A run taken to the point where `set run` was sent and not yet answered.
fn at_run_command() -> Run {
    let (mut run, _) = Run::begin(
        PATH.to_owned(),
        LineMap {
            entry_lines: 0,
            from_line: 1,
        },
        ms(0),
    );
    run.take(&value("ESTOP", "OFF"), ms(10));
    run.take(&value("MACHINE", "ON"), ms(10));
    run.take(&Reply::Ack("MODE".into()), ms(20));
    run.take(&value("ERROR", "OK"), ms(30));
    run.take(&Reply::Ack("OPEN".into()), ms(40));
    run.take(&value("ERROR", "OK"), ms(50));
    run.take(&value("PROGRAM", PATH), ms(60));
    run.take(&value("PROGRAM_LINE", "0"), ms(70));
    assert_eq!(run.phase, Phase::RunCmd);
    run
}

#[test]
fn a_set_run_nobody_answers_ends_interrupted_with_an_abort_never_as_not_started() {
    let mut run = at_run_command();
    let out = run.tick(ms(70) + STEP_TIMEOUT);
    assert!(out.write.contains(&"set abort".to_owned()), "{out:?}");
    assert!(
        matches!(out.events.as_slice(), [Event::JobInterrupted { .. }]),
        "{:?}",
        out.events
    );
    assert!(run.is_over());
}

#[test]
fn a_link_lost_after_set_run_ends_interrupted() {
    let mut run = at_run_command();
    let events = run.lost(ms(100));
    assert!(
        matches!(events.as_slice(), [Event::JobInterrupted { .. }]),
        "{events:?}"
    );
}

#[test]
fn a_link_lost_before_set_run_is_not_started() {
    let (mut run, _) = Run::begin(
        PATH.to_owned(),
        LineMap {
            entry_lines: 0,
            from_line: 1,
        },
        ms(0),
    );
    let events = run.lost(ms(5));
    assert!(
        matches!(events.as_slice(), [Event::StartRefused { .. }]),
        "{events:?}"
    );
}

#[test]
fn an_end_whose_estop_and_machine_reads_timed_out_is_interrupted_not_done() {
    let mut run = at_run_command();
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(300));
    let out = run.take(&value("PROGRAM_STATUS", "IDLE"), ms(900));
    assert!(!out.write.is_empty(), "the end reads are asked");
    // Only the error answers: E-stop and the machine never do.
    run.take(&value("ERROR", "OK"), ms(950));
    let out = run.tick(ms(900) + STEP_TIMEOUT);
    assert!(
        matches!(out.events.as_slice(), [Event::JobInterrupted { .. }]),
        "{:?}",
        out.events
    );
}

#[test]
fn an_end_whose_get_error_was_never_drained_is_interrupted_not_done() {
    let mut run = at_run_command();
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(300));
    run.take(&value("PROGRAM_STATUS", "IDLE"), ms(900));
    // E-stop and the machine answer, `get error` never does: the deadline ends it.
    run.take(&value("ESTOP", "OFF"), ms(950));
    run.take(&value("MACHINE", "ON"), ms(950));
    let out = run.tick(ms(900) + STEP_TIMEOUT);
    assert!(
        matches!(
            out.events.as_slice(),
            [Event::JobInterrupted { detail, .. }] if detail == END_UNKNOWN
        ),
        "{:?}",
        out.events
    );
}

#[test]
fn an_end_with_a_drained_error_and_both_reads_is_done() {
    let mut run = at_run_command();
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(300));
    run.take(&value("PROGRAM_STATUS", "IDLE"), ms(900));
    run.take(&value("ESTOP", "OFF"), ms(950));
    run.take(&value("MACHINE", "ON"), ms(950));
    let out = run.take(&value("ERROR", "OK"), ms(960));
    assert!(
        matches!(out.events.as_slice(), [Event::JobFinished { .. }]),
        "{:?}",
        out.events
    );
}

#[test]
fn a_nak_to_pause_says_no_control_and_the_run_goes_on() {
    let mut run = at_run_command();
    run.take(&Reply::Ack("RUN".into()), ms(80));
    let out = run.take(&Reply::Nak("PAUSE".into()), ms(300));
    assert!(
        matches!(
            out.events.as_slice(),
            [Event::CommandRefused { text }] if text == NO_CONTROL
        ),
        "{:?}",
        out.events
    );
    assert!(!run.is_over());
}

#[test]
fn a_pause_at_the_controllers_screen_during_the_wait_ends_the_wait_before_it_holds() {
    let mut run = at_run_command();
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(300));
    run.pin(Some(true), ms(320));
    assert_eq!(run.pin(Some(true), ms(1400)), [Event::ToolWait(true)]);
    let out = run.take(&value("PROGRAM_STATUS", "PAUSED"), ms(600));
    assert_eq!(
        out.events,
        [Event::ToolWait(false), Event::Held],
        "the machine would show Running if Held came first"
    );
}

/// A run of a whole job whose `T2 M6` is line 19, taken to RUNNING.
fn running_with_m6_at_19() -> Run {
    let mut run = at_run_command().with_m6_lines(vec![19, 40]);
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run
}

#[test]
fn the_wait_is_shown_at_the_m6_line_not_at_the_line_before_it_the_controller_reports() {
    // Seen on the simulator: the wait read PROGRAM_LINE 14, the `T2 M6` is line 19.
    let mut run = running_with_m6_at_19();
    run.take(&value("PROGRAM_LINE", "14"), ms(900));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(901));
    run.pin(Some(true), ms(1000));
    let events = run.pin(Some(true), ms(2100));
    assert!(
        matches!(
            events.as_slice(),
            [Event::Progress { line: 18, .. }, Event::ToolWait(true)]
        ),
        "{events:?}"
    );
    // The reports of the wait do not take the line back to 14.
    run.take(&value("PROGRAM_LINE", "14"), ms(2200));
    let out = run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(2201));
    assert!(out.events.is_empty(), "{:?}", out.events);
}

#[test]
fn a_wait_with_no_m6_at_or_after_the_reported_line_keeps_the_reported_line() {
    let mut run = at_run_command().with_m6_lines(vec![5]);
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_LINE", "14"), ms(900));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(901));
    run.pin(Some(true), ms(1000));
    assert_eq!(run.pin(Some(true), ms(2100)), [Event::ToolWait(true)]);
}

#[test]
fn a_pin_that_stands_true_for_less_than_a_second_is_no_wait() {
    // The stock HAL loop answers the change at once: seen for about 0.4 s at the start of a run.
    let mut run = running_with_m6_at_19();
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(300));
    assert!(run.pin(Some(true), ms(400)).is_empty());
    assert!(run.pin(Some(true), ms(700)).is_empty());
    assert!(run.pin(Some(false), ms(1000)).is_empty());
    // A new TRUE counts from its own start.
    assert!(run.pin(Some(true), ms(1300)).is_empty());
    assert!(run.pin(Some(true), ms(1900)).is_empty());
}

#[test]
fn a_wait_before_any_line_moved_is_shown_at_the_first_m6_of_the_job() {
    // Seen on the simulator: `T1 M6` is line 8 and `get program_line` said 0 until the wait.
    let mut run = at_run_command().with_m6_lines(vec![8, 19]);
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_LINE", "0"), ms(900));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(901));
    run.pin(Some(true), ms(1000));
    let events = run.pin(Some(true), ms(2100));
    assert!(
        matches!(
            events.as_slice(),
            [Event::Progress { line: 7, .. }, Event::ToolWait(true)]
        ),
        "{events:?}"
    );
}

/// A continue from job line 17 behind 12 entry lines, taken to RUNNING (the replies are those the
/// simulator gave: the baseline 0, a stale 15 right after `set run`, then the entry's line 6).
fn continue_from_17(m6_lines: Vec<u32>) -> Run {
    let (mut run, _) = Run::begin(
        PATH.to_owned(),
        LineMap {
            entry_lines: 12,
            from_line: 17,
        },
        ms(0),
    );
    run.take(&value("ESTOP", "OFF"), ms(10));
    run.take(&value("MACHINE", "ON"), ms(10));
    run.take(&Reply::Ack("MODE".into()), ms(20));
    run.take(&value("ERROR", "OK"), ms(30));
    run.take(&Reply::Ack("OPEN".into()), ms(40));
    run.take(&value("ERROR", "OK"), ms(50));
    run.take(&value("PROGRAM", PATH), ms(60));
    run.take(&value("PROGRAM_LINE", "0"), ms(70));
    run.take(&Reply::Ack("RUN".into()), ms(80));
    run.take(&value("PROGRAM_LINE", "15"), ms(200));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(201));
    run.take(&value("PROGRAM_LINE", "6"), ms(500));
    run.take(&value("PROGRAM_STATUS", "RUNNING"), ms(501));
    run.with_m6_lines(m6_lines)
}

#[test]
fn a_wait_while_the_reported_line_is_still_in_the_entry_names_the_m6_line_and_ends_the_entry() {
    // F7: the lines between the entry and the `T2 M6` (job line 19) are no motion, so the
    // controller never reported one of them; the status stayed at the restart line.
    let mut run = continue_from_17(vec![8, 19]);
    run.pin(Some(true), ms(27_000));
    let events = run.pin(Some(true), ms(28_100));
    assert!(
        matches!(
            events.as_slice(),
            [
                Event::EntryReached,
                Event::Progress { line: 18, .. },
                Event::ToolWait(true)
            ]
        ),
        "{events:?}"
    );
}
