//! Independent tester cases for `specs/crx6-connector-three-ways` slice 3, criterion 18, below the
//! wire: the texts of a connector that stopped unexpectedly, the exit status passed through
//! `decide()`, the look, and that Start is offered and no restart happens by itself.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{
    Child, LocalStatus, Look, Observed, Probe, StartStep, decide, decide_start, exit_text,
};

fn observed(child: Child, exit: Option<&str>, last_line: Option<&str>) -> Observed {
    Observed {
        port: 7447,
        has_file: true,
        probe: Probe::Silent,
        child,
        starting: false,
        last_line: last_line.map(str::to_owned),
        exit: exit.map(str::to_owned),
    }
}

/// Criterion 18: the Status text with a status and a line, a status without a line, and without
/// a known status the old text.
#[test]
fn acceptance_crx6_slice3_tester_c18_texts() {
    let exited = |exit: Option<&str>, line: Option<&str>| {
        decide(&observed(Child::Exited, exit, line)).text()
    };
    assert_eq!(
        exited(Some("exit code 101"), Some("panicked at src/main.rs:12")),
        "Stopped unexpectedly (exit code 101): panicked at src/main.rs:12"
    );
    assert_eq!(
        exited(Some("signal 9"), Some("Loading")),
        "Stopped unexpectedly (signal 9): Loading"
    );
    assert_eq!(
        exited(Some("signal 9"), None),
        "Stopped unexpectedly (signal 9)"
    );
    // Edge: an empty output log gives no line, so no colon.
    assert_eq!(
        exited(Some("signal 9"), Some("")),
        "Stopped unexpectedly (signal 9)"
    );
    assert_eq!(exited(None, None), "Stopped unexpectedly");
    assert_eq!(
        exited(None, Some("last words")),
        "Stopped unexpectedly: last words"
    );
    // Edge: exit code 0 without a Stop is still an unexpected end.
    assert_eq!(
        exited(Some("exit code 0"), Some("bye")),
        "Stopped unexpectedly (exit code 0): bye"
    );
    // Edge: a very long last line is passed through whole, not cut or panicking.
    let long = "x".repeat(10_000);
    let text = exited(Some("exit code 101"), Some(&long));
    assert!(text.starts_with("Stopped unexpectedly (exit code 101): "));
    assert!(text.ends_with(&long));
}

/// Criterion 18: `exit_text` gives the words for a code, a signal, or nothing; a signal wins over a
/// code, and a SIGTERM (15) from outside reads as a signal.
#[test]
fn acceptance_crx6_slice3_tester_c18_exit_words() {
    assert_eq!(exit_text(Some(101), None).as_deref(), Some("exit code 101"));
    assert_eq!(exit_text(None, Some(9)).as_deref(), Some("signal 9"));
    assert_eq!(exit_text(None, Some(15)).as_deref(), Some("signal 15"));
    assert_eq!(exit_text(None, None), None);
    assert_eq!(exit_text(Some(0), None).as_deref(), Some("exit code 0"));
}

/// Criterion 18: an exit with a status reaches the decided state unchanged, and the status is
/// never lost on the way (the state carries it, `decide()` passes it through).
#[test]
fn acceptance_crx6_slice3_tester_c18_decide_passes_exit_through() {
    for (code, signal) in [(Some(101), None), (None, Some(9)), (Some(0), None)] {
        let exit = exit_text(code, signal);
        let status = decide(&observed(Child::Exited, exit.as_deref(), Some("line")));
        match status {
            LocalStatus::StoppedUnexpectedly {
                last_line,
                exit: got,
            } => {
                assert_eq!(got, exit);
                assert_eq!(last_line.as_deref(), Some("line"));
            }
            other => panic!("expected StoppedUnexpectedly, got {other:?}"),
        }
    }
}

/// Criterion 18: a stopped-unexpectedly connector is drawn as a failure; a running child is not a
/// crash, and after the app's own Stop (child None) nothing is "unexpectedly".
#[test]
fn acceptance_crx6_slice3_tester_c18_look_and_not_by_stop() {
    let crashed = decide(&observed(Child::Exited, Some("signal 9"), None));
    assert_eq!(crashed.look(), Look::Failure);

    let running = decide(&observed(Child::Running, Some("signal 9"), None));
    assert_eq!(running, LocalStatus::NotRunning);

    let stopped_by_app = decide(&observed(Child::None, Some("signal 15"), Some("bye")));
    assert_eq!(stopped_by_app, LocalStatus::NotRunning);
    assert_eq!(stopped_by_app.text(), "Not running");
}

/// Criterion 18: after an unexpected end Start is offered (the spawn step, port free), and the
/// state never turns into a start by itself: with no Start pressed it stays stopped.
#[test]
fn acceptance_crx6_slice3_tester_c18_start_offered_no_self_restart() {
    let crashed = decide(&observed(
        Child::Exited,
        Some("exit code 101"),
        Some("boom"),
    ));
    assert!(matches!(crashed, LocalStatus::StoppedUnexpectedly { .. }));
    assert_eq!(decide_start(&crashed, 7447, false), StartStep::Spawn);

    // Re-deciding the same observation without a Start press stays stopped (no restart by itself).
    let again = decide(&observed(
        Child::Exited,
        Some("exit code 101"),
        Some("boom"),
    ));
    assert_eq!(again, crashed);
    assert!(!matches!(again, LocalStatus::Starting));
}
