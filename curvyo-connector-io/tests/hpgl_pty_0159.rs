//! `specs/0159` criterion 100 (a) end to end without the UI: `RunningServer` with the
//! `hpgl-serial` controller on the fake HPGL cutter's pseudo-terminal, driven by a paired client.
//! Every HPGL golden arrives byte-identical with XOFF at 256 bytes, and a G-code job is refused
//! before any byte reaches the cutter (criterion 95). The fake's clock advances by one quantum per
//! read of the master side, never by sleep; waiting is by status.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::case_sensitive_file_extension_comparisons)]

mod common;

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::hpgl_fake::HpglFake;
use common::{WAIT, state_of, wait_for};
use curvyo_connector_core::{
    Dialect, FlowControl, JobKind, JobMode, JobResult, JobShape, Message, RejectReason, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, SerialSettings};
use curvyo_connector_io::job_send::{SendError, new_job_id};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerConfig};
use serialport::{SerialPort as _, TTYPort};

/// The fake's clock per read of the master side.
const QUANTUM: Duration = Duration::from_millis(5);

/// The fake cutter behind a symlinked pty, on a driver thread.
struct PtyCutter {
    fake: Arc<Mutex<HpglFake>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl PtyCutter {
    fn plug(fake: HpglFake, link: &Path) -> Self {
        let (mut master, slave) = TTYPort::pair().unwrap();
        let slave_path = slave.name().unwrap();
        drop(slave);
        std::os::unix::fs::symlink(&slave_path, link).unwrap();
        let fake = Arc::new(Mutex::new(fake));
        let stop = Arc::new(AtomicBool::new(false));
        let (driven, stopped) = (Arc::clone(&fake), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            master.set_timeout(Duration::from_millis(5)).unwrap();
            let mut buf = [0_u8; 512];
            while !stopped.load(Ordering::Relaxed) {
                // EIO while no slave is open, a timeout while it is quiet: nothing read.
                let n = master.read(&mut buf).unwrap_or(0);
                let out = {
                    let mut fake = driven.lock().unwrap();
                    let mut out = fake.receive(&buf[..n]);
                    out.extend(fake.advance(QUANTUM));
                    out
                };
                if !out.is_empty() {
                    let _ = master.write_all(&out);
                }
            }
        });
        Self {
            fake,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for PtyCutter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn goldens() -> Vec<(String, String)> {
    let dir = format!(
        "{}/../curvyo-cutter-core/tests/fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("cutter_") && n.ends_with(".plt"))
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no HPGL goldens");
    names
        .into_iter()
        .map(|n| {
            let text = std::fs::read_to_string(format!("{dir}/{n}")).unwrap();
            (n, text)
        })
        .collect()
}

const HPGL: JobShape = JobShape {
    kind: JobKind::Job,
    dialect: Dialect::Hpgl,
    mode: None,
};

#[test]
fn p100_every_hpgl_golden_arrives_byte_identical_over_a_pty_with_xoff_at_256_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("ttyCutter");
    let pty = PtyCutter::plug(HpglFake::new(256, Duration::from_millis(50)), &link);
    let server = RunningServer::start(&ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().join("state"),
        controller: ControllerChoice::Serial(SerialSettings {
            port: link.to_str().unwrap().to_owned(),
            baud: 9_600,
            spindle: false,
            timing: Timing::default(),
            cutter: Some(FlowControl::XonXoff),
        }),
        require_local_start: false,
        connector_name: "Test connector".to_owned(),
        issue_code: false,
    })
    .unwrap();
    let address = server.addr().to_string();
    let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "Laptop",
            Instant::now() + WAIT,
        )
        .unwrap();
    let (mut c, _) = open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT).unwrap();
    let info = c.greeting.controller.clone().unwrap();
    assert_eq!((info.dialect, info.mode), (Dialect::Hpgl, None));

    // Criterion 95: a G-code job is refused before a byte reaches the cutter.
    let gcode = JobShape {
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
    };
    let refused = c.send_shaped(
        new_job_id().unwrap(),
        gcode,
        "laser",
        "G21\nG1 X1 F100 S10\n",
        Instant::now() + WAIT,
    );
    assert!(
        matches!(
            refused,
            Err(SendError::Rejected(RejectReason::DialectMismatch))
        ),
        "{refused:?}"
    );
    assert_eq!(pty.fake.lock().unwrap().received, Vec::<u8>::new());

    let mut expected = Vec::new();
    for (name, text) in goldens() {
        let job = c
            .send_shaped(
                new_job_id().unwrap(),
                HPGL,
                &name,
                &text,
                Instant::now() + WAIT,
            )
            .unwrap();
        assert_eq!(job.lines, Dialect::Hpgl.command_count(&text), "{name}");
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let done = wait_for(&mut c, |s| matches!(state_of(s), State::Done { .. }));
        assert_eq!(
            state_of(&done),
            State::Done {
                result: JobResult::Completed
            },
            "{name}"
        );
        expected.extend_from_slice(text.as_bytes());
        assert_eq!(
            pty.fake.lock().unwrap().received,
            expected,
            "{name} arrives byte-identical"
        );
    }
    let fake = pty.fake.lock().unwrap();
    assert!(
        fake.holds > 0,
        "the goldens crossed 256 bytes: XOFF was sent"
    );
}
