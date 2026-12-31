use super::*;
use uuid::Uuid;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn start(c: &mut FakeController, lines: u32, at: Duration) {
    c.take(
        &ControllerCommand::Start {
            job_id: Uuid::nil(),
        },
        lines,
        at,
    );
}

fn lines_of(events: &[Event]) -> Option<u32> {
    events.iter().rev().find_map(|e| match e {
        Event::Progress { line, .. } => Some(*line),
        _ => None,
    })
}

#[test]
fn it_streams_at_the_set_pace_and_finishes() {
    let mut c = FakeController::new(20, None);
    start(&mut c, 3, ms(1000));
    assert_eq!(c.run_until(ms(1049)), Vec::new());
    assert_eq!(lines_of(&c.run_until(ms(1050))), Some(1));
    assert_eq!(lines_of(&c.run_until(ms(1100))), Some(2));
    let end = c.run_until(ms(1150));
    assert_eq!(lines_of(&end), Some(3));
    assert_eq!(end.last(), Some(&Event::JobFinished { elapsed_ms: 150 }));
    assert_eq!(c.run_until(ms(5000)), Vec::new());
}

#[test]
fn pause_holds_the_count_and_resume_continues_from_the_same_line() {
    let mut c = FakeController::new(20, None);
    start(&mut c, 100, ms(0));
    assert_eq!(lines_of(&c.run_until(ms(500))), Some(10));
    c.take(&ControllerCommand::Pause, 0, ms(500));
    assert_eq!(c.run_until(ms(9000)), Vec::new());
    c.take(&ControllerCommand::Resume, 0, ms(9000));
    assert_eq!(lines_of(&c.run_until(ms(9050))), Some(11));
}

#[test]
fn stop_ends_the_stream() {
    let mut c = FakeController::new(20, None);
    start(&mut c, 100, ms(0));
    c.run_until(ms(200));
    c.take(&ControllerCommand::Stop, 0, ms(200));
    assert_eq!(c.run_until(ms(2000)), Vec::new());
}

#[test]
fn an_alarm_at_a_line_stops_the_stream_by_itself() {
    let mut c = FakeController::new(20, Some(5));
    start(&mut c, 100, ms(0));
    let events = c.run_until(ms(2000));
    assert_eq!(lines_of(&events), Some(5));
    assert_eq!(
        events.last(),
        Some(&Event::Alarm {
            text: alarm_text(5)
        })
    );
    assert_eq!(c.run_until(ms(4000)), Vec::new());
}

#[test]
fn an_empty_job_finishes_at_once() {
    let mut c = FakeController::new(20, None);
    start(&mut c, 0, ms(0));
    assert_eq!(
        c.run_until(ms(1)),
        vec![Event::JobFinished { elapsed_ms: 1 }]
    );
}

#[test]
fn home_takes_two_seconds_of_the_passed_time() {
    let mut c = FakeController::new(20, None);
    c.take(&ControllerCommand::Home, 0, ms(1000));
    assert_eq!(c.run_until(ms(2999)), Vec::new());
    // The head's position follows every homing (`specs/0118` 2e: the restart needs it).
    assert_eq!(c.run_until(ms(3000))[0], Event::Homed);
    assert_eq!(c.run_until(ms(9000)), Vec::new(), "homed once");
}

#[test]
fn stop_during_home_cancels_it() {
    let mut c = FakeController::new(20, None);
    c.take(&ControllerCommand::Home, 0, ms(0));
    c.run_until(ms(500));
    c.take(&ControllerCommand::Stop, 0, ms(500));
    assert_eq!(c.run_until(ms(5000)), Vec::new());
}

#[test]
fn home_after_its_alarm_ends_in_homed() {
    let mut c = FakeController::new(20, Some(2));
    start(&mut c, 10, ms(0));
    let events = c.run_until(ms(1000));
    assert!(matches!(events.last(), Some(Event::Alarm { .. })));
    c.take(&ControllerCommand::Home, 0, ms(1000));
    assert_eq!(c.run_until(ms(3000))[0], Event::Homed);
}

#[test]
fn it_reports_itself_without_a_position() {
    let info = FakeController::new(20, None).info().unwrap();
    assert_eq!(info.name, "Fake controller");
    assert_eq!(info.firmware, "curvyo-fake 0");
}
