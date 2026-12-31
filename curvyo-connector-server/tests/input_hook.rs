//! `specs/3q0n` slice 6 (ADR 2sak), the hook end to end: the shipped `curvyo-hook-jog-input`
//! program, started by an in-process connector as the configured input hook, reads scripted
//! `input_event` records from a FIFO standing in for the device and jogs a virtual GRBL behind a
//! TCP socket that records every byte it gets. Closing the FIFO is unplugging the device.
//! Waiting is by message or by a deadline on what the recording shows, never by a fixed sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs::File;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ConnectorMachine, ControllerConfig, InputConfig, LogLevel,
    Message, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired_as};
use curvyo_connector_io::hooks::{HOOK_TIMEOUT, HookFolders};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};
use curvyo_connector_io::token::Token;

const HOOK: &str = env!("CARGO_BIN_EXE_curvyo-hook-jog-input");
pub const WAIT: Duration = Duration::from_secs(30);
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const REL_DIAL: u16 = 7;
const ABS_HAT0X: u16 = 0x10;
const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
/// `O_NONBLOCK` on Linux; opening a FIFO for writing with it fails until a reader exists.
const NONBLOCK: i32 = 0o4000;

pub fn poll(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out: {what}");
}

pub fn runs(needle: &str) -> bool {
    std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
        .any(|cmd| String::from_utf8_lossy(&cmd).contains(needle))
}

/// The machine: a virtual GRBL behind a TCP port that keeps every byte it received.
pub struct Machine {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Machine {
    pub fn start() -> Self {
        let mut settings = GrblSettings::default();
        for (n, v) in [(30, "12000"), (130, "300"), (131, "300"), (132, "60")] {
            settings.set(n, v).unwrap();
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, halt) = (Arc::clone(&received), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let mut grbl = VirtualGrbl::new(settings);
            while !halt.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut buf = [0_u8; 512];
                while !halt.load(Ordering::Relaxed) {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            0
                        }
                        Err(_) => break,
                    };
                    rec.lock().unwrap().extend_from_slice(&buf[..n]);
                    grbl.receive(&buf[..n]);
                    let out = grbl.advance(0.2);
                    if !out.is_empty() && stream.write_all(&out).is_err() {
                        break;
                    }
                }
            }
        });
        Self {
            port,
            received,
            stop,
            thread: Some(thread),
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes()).into_owned()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The scripted device: the write end of the FIFO, one `input_event` record per call.
struct Device {
    file: Option<File>,
}

impl Device {
    /// Opens the FIFO once the hook program reads it.
    fn plug(fifo: &Path) -> Self {
        let mut file = None;
        poll("the hook opened the device", || {
            file = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(NONBLOCK)
                .open(fifo)
                .ok();
            file.is_some()
        });
        Self { file }
    }

    fn write(&mut self, bytes: &[u8]) {
        let file = self.file.as_mut().expect("the device is plugged");
        let mut rest = bytes;
        let until = Instant::now() + WAIT;
        while !rest.is_empty() {
            match file.write(rest) {
                Ok(n) => rest = &rest[n..],
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => panic!("the device did not take its events: {e}"),
            }
        }
    }

    /// One record in the layout of this target (24 bytes on 64-bit, 16 on 32-bit).
    fn event(&mut self, kind: u16, code: u16, value: i32) {
        let mut record = vec![
            0_u8;
            if cfg!(target_pointer_width = "64") {
                16
            } else {
                8
            }
        ];
        record.extend(kind.to_ne_bytes());
        record.extend(code.to_ne_bytes());
        record.extend(value.to_ne_bytes());
        self.write(&record);
    }

    /// Enough no-op records to fill the FIFO twice over: the write only returns once the hook
    /// took the events before them off the FIFO and, the hook handing events over one at a time,
    /// handled them.
    fn settle(&mut self) {
        for _ in 0..6_000 {
            self.event(0, 0, 0);
        }
    }

    fn unplug(&mut self) {
        self.file = None;
    }
}

pub struct Rig {
    pub server: RunningServer,
    pub machine: Machine,
    pub dir: tempfile::TempDir,
    pub fifo: std::path::PathBuf,
    pub owner: Token,
}

pub fn open(rig: &Rig, kind: ClientKind) -> Connection {
    open_paired_as(
        kind,
        &rig.server.addr().to_string(),
        rig.server.spki(),
        &rig.owner,
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .0
}

fn rig() -> Rig {
    rig_with(true)
}

/// The connector with its input hook; with a FIFO the hook reads it, without one it scans the
/// device files like on the machine (the nightly test).
#[allow(clippy::too_many_lines)] // one scenario, grown by the machine list
pub fn rig_with(use_fifo: bool) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let hooks = dir.path().join("hooks");
    std::fs::create_dir(&hooks).unwrap();
    let fifo = dir.path().join("dial.fifo");
    let argument = if use_fifo {
        assert!(
            Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success(),
            "mkfifo"
        );
        fifo.display().to_string()
    } else {
        String::new()
    };
    let wrapper = hooks.join("jog-input");
    std::fs::write(&wrapper, format!("#!/bin/sh\nexec {HOOK} {argument}\n")).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let machine = Machine::start();
    let config = ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: state.clone(),
        host_name: "workshop-pi".into(),
        timing: ServerTiming::default(),
        hooks: Some((HookFolders::only(&hooks, &state).unwrap(), HOOK_TIMEOUT)),
    };
    let server = RunningServer::start_service(&config).unwrap();
    let wanted = ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-pi".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::GrblTcp {
                host: "127.0.0.1".into(),
                port: u32::from(machine.port),
                spindle: false,
                homing_timeout_s: 120,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: vec![InputConfig {
                id: "dial".into(),
                hook: "jog-input".into(),
                args: vec![2],
            }],
        }],
        format: 1,
        name: "workshop-pi".into(),
        owner: None,
        listen: None,
        log_level: LogLevel::Info,
        advertise: false,
    };
    let mut first = connect(
        &server.addr().to_string(),
        PinMode::Capture,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let applied = first
        .request(
            &Message::ApplyConfig {
                config: wanted,
                client_name: "curvyoctl@bench".into(),
            },
            Instant::now() + WAIT,
        )
        .unwrap();
    let Message::ConfigApplied {
        token: Some(token), ..
    } = applied
    else {
        panic!("{applied:?}");
    };
    let rig = Rig {
        server,
        machine,
        dir,
        fifo,
        owner: Token::from_hex(token.expose()).unwrap(),
    };
    let (mut ctl, mut status) = open_paired_as(
        ClientKind::Ctl,
        &rig.server.addr().to_string(),
        rig.server.spki(),
        &rig.owner,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let until = Instant::now() + WAIT;
    while !matches!(
        status,
        Message::Status {
            state: State::Idle,
            ..
        }
    ) {
        status = ctl.recv_message(until).unwrap();
    }
    rig
}

pub fn armed(ctl: &mut Connection) -> bool {
    matches!(
        ctl.request(&Message::GetJogArm, Instant::now() + WAIT)
            .unwrap(),
        Message::JogArm { armed: true, .. }
    )
}

/// S6-C3, S6-C9: nothing the device sent before the arm moves the head (zero bytes at the
/// recording controller, the later events show it); after the arm a dial tick moves it by the
/// step and a button changes the step; each of these goes through the shipped program.
#[test]
fn s6_c03_c09_a_dial_moves_the_head_only_after_curvyoctl_jog_arm() {
    let rig = rig();
    let mut ctl = open(&rig, ClientKind::Ctl);
    let mut device = Device::plug(&rig.fifo);
    // Before the arm: a tick on X, then the axis button (Y); `settle` returns when the hook has
    // handled them. The head did not move.
    device.event(EV_REL, REL_DIAL, 1);
    device.event(EV_KEY, BTN_SOUTH, 1);
    device.event(EV_KEY, BTN_SOUTH, 0);
    device.settle();
    assert!(
        !rig.machine.text().contains("$J="),
        "{:?}",
        rig.machine.text()
    );
    assert!(!armed(&mut ctl));
    // The arm; the hook learns of it from the status, so a tick is sent until one gets through.
    assert!(armed_after(&mut ctl));
    poll("a tick of one millimetre on Y", || {
        device.event(EV_REL, REL_DIAL, 1);
        rig.machine.text().contains("Y1.000 ")
    });
    // A button changes the step: ten millimetres.
    device.event(EV_KEY, BTN_EAST, 1);
    device.event(EV_KEY, BTN_EAST, 0);
    poll("a tick of ten millimetres on Y", || {
        device.event(EV_REL, REL_DIAL, -1);
        rig.machine.text().contains("Y-10.000 ")
    });
    let text = rig.machine.text();
    assert!(
        !text.contains(" X1.000"),
        "the tick before the arm moved the head: {text}"
    );
    assert!(rig.dir.path().join("state/admin.log").exists());
    let log = std::fs::read_to_string(rig.dir.path().join("state/admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert!(
        log.contains("jog-armed") && log.contains("input-hook-added"),
        "{log}"
    );
}

pub fn armed_after(ctl: &mut Connection) -> bool {
    matches!(
        ctl.request(&Message::ArmJog, Instant::now() + WAIT)
            .unwrap(),
        Message::JogArm { armed: true, .. }
    )
}

/// S6-C5, S6-C9: unplugging the device while the D-pad holds a jog cancels it with `0x85` and
/// disarms; nothing of the program is left when the connector ends.
#[test]
fn s6_c05_c09_unplugging_cancels_the_held_jog_and_disarms() {
    let rig = rig();
    let mut ctl = open(&rig, ClientKind::Ctl);
    let mut device = Device::plug(&rig.fifo);
    assert!(armed_after(&mut ctl));
    let before = rig.machine.bytes().len();
    assert!(!rig.machine.bytes().contains(&0x85));
    // The D-pad's right: a held jog, kept alive by the hook until the device goes.
    poll("a held jog started", || {
        device.event(EV_ABS, ABS_HAT0X, 1);
        rig.machine
            .text()
            .get(before..)
            .is_some_and(|s| s.contains("$J=G91 G21 X"))
    });
    device.unplug();
    poll("the jog was cancelled with 0x85", || {
        rig.machine.bytes()[before..].contains(&0x85)
    });
    poll("the arm is gone", || !armed(&mut ctl));
    let log = std::fs::read_to_string(rig.dir.path().join("state/admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert!(
        log.contains("jog-disarmed") && log.contains("device-gone"),
        "{log}"
    );
    // The connector ends: its hook program, started from the wrapper, ends with it.
    let marker = rig.fifo.display().to_string();
    // The connector starts the program again, after a wait.
    poll("the hook program runs again", || runs(&marker));
    let Rig {
        server,
        machine,
        dir,
        ..
    } = rig;
    drop(ctl);
    server.shutdown();
    poll("the hook program is gone", || !runs(&marker));
    drop(machine);
    drop(dir);
}
