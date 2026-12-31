//! `specs/bkdk-canonical-machine-interface` S3j-C9, the serial half: a connector run as a service
//! with a `smoothie-serial` controller on the virtual Smoothieware (`curvyo-connector-core`
//! `virtual_smoothie`, a double of the documented protocol, not firmware) behind a real
//! pseudo-terminal, the same plumbing as the `smoothie_virtual` example. Waiting is by condition
//! with a long deadline, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{Read as _, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::service::{CTL, deadline, fake_config, service_config};
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::virtual_smoothie::VirtualSmoothie;
use curvyo_connector_core::{ControllerConfig, JobResult, Message, State};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;
use serialport::{SerialPort as _, TTYPort};

const CONFIG: &str = "alpha_steps_per_mm 80\nbeta_steps_per_mm 80\ngamma_steps_per_mm 1600\n\
                      planner_queue_size 32\n";

const JOB: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/smoothie_jobs/cnc_smoothie_two_parts.gcode"
);

/// The virtual board behind a pty, its clock fast: one step of machine time per read.
struct Board {
    machine: Arc<Mutex<VirtualSmoothie>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Board {
    fn plug(link: &std::path::Path) -> Self {
        let board = Arc::new(Mutex::new(VirtualSmoothie::new(CONFIG)));
        let (mut master, slave) = TTYPort::pair().unwrap();
        std::os::unix::fs::symlink(slave.name().unwrap(), link).unwrap();
        drop(slave);
        let stop = Arc::new(AtomicBool::new(false));
        let (b, s) = (Arc::clone(&board), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            master.set_timeout(Duration::from_millis(5)).unwrap();
            let mut buf = [0_u8; 512];
            while !s.load(Ordering::Relaxed) {
                let n = master.read(&mut buf).unwrap_or(0);
                let out = {
                    let mut b = b.lock().unwrap();
                    b.receive(&buf[..n]);
                    b.advance(1.0)
                };
                if !out.is_empty() {
                    let _ = master.write_all(&out);
                }
            }
        });
        Self {
            machine: board,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The connector with the board on its serial port, and its owner paired.
fn bench() -> (RunningServer, Board, Connection, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("ttyVSMOOTHIE");
    let board = Board::plug(&link);
    let mut cfg = service_config(&dir.path().join("state"), Duration::from_mins(30));
    cfg.timing.serial = Timing {
        retry: Duration::from_millis(100),
        identify: Duration::from_secs(2),
        poll_fast: Duration::from_millis(50),
        poll_slow: Duration::from_millis(200),
        ..Timing::default()
    };
    let server = RunningServer::start_service(&cfg).unwrap();
    let notices = server.take_notices().unwrap();
    std::mem::forget(notices);
    let address = server.addr().to_string();
    let mut setup = connect(&address, PinMode::Capture, CONNECT_TIMEOUT).unwrap();
    let mut config = fake_config(0);
    config.machines[0].controller = ControllerConfig::SmoothieSerial {
        port: link.to_str().unwrap().to_owned(),
        baud: 115_200,
        config_file: "/sd/config".into(),
    };
    let answer = setup
        .request(
            &Message::ApplyConfig {
                config,
                client_name: CTL.into(),
            },
            deadline(),
        )
        .unwrap();
    let Message::ConfigApplied {
        token: Some(token), ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    let token = Token::from_hex(token.expose()).unwrap();
    drop(setup);
    // the greeting names the dialect of the controller only once the link has been identified
    let until = std::time::Instant::now() + WAIT;
    loop {
        let (mut owner, first) =
            open_paired(&address, server.spki(), &token, CONNECT_TIMEOUT).unwrap();
        if owner.greeting.controller.is_some() {
            if state_of(&first) != State::Idle {
                wait_state(&mut owner, State::Idle);
            }
            return (server, board, owner, dir);
        }
        assert!(
            std::time::Instant::now() < until,
            "the board was not identified"
        );
    }
}

#[test]
fn s3j_c9_the_board_over_a_pty_answers_a_settings_read_with_its_config() {
    let (server, _board, mut owner, _dir) = bench();
    let answer = owner.request(&Message::ReadSettings, deadline()).unwrap();
    let Message::SettingsRead { table, .. } = answer else {
        panic!("not read: {answer:?}");
    };
    assert!(
        format!("{table:?}").contains("alpha_steps_per_mm"),
        "{table:?}"
    );
    server.shutdown();
}

#[test]
fn s3j_c9_a_sent_job_runs_to_done_over_the_pty_and_the_board_moved() {
    let (server, board, mut owner, _dir) = bench();
    let job = owner.send_job("part.gcode", JOB, deadline()).unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    let done = wait_for(&mut owner, |s| matches!(state_of(s), State::Done { .. }));
    assert_eq!(
        state_of(&done),
        State::Done {
            result: JobResult::Completed
        },
        "{done:?}"
    );
    assert!(
        !board.machine.lock().unwrap().executed.is_empty(),
        "the board ran no move"
    );
    server.shutdown();
}

#[test]
fn s4_c12_a_laser_file_runs_to_done_over_the_pty_and_the_board_burned_the_jobs_burns() {
    let (server, board, mut owner, _dir) = bench();
    let text =
        include_str!("../../curvyo-connector-core/tests/fixtures/canonical/raster_grey_m4.ngc");
    let job = owner
        .send_file_text("raster.ngc", text, deadline())
        .unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    let done = wait_for(&mut owner, |s| matches!(state_of(s), State::Done { .. }));
    assert_eq!(
        state_of(&done),
        State::Done {
            result: JobResult::Completed
        },
        "{done:?}"
    );
    let log = board.machine.lock().unwrap().burn_log();
    assert_eq!(
        log,
        [
            "burn to X1.000 Y0.000 at S0.500",
            "burn to X2.000 Y0.000 at S0.502",
            "burn to X3.000 Y0.000 at S0.001",
            "burn to X5.000 Y0.000 at S1.000",
        ]
    );
    server.shutdown();
}
