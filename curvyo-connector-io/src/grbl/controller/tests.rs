use super::*;
use crate::grbl::identify::RESET;

/// A start that reaches the controller while a settings write is in flight ends as a failed
/// job, not silently, and no byte of the job goes out.
#[test]
fn a_start_during_a_settings_write_fails_visibly_and_streams_nothing() {
    use curvyo_connector_core::{Dialect, Job, JobKind, JobMode};
    let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO);
    c.identify = None;
    c.state = "Idle".to_owned();
    c.settings.set(32, "1");
    c.out.clear();
    c.write_settings(&[]);
    let sent_by_write = std::mem::take(&mut c.out);
    assert_eq!(sent_by_write, b"$$\n");
    let job = Job {
        job_id: curvyo_connector_core::Uuid::nil(),
        name: "a.gcode".to_owned(),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        text: "G21\nG1 X5 F300 S100\n".into(),
    };
    let events = c.command(
        &ControllerCommand::Start { job_id: job.job_id },
        Some(&job),
        Duration::ZERO,
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::JobFailedWith { .. })),
        "{events:?}"
    );
    assert!(c.stream.is_none());
    assert!(c.out.is_empty(), "no job byte went out");
}

#[test]
fn the_first_byte_is_the_soft_reset() {
    let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO);
    assert_eq!(c.advance(&[], Duration::ZERO).write, [RESET]);
    assert!(c.info().is_none());
}
