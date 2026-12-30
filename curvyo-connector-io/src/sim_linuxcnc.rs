//! A manual run of S1-C30 to S1-C32, S1-C34 against the LinuxCNC simulator: the real link
//! thread (TCP, `halcmd`), the hub and the job machine, driven the way the app's messages drive
//! them. `CURVYO_SIM_RSH=127.0.0.1:<port> CURVYO_SIM_EXT=ngc|gcode CURVYO_SIM_STEP=<name>` and
//! `cargo nextest run ... --run-ignored only sim_linuxcnc`. The operator's session switches the
//! machine on and homes it (never this test).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    clippy::too_many_lines,
    clippy::similar_names
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curvyo_connector_core::{Dialect, JobKind, JobMode, Message, Peer, Role, State};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::controller_link::{Endpoint, spawn};
use crate::grbl::Timing;
use crate::hub::{ControllerChoice, Hub, HubSettings, LinuxcncSettings, TcpSettings};
use crate::spki::SpkiHash;

fn job() -> String {
    if let Ok(file) = std::env::var("CURVYO_SIM_FILE") {
        return std::fs::read_to_string(file).unwrap();
    }
    let tool = std::env::var("CURVYO_SIM_TOOL").unwrap_or_else(|_| "2".into());
    format!(
        "G21 G90 G17 G94\nG0 Z5\nM3 S1000\nG1 X5 Y5 F600\nG4 P1\nT{tool} M6\nG1 X10 Y10 F600\nG4 P1\nG1 X15 Y10 F600\nG4 P1\nG1 X15 Y15 F600\nG4 P1\nG1 X10 Y15 F600\nG4 P1\nM5\nM2\n"
    )
}

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn show(hub: &Hub, tag: &str) {
    let Message::Status {
        state,
        job,
        detail,
        wait,
        alarm,
        ..
    } = hub.status()
    else {
        return;
    };
    eprintln!(
        "[{tag}] {state:?} line={:?} detail={detail:?} wait={wait:?} alarm={alarm:?}",
        job.map(|j| j.line)
    );
}

fn wait_until(hub: &Hub, what: &str, secs: u64, f: impl Fn(&State) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f(&hub.state()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    show(hub, &format!("TIMEOUT {what}"));
    false
}

#[test]
#[ignore = "needs a LinuxCNC simulator: CURVYO_SIM_RSH"]
fn sim_linuxcnc() {
    let addr = std::env::var("CURVYO_SIM_RSH").expect("CURVYO_SIM_RSH");
    let step = std::env::var("CURVYO_SIM_STEP").unwrap_or_else(|_| "run".into());
    let (host, port) = addr.split_once(':').unwrap();
    let dir = tempfile::tempdir().unwrap();
    let ini = dir.path().join("mill.ini");
    match std::env::var("CURVYO_SIM_INI") {
        Ok(real) => std::fs::copy(real, &ini).map(drop).unwrap(),
        Err(_) => std::fs::write(&ini, "[TRAJ]\nLINEAR_UNITS = mm\n").unwrap(),
    }
    let settings = LinuxcncSettings {
        tcp: TcpSettings {
            host: host.to_owned(),
            port: port.parse().unwrap(),
            spindle: true,
            timing: Timing::default(),
        },
        ini: Some(ini),
    };
    let (hub, notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Linuxcnc(settings.clone()),
            require_local_start: false,
            connector_name: "Sim".into(),
            spki: SpkiHash::of_spki_der(b"sim"),
        },
        Instant::now(),
    );
    let hub = Arc::new(hub);
    let stop = Arc::new(AtomicBool::new(false));
    let thread = spawn(
        Endpoint::Linuxcnc(settings),
        Arc::clone(&hub),
        Arc::clone(&stop),
    );
    let me = Peer::new("Laptop", Role::Owner);
    std::thread::sleep(Duration::from_secs(3));
    show(&hub, "linked");
    if step == "rival" {
        // The operator's own session enables and goes: that takes control without a word.
        use std::io::Write as _;
        let mut rival = std::net::TcpStream::connect(&addr).unwrap();
        rival
            .write_all(b"hello EMC rival 1.0\r\nset enable EMCTOO\r\n")
            .unwrap();
        std::thread::sleep(Duration::from_secs(1));
        drop(rival);
        eprintln!("rival took control and left");
    }
    let job = job();
    let id = Uuid::from_u128(11);
    let ext = std::env::var("CURVYO_SIM_EXT").unwrap_or_else(|_| "ngc".into());
    eprintln!(
        "run-file extension configured: {} (CURVYO_SIM_EXT={ext} is the name the job came as)",
        crate::linuxcnc::EXTENSION
    );
    let submit = Message::SubmitJob {
        job_id: id,
        name: format!("part.{ext}"),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Spindle),
        bytes: job.len() as u64,
        sha256: sha(&job),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    let now = Instant::now();
    eprintln!("submit: {:?}", hub.handle_message(submit, &me, now));
    eprintln!(
        "chunk: {:?}",
        hub.handle_message(
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: job.clone()
            },
            &me,
            now
        )
    );
    eprintln!(
        "start: {:?}",
        hub.handle_message(Message::Start { job_id: id }, &me, Instant::now())
    );
    let mut last = String::new();
    let end = Instant::now() + Duration::from_secs(60);
    let mut paused_seen = false;
    let mut did_pause = false;
    let mut did_stop = false;
    let stop_at: u32 = std::env::var("CURVYO_SIM_STOP_LINE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let began = Instant::now();
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(250));
        let Message::Status {
            state,
            job,
            detail,
            wait,
            ..
        } = hub.status()
        else {
            continue;
        };
        let line = format!(
            "{state:?} line={:?} detail={detail:?} wait={wait:?}",
            job.as_ref().map(|j| j.line)
        );
        if line != last {
            eprintln!("[{:>5}ms] {line}", began.elapsed().as_millis());
            last = line;
        }
        if wait.is_some() {
            paused_seen = true;
        }
        if step == "pause"
            && !did_pause
            && state == State::Running
            && job.as_ref().is_some_and(|j| j.line >= 3)
        {
            did_pause = true;
            eprintln!(
                "pause: {:?}",
                hub.handle_message(Message::Pause, &me, Instant::now())
            );
        }
        if step == "pause" && did_pause && state == State::Paused && wait.is_none() {
            std::thread::sleep(Duration::from_secs(1));
            eprintln!(
                "resume: {:?}",
                hub.handle_message(Message::Resume { skip_addons: false }, &me, Instant::now())
            );
            did_pause = false;
            std::thread::sleep(Duration::from_secs(1));
        }
        // `waitstop` and `waitcontinue`: Stop inside the tool-change wait.
        let in_wait = wait.is_some() && step.starts_with("wait");
        if (step == "stop" || step == "continue" || step == "rival" || in_wait)
            && !did_stop
            && (in_wait
                || (state == State::Running && job.as_ref().is_some_and(|j| j.line >= stop_at)))
        {
            did_stop = true;
            eprintln!(
                "stop: {:?}",
                hub.handle_message(Message::Stop, &me, Instant::now())
            );
        }
        if matches!(state, State::Done { .. } | State::Alarm)
            || (state == State::Ready && began.elapsed() > Duration::from_secs(5))
        {
            break;
        }
    }
    show(&hub, "end");
    eprintln!("tool wait seen: {paused_seen}");
    if step == "stop" || step == "continue" || step.starts_with("wait") {
        let list = hub.job_list();
        eprintln!("job list after stop: {list:?}");
    }
    if step == "continue" || step == "waitcontinue" {
        let Message::JobList { waiting, .. } = hub.job_list() else {
            panic!()
        };
        let line = waiting[0].restart_line.expect("an entry");
        let answer = hub.handle_message(
            Message::ContinueJob {
                job_id: id,
                line,
                workpiece: None,
                references: vec![],
                tool: None,
            },
            &me,
            Instant::now(),
        );
        eprintln!("continue from line {line}: {answer:?}");
        let began = Instant::now();
        let mut last = String::new();
        while began.elapsed() < Duration::from_secs(100) {
            std::thread::sleep(Duration::from_millis(250));
            let Message::Status {
                state, job, detail, ..
            } = hub.status()
            else {
                continue;
            };
            let text = format!(
                "{state:?} job={:?} detail={detail:?}",
                job.map(|j| (j.line, j.from_line, j.entering))
            );
            if text != last {
                eprintln!("[continue {:>5}ms] {text}", began.elapsed().as_millis());
                last = text;
            }
            if matches!(state, State::Done { .. } | State::Alarm | State::Ready)
                && began.elapsed() > Duration::from_secs(2)
            {
                break;
            }
        }
    }
    while let Ok(n) = notices.try_recv() {
        eprintln!("notice: {n}");
    }
    let _ = wait_until(&hub, "idle", 2, |s| !matches!(s, State::Running));
    stop.store(true, Ordering::Relaxed);
    let _ = thread.join();
    if let Ok(files) = std::fs::read_dir(dir.path().join("linuxcnc")) {
        for f in files.flatten() {
            eprintln!("run file left: {:?}", f.path());
        }
    }
}
