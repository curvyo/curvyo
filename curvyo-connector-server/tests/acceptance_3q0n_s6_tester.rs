//! Acceptance tests of `specs/3q0n` slice 6 (a jog device at the connector) written by the tester
//! from the criteria and ADR 2sak: the shipped `curvyo-hook-jog-input` program, started by an
//! in-process connector as the configured input hook, reads `input_event` records from a FIFO
//! standing in for the device (closing it is the unplug) and jogs the virtual GRBL behind a TCP
//! socket that keeps every byte it got. Waits poll the recording against a deadline.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    clippy::map_unwrap_or,
    clippy::naive_bytecount,
    clippy::cast_possible_truncation
)]

use std::fs::File;
use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, InputConfig,
    LogLevel, Message, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired_as};
use curvyo_connector_io::config_file;
use curvyo_connector_io::hooks::{HOOK_TIMEOUT, HookFolders};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};
use curvyo_connector_io::token::Token;

use crate::input_hook::{WAIT, poll};

const HOOK: &str = env!("CARGO_BIN_EXE_curvyo-hook-jog-input");
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const REL_DIAL: u16 = 7;
const ABS_HAT0X: u16 = 0x10;
const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const NONBLOCK: i32 = 0o4000;

/// The machine: the virtual GRBL behind a TCP port that keeps every byte it received.
struct Machine {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Machine {
    fn start() -> Self {
        let mut settings = GrblSettings::default();
        for (n, v) in [
            (30, "12000"),
            (32, "1"),
            (130, "300"),
            (131, "300"),
            (132, "60"),
        ] {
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

    fn port(&self) -> u16 {
        self.port
    }

    fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    fn text(&self) -> String {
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

/// What the wrapper hands the shipped program as its device.
enum Device {
    /// A FIFO standing in for `/dev/input/eventN`.
    Fifo,
    /// A path that does not exist: the program exits at once, again and again.
    Missing,
}

struct Rig {
    server: RunningServer,
    machine: Machine,
    dir: tempfile::TempDir,
    /// The device argument; it is also what finds the program's process.
    marker: PathBuf,
    token_file: PathBuf,
    starts: PathBuf,
    owner: Token,
}

fn wrapper(dir: &Path, marker: &Path) -> String {
    // The token is the first line of stdin: the wrapper keeps a copy for the test, then feeds the
    // program the same line and the rest of its stdin through a FIFO, and ends with it.
    format!(
        "#!/bin/sh\necho start >> {starts}\nread -r tok\nprintf '%s' \"$tok\" > {tokfile}\n\
         rm -f {tokin}\nmkfifo {tokin}\n\
         exec 3<&0\n{{ echo \"$tok\"; cat <&3; }} > {tokin} &\nfeeder=$!\n\
         {HOOK} {marker} < {tokin}\ncode=$?\nkill $feeder 2>/dev/null\nexit $code\n",
        starts = dir.join("starts").display(),
        tokfile = dir.join("token").display(),
        tokin = dir.join("tokin").display(),
        marker = marker.display(),
    )
}

fn config_of(machine: &Machine, inputs: Vec<InputConfig>) -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-pi".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::GrblTcp {
                host: "127.0.0.1".into(),
                port: u32::from(machine.port()),
                spindle: false,
                homing_timeout_s: 120,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs,
        }],
        format: 1,
        name: "workshop-pi".into(),
        owner: None,
        listen: None,
        log_level: LogLevel::Info,
        advertise: false,
    }
}

fn dial_input() -> InputConfig {
    InputConfig {
        id: "dial".into(),
        hook: "jog-input".into(),
        args: vec![2],
    }
}

fn rig(device: &Device) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let hooks = dir.path().join("hooks");
    std::fs::create_dir(&hooks).unwrap();
    let marker = dir.path().join("dial.fifo");
    if matches!(device, Device::Fifo) {
        assert!(
            Command::new("mkfifo")
                .arg(&marker)
                .status()
                .unwrap()
                .success()
        );
    }
    let script = hooks.join("jog-input");
    std::fs::write(&script, wrapper(dir.path(), &marker)).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let machine = Machine::start();
    let service = ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: state,
        host_name: "workshop-pi".into(),
        timing: ServerTiming::default(),
        hooks: Some((
            HookFolders::only(&hooks, &dir.path().join("state")).unwrap(),
            HOOK_TIMEOUT,
        )),
    };
    let server = RunningServer::start_service(&service).unwrap();
    let mut first = connect(
        &server.addr().to_string(),
        PinMode::Capture,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let applied = first
        .request(
            &Message::ApplyConfig {
                config: config_of(&machine, vec![dial_input()]),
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
        token_file: dir.path().join("token"),
        starts: dir.path().join("starts"),
        dir,
        marker,
        owner: Token::from_hex(token.expose()).unwrap(),
    };
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    wait_state(&mut ctl, |s| s == State::Idle);
    rig
}

impl Rig {
    fn open(&self, kind: ClientKind, token: &Token) -> Connection {
        open_paired_as(
            kind,
            &self.server.addr().to_string(),
            self.server.spki(),
            token,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0
    }

    fn admin_log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("state/admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap_or_default()
    }

    fn starts(&self) -> usize {
        std::fs::read_to_string(&self.starts)
            .map(|t| t.lines().count())
            .unwrap_or(0)
    }

    fn hook_token(&self) -> Token {
        Token::from_hex(&self.hook_token_text()).expect("a token on stdin")
    }

    fn hook_token_text(&self) -> String {
        let mut text = String::new();
        poll("the hook received its token", || {
            text = std::fs::read_to_string(&self.token_file).unwrap_or_default();
            text.len() >= 16
        });
        text.trim().to_owned()
    }

    fn jogs(&self) -> usize {
        self.machine.text().matches("$J=").count()
    }

    fn cancels(&self) -> usize {
        self.machine.bytes().iter().filter(|b| **b == 0x85).count()
    }

    /// The processes whose command line names this rig's device: the shipped program (the one
    /// whose first word is the program) and the wrapper's pipeline stages.
    fn hook_pid(&self) -> Option<u32> {
        let marker = self.marker.display().to_string();
        proc_entries().into_iter().find_map(|(pid, cmd)| {
            let words: Vec<String> = cmd
                .split(|b| *b == 0)
                .map(|w| String::from_utf8_lossy(w).into_owned())
                .collect();
            (words.first().map(String::as_str) == Some(HOOK) && words.contains(&marker))
                .then_some(pid)
        })
    }

    fn running(&self) -> bool {
        runs_with(&self.marker.display().to_string())
    }
}

fn proc_entries() -> Vec<(u32, Vec<u8>)> {
    std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let pid = e.file_name().to_string_lossy().parse::<u32>().ok()?;
            Some((pid, std::fs::read(e.path().join("cmdline")).ok()?))
        })
        .collect()
}

fn runs_with(needle: &str) -> bool {
    proc_entries()
        .iter()
        .any(|(_, cmd)| String::from_utf8_lossy(cmd).contains(needle))
}

fn wait_state(conn: &mut Connection, want: impl Fn(State) -> bool) {
    let until = Instant::now() + WAIT;
    conn.send(&Message::GetStatus).unwrap();
    loop {
        if let Message::Status { state, .. } = conn.recv_message(until).unwrap()
            && want(state)
        {
            return;
        }
    }
}

fn armed(conn: &mut Connection) -> bool {
    matches!(
        conn.request(&Message::GetJogArm, Instant::now() + WAIT)
            .unwrap(),
        Message::JogArm { armed: true, .. }
    )
}

fn assert_no_jog_line_after_the_cancel(rig: &Rig) {
    let bytes = rig.machine.bytes();
    let first = bytes.iter().position(|b| *b == 0x85).unwrap();
    let after = String::from_utf8_lossy(&bytes[first..]);
    assert!(!after.contains("$J="), "a jog after the cancel: {after:?}");
}

fn answer(conn: &mut Connection, message: &Message) -> Message {
    conn.request(message, Instant::now() + WAIT).unwrap()
}

fn code_of(message: &Message) -> Option<ErrorCode> {
    match message {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

fn arm(ctl: &mut Connection) {
    assert!(matches!(
        answer(ctl, &Message::ArmJog),
        Message::JogArm { armed: true, .. }
    ));
}

/// The scripted device: the write end of the FIFO.
struct Pad {
    file: Option<File>,
}

impl Pad {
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
        let file = self.file.as_mut().expect("plugged");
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

    fn event(&mut self, kind: u16, code: u16, value: i32) {
        let mut record = vec![
            0xA5_u8;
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

    /// 6 000 no-op records: when they are taken, every record before them was handled.
    fn settle(&mut self) {
        for _ in 0..6_000 {
            self.event(0, 0, 0);
        }
    }

    fn unplug(&mut self) {
        self.file = None;
    }
}

/// (a) S6-C3: with the hook disarmed no event of any kind moves the head.
#[test]
fn s6_c03_nothing_moves_before_the_arm_whatever_the_device_sends() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    let pid = rig.hook_pid().expect("the hook runs");
    // Every kind: dial turns, buttons down/up/repeat, D-pad, axes, syn, mouse, stick.
    for value in [1, -1, 2, -2, 50, -50, 0, i32::MAX, i32::MIN] {
        pad.event(EV_REL, REL_DIAL, value);
        pad.event(EV_REL, 8, value);
        pad.event(EV_REL, 0, value);
        pad.event(EV_REL, 1, value);
        pad.event(EV_ABS, ABS_HAT0X, value);
        if value != i32::MIN {
            pad.event(EV_ABS, 0x11, value);
        }
        pad.event(EV_ABS, 0, value);
        pad.event(EV_ABS, 1, value);
    }
    for button in [BTN_SOUTH, BTN_EAST, 0x100, 0x101, 30, 105, 28, 0x110] {
        for value in [1, 0, 2, 1, 0] {
            pad.event(EV_KEY, button, value);
        }
    }
    for _ in 0..50 {
        pad.event(0, 0, 0);
        pad.event(0, 1, 7);
    }
    // Garbage: records of unknown types, and with every byte pattern.
    let mut x: u64 = 0xDEAD_BEEF_CAFE_F00D;
    for _ in 0..500 {
        let mut record = Vec::new();
        for _ in 0..16 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            record.push((x & 0xFF) as u8);
        }
        record.extend(0xAAAA_u16.to_ne_bytes());
        record.extend((x as u16).to_ne_bytes());
        record.extend((x as i32).to_ne_bytes());
        pad.write(&record);
    }
    // A flood of 10 000 events, ticks and a held D-pad among them.
    for i in 0..10_000 {
        match i % 4 {
            0 => pad.event(EV_REL, REL_DIAL, 1),
            1 => pad.event(EV_ABS, ABS_HAT0X, 1),
            2 => pad.event(EV_REL, REL_DIAL, -1),
            _ => pad.event(EV_ABS, ABS_HAT0X, 0),
        }
    }
    pad.settle();
    assert!(!armed(&mut ctl));
    assert_eq!(rig.jogs(), 0, "{:?}", rig.machine.text());
    assert_eq!(rig.cancels(), 0);
    assert!(
        !rig.machine.text().contains("G10"),
        "a work zero was set: {:?}",
        rig.machine.text()
    );
    assert_eq!(
        rig.hook_pid(),
        Some(pid),
        "the hook had to survive the flood"
    );
    // A truncated record at the end of the stream, then the device is gone.
    pad.write(&[0_u8; 11]);
    pad.unplug();
    poll("the hook ended and restarted", || rig.starts() >= 2);
    assert_eq!(rig.jogs(), 0);
    assert_eq!(rig.cancels(), 0);
    assert!(!armed(&mut ctl));
}

/// (a, c) after the arm a tick moves, after `jog disarm` events move nothing again.
#[test]
fn s6_c03_c07_arm_then_disarm_gates_the_same_events() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    pad.event(EV_REL, REL_DIAL, 1);
    pad.settle();
    assert_eq!(rig.jogs(), 0);
    arm(&mut ctl);
    poll("a dial tick moved the head", || {
        pad.event(EV_REL, REL_DIAL, 1);
        rig.jogs() > 0
    });
    let Message::JogArm { armed: false, .. } = answer(&mut ctl, &Message::DisarmJog) else {
        panic!("still armed");
    };
    // The jog in flight may still end; then nothing more arrives.
    pad.settle();
    let jogs = rig.jogs();
    for _ in 0..200 {
        pad.event(EV_REL, REL_DIAL, 1);
        pad.event(EV_ABS, ABS_HAT0X, 1);
        pad.event(EV_ABS, ABS_HAT0X, 0);
    }
    pad.settle();
    assert_eq!(rig.jogs(), jogs, "events moved the head after the disarm");
    assert!(!armed(&mut ctl));
    // Nothing re-arms by itself.
    pad.event(EV_REL, REL_DIAL, 1);
    pad.settle();
    assert!(!armed(&mut ctl));
    let log = rig.admin_log();
    assert!(
        log.contains("jog-armed") && log.contains("jog-disarmed"),
        "{log}"
    );
}

/// A TCP proxy on this computer's own LAN address that dials the connector from that address,
/// so the connector sees a peer that is neither loopback nor its own destination address.
struct Remote {
    child: Child,
    address: String,
}

impl Remote {
    fn start(connector_port: u16) -> Option<Self> {
        let listing = Command::new("ip")
            .args(["-4", "-o", "addr"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&listing.stdout).into_owned();
        let lan = text.lines().find_map(|l| {
            let at = l.split_whitespace().nth(3)?;
            let ip = at.split('/').next()?;
            (!ip.starts_with("127.")).then(|| ip.to_owned())
        })?;
        let code = "import socket,sys,threading\n\
            src,dst=sys.argv[1],int(sys.argv[2])\n\
            ls=socket.socket();ls.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)\n\
            ls.bind((src,0));ls.listen(8);print(ls.getsockname()[1],flush=True)\n\
            def pump(a,b):\n\
            \x20try:\n\
            \x20 while True:\n\
            \x20  d=a.recv(65536)\n\
            \x20  if not d:break\n\
            \x20  b.sendall(d)\n\
            \x20except Exception:pass\n\
            \x20finally:\n\
            \x20 for s in (a,b):\n\
            \x20  try:s.shutdown(socket.SHUT_RDWR)\n\
            \x20  except Exception:pass\n\
            while True:\n\
            \x20c,_=ls.accept();o=socket.socket();o.bind((src,0));o.connect(('127.0.0.1',dst))\n\
            \x20threading.Thread(target=pump,args=(c,o),daemon=True).start()\n\
            \x20threading.Thread(target=pump,args=(o,c),daemon=True).start()\n";
        let mut child = Command::new("python3")
            .args(["-I", "-c", code, &lan, &connector_port.to_string()])
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut line = String::new();
        BufReader::new(child.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        let port = line.trim().parse::<u16>().ok()?;
        Some(Self {
            child,
            address: format!("{lan}:{port}"),
        })
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// (b) S6-C7, S6-C8: only `curvyoctl` on the connector's own computer arms; everybody else gets
/// `ArmLocalOnly`; disarm and status work for any owner from anywhere.
#[test]
fn s6_c07_c08_arm_is_local_curvyoctl_only() {
    let rig = rig(&Device::Fifo);
    let mut pad = Pad::plug(&rig.marker);
    let hook_token = rig.hook_token();
    let mut app = rig.open(ClientKind::App, &rig.owner);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut hook_as_ctl = rig.open(ClientKind::Ctl, &hook_token);
    let mut hook_as_hook = rig.open(ClientKind::Hook, &hook_token);
    let mut hook_as_app = rig.open(ClientKind::App, &hook_token);
    for (who, c) in [
        ("app", &mut app),
        ("hook token greeting as curvyoctl", &mut hook_as_ctl),
        ("hook", &mut hook_as_hook),
        ("hook token greeting as app", &mut hook_as_app),
    ] {
        assert_eq!(
            code_of(&answer(c, &Message::ArmJog)),
            Some(ErrorCode::ArmLocalOnly),
            "{who}"
        );
    }
    assert!(!armed(&mut app));
    // Remote curvyoctl.
    if let Some(remote) = Remote::start(rig.server.addr().port()) {
        let mut far = open_paired_as(
            ClientKind::Ctl,
            &remote.address,
            rig.server.spki(),
            &rig.owner,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0;
        assert_eq!(
            code_of(&answer(&mut far, &Message::ArmJog)),
            Some(ErrorCode::ArmLocalOnly),
            "a curvyoctl on another computer armed the hook"
        );
        assert!(!armed(&mut ctl));
        arm(&mut ctl);
        assert!(armed(&mut far), "status works from anywhere");
        assert!(matches!(
            answer(&mut far, &Message::DisarmJog),
            Message::JogArm { armed: false, .. }
        ));
        assert!(!armed(&mut ctl), "a remote owner could not disarm");
    } else {
        eprintln!("no LAN address or python3: the remote arm is covered by the core table only");
    }
    // The arm itself: local curvyoctl, then every client's status says so (S6-C8).
    arm(&mut ctl);
    let until = Instant::now() + WAIT;
    app.send(&Message::GetStatus).unwrap();
    loop {
        if let Message::Status { hook_armed, .. } = app.recv_message(until).unwrap()
            && hook_armed
        {
            break;
        }
    }
    // The app may disarm and ask (any owner).
    assert!(matches!(
        answer(&mut app, &Message::DisarmJog),
        Message::JogArm { armed: false, .. }
    ));
    pad.unplug();
    let log = rig.admin_log();
    for event in ["jog-armed", "jog-disarmed", "jog-arm-status"] {
        let line = log.lines().find(|l| l.contains(event));
        let line = line.unwrap_or_else(|| panic!("{event} in {log}"));
        assert!(
            line.contains("curvyoctl@bench") || line.contains("Laptop") || line.len() > 30,
            "{line}"
        );
    }
}

/// (d) S6-C5: unplugging during a held jog cancels it with `0x85`, disarms, does not spin,
/// and the program comes back disarmed when the device returns.
#[test]
fn s6_c05_unplug_during_a_held_jog_is_a_cancel_a_disarm_and_a_disarmed_return() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    arm(&mut ctl);
    poll("a held jog started", || {
        pad.event(EV_ABS, ABS_HAT0X, 1);
        rig.jogs() > 0
    });
    assert_eq!(rig.cancels(), 0);
    pad.unplug();
    poll("the jog was cancelled", || rig.cancels() >= 1);
    // Nothing moves after it, even across the restart. The `0x85` itself is repeated while GRBL
    // still reports `Jog` (`specs/3q0n` S4-C7), so its count is only fixed once GRBL stands.
    wait_state(&mut ctl, |s| s == State::Idle);
    let cancels = rig.cancels();
    let until = Instant::now() + Duration::from_millis(2_500);
    while Instant::now() < until {
        assert_eq!(rig.cancels(), cancels, "a 0x85 after GRBL stood");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_no_jog_line_after_the_cancel(&rig);
    poll("disarmed", || !armed(&mut ctl));
    assert!(
        rig.starts() <= 3,
        "{} starts in 2.5 s: a busy loop",
        rig.starts()
    );
    let log = rig.admin_log();
    assert!(
        log.contains("jog-disarmed") && log.contains("device-gone"),
        "{log}"
    );
    // The device returns: the program is back, disarmed, and moves nothing until re-armed.
    let jogs = rig.jogs();
    let mut pad = Pad::plug(&rig.marker);
    for _ in 0..100 {
        pad.event(EV_REL, REL_DIAL, 1);
        pad.event(EV_ABS, ABS_HAT0X, 1);
        pad.event(EV_ABS, ABS_HAT0X, 0);
    }
    pad.settle();
    assert!(!armed(&mut ctl), "the program came back armed");
    assert_eq!(rig.jogs(), jogs, "the returned device moved the head");
    arm(&mut ctl);
    poll("it works again after the arm", || {
        pad.event(EV_REL, REL_DIAL, 1);
        rig.jogs() > jogs
    });
}

/// (d) a device that is gone from the start: restarts are bounded by the back-off.
#[test]
fn s6_c05_a_missing_device_restarts_with_a_back_off_not_a_busy_loop() {
    let rig = rig(&Device::Missing);
    let until = Instant::now() + Duration::from_millis(5_500);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let starts = rig.starts();
    // Back-off 1, 2, 4 ...: starts at about 0, 1, 3 and 7 seconds.
    assert!((2..=4).contains(&starts), "{starts} starts in 5.5 s");
}

/// (e) the dead man: killing the program mid-jog gives `0x85` and a disarm.
#[test]
fn s6_c05_a_killed_hook_mid_jog_gives_a_cancel_and_a_disarm() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    arm(&mut ctl);
    poll("a held jog started", || {
        pad.event(EV_ABS, ABS_HAT0X, 1);
        rig.jogs() > 0
    });
    let pid = rig.hook_pid().expect("the hook runs");
    assert!(
        Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
    pad.unplug();
    poll("the jog was cancelled", || rig.cancels() >= 1);
    wait_state(&mut ctl, |s| s == State::Idle);
    let cancels = rig.cancels();
    let until = Instant::now() + Duration::from_millis(1_500);
    while Instant::now() < until {
        assert_eq!(rig.cancels(), cancels, "a 0x85 after GRBL stood");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_no_jog_line_after_the_cancel(&rig);
    poll("disarmed", || !armed(&mut ctl));
}

/// (e) Stop from any owner cancels the hook's held jog.
#[test]
fn s6_c02_stop_from_the_app_cancels_the_hooks_held_jog() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut app = rig.open(ClientKind::App, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    arm(&mut ctl);
    poll("a held jog started", || {
        pad.event(EV_ABS, ABS_HAT0X, 1);
        rig.jogs() > 0
    });
    app.send(&Message::Stop).unwrap();
    poll("the jog was cancelled by the stop", || rig.cancels() >= 1);
    wait_state(&mut ctl, |s| s == State::Idle);
}

/// (e) nothing while a job is paused (the arm is set while it is).
#[test]
fn s6_c02_a_paused_job_is_not_jogged_by_the_hook() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let mut pad = Pad::plug(&rig.marker);
    // A job that stays busy for a long while: two long slow moves.
    let text = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X290 Y0 F60 S500\nG1 X0 Y0 F60 S500\nM5\n";
    let sent = ctl
        .send_job("long.gcode", text, Instant::now() + WAIT)
        .expect("the job is accepted");
    ctl.send(&Message::Start {
        job_id: sent.job_id,
    })
    .unwrap();
    wait_state(&mut ctl, |s| s == State::Running);
    arm(&mut ctl);
    let before = rig.jogs();
    for _ in 0..50 {
        pad.event(EV_REL, REL_DIAL, 1);
        pad.event(EV_ABS, ABS_HAT0X, 1);
        pad.event(EV_ABS, ABS_HAT0X, 0);
    }
    pad.settle();
    assert_eq!(rig.jogs(), before, "the hook jogged while a job ran");
    ctl.send(&Message::Pause).unwrap();
    wait_state(&mut ctl, |s| s == State::Paused);
    for _ in 0..50 {
        pad.event(EV_REL, REL_DIAL, 1);
        pad.event(EV_ABS, ABS_HAT0X, 1);
        pad.event(EV_ABS, ABS_HAT0X, 0);
    }
    pad.settle();
    assert_eq!(rig.jogs(), before, "the hook jogged while a job was paused");
    ctl.send(&Message::Stop).unwrap();
}

fn tree_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            tree_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// (f) the token is on stdin only, never in argv, environment or a log; `hook remove` revokes
/// it and stops the program.
#[test]
fn s6_c01_the_token_is_on_stdin_only_and_remove_revokes_it() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let _pad = Pad::plug(&rig.marker);
    let text = rig.hook_token_text();
    let token = Token::from_hex(&text).unwrap();
    assert!(text.len() >= 32);
    // argv and environment of the program and every process of its wrapper.
    let marker = rig.marker.display().to_string();
    let hooks = rig.dir.path().join("hooks/jog-input").display().to_string();
    let mut seen = 0;
    for (pid, cmd) in proc_entries() {
        let line = String::from_utf8_lossy(&cmd).into_owned();
        if !(line.contains(&marker) || line.contains(&hooks)) {
            continue;
        }
        seen += 1;
        assert!(
            !line.contains(&text),
            "the token is in argv of {pid}: {line}"
        );
        if let Ok(env) = std::fs::read(format!("/proc/{pid}/environ")) {
            let env = String::from_utf8_lossy(&env).into_owned();
            assert!(
                !env.contains(&text),
                "the token is in the environment of {pid}"
            );
            if line.starts_with(HOOK) {
                for key in [
                    "CURVYO_HOOK_PROTOCOL=1",
                    "CURVYO_HOOK_KIND=input",
                    "CURVYO_INPUT=dial",
                    "CURVYO_CONNECTOR=",
                    "CURVYO_CONNECTOR_PIN=",
                ] {
                    assert!(env.contains(key), "{key} missing in the hook's environment");
                }
                assert!(!env.contains("TOKEN"), "{env}");
            }
        }
    }
    assert!(seen >= 1, "no process of the hook found");
    // No file under the state directory carries it.
    let mut files = Vec::new();
    tree_files(&rig.dir.path().join("state"), &mut files);
    for file in files {
        let bytes = std::fs::read(&file).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&bytes).contains(&text),
            "the token is in {}",
            file.display()
        );
    }
    // Remove: the configuration without the input.
    let Message::Config { mut config } = answer(&mut ctl, &Message::GetConfig) else {
        panic!("no config");
    };
    assert_eq!(config.format, 12, "inputs need config format 12");
    config.machines[0].inputs.clear();
    let applied = answer(
        &mut ctl,
        &Message::ApplyConfig {
            config,
            client_name: "curvyoctl@bench".into(),
        },
    );
    assert!(
        matches!(applied, Message::ConfigApplied { .. }),
        "{applied:?}"
    );
    poll("the program stopped", || !rig.running());
    assert!(
        open_paired_as(
            ClientKind::Hook,
            &rig.server.addr().to_string(),
            rig.server.spki(),
            &token,
            CONNECT_TIMEOUT,
        )
        .is_err(),
        "the removed hook's token still works"
    );
    let clients = std::fs::read_to_string(rig.dir.path().join("state/clients.json")).unwrap();
    assert!(!clients.contains("hook-dial"), "{clients}");
}

/// (g) at most one input per machine, refused by the connector too.
#[test]
fn s6_c01_a_second_input_is_refused_and_the_first_keeps_running() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let _pad = Pad::plug(&rig.marker);
    let pid = rig.hook_pid().unwrap();
    let Message::Config { mut config } = answer(&mut ctl, &Message::GetConfig) else {
        panic!("no config");
    };
    config.machines[0].inputs.push(InputConfig {
        id: "second".into(),
        hook: "jog-input".into(),
        args: vec![],
    });
    let refused = answer(
        &mut ctl,
        &Message::ApplyConfig {
            config,
            client_name: "curvyoctl@bench".into(),
        },
    );
    assert!(code_of(&refused).is_some(), "{refused:?}");
    assert_eq!(
        rig.hook_pid(),
        Some(pid),
        "the first hook was restarted by a refused config"
    );
}

/// (h) what `[[inputs]]` may not say.
#[test]
fn s6_c01_malformed_inputs_are_refused_by_the_config_file() {
    let base = |inputs: &str, format: u32| {
        format!("format = {format}\nname = \"w\"\n[controller]\nkind = \"fake\"\n{inputs}")
    };
    let table = |entry: &str| format!("[[inputs]]\n{entry}\n");
    let refused = [
        table("id = \"dial\"\nhook = \"../../bin/sh\""),
        table("id = \"dial\"\nhook = \"/bin/sh\""),
        table("id = \"dial\"\nhook = \"a/b\""),
        table("id = \"dial\"\nhook = \".hidden\""),
        table("id = \"dial\"\nhook = \"Jog-Input\""),
        table("id = \"dial\"\nhook = \"\""),
        table(&format!("id = \"dial\"\nhook = \"{}\"", "x".repeat(33))),
        table("id = \"dial\"\nhook = \"jog input\""),
        table("id = \"../dial\"\nhook = \"jog-input\""),
        table("id = \"\"\nhook = \"jog-input\""),
        table(&format!(
            "id = \"{}\"\nhook = \"jog-input\"",
            "d".repeat(33)
        )),
        table("id = \"Dial\"\nhook = \"jog-input\""),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [1000001]"),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [1,2,3,4,5]"),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [-1]"),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [\"/dev/input/event3\"]"),
        table("id = \"dial\"\nhook = \"jog-input\"\ndevice = \"/dev/input/event3\""),
        table("id = \"dial\"\nhook = \"jog-input\"\npath = \"/dev/input/event3\""),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [1]\nextra = 1"),
        table("hook = \"jog-input\""),
        format!(
            "{}{}",
            table("id = \"a\"\nhook = \"jog-input\""),
            table("id = \"b\"\nhook = \"jog-input\"")
        ),
    ];
    for entry in &refused {
        let text = base(entry, 7);
        assert!(config_file::parse(&text).is_err(), "accepted: {entry}");
    }
    let good = [
        table("id = \"dial\"\nhook = \"jog-input\""),
        table("id = \"dial\"\nhook = \"jog-input\"\nargs = [0,1000000,2,3]"),
        table(&format!(
            "id = \"{}\"\nhook = \"{}\"",
            "d".repeat(32),
            "h".repeat(32)
        )),
    ];
    for entry in &good {
        let parsed = config_file::parse(&base(entry, 7)).unwrap_or_else(|e| panic!("{entry}: {e}"));
        assert_eq!(parsed.machines[0].inputs.len(), 1);
    }
}

/// (g) config format 7 round trip; format 6 and older files still load; a newer one is refused.
#[test]
fn s6_c10_config_format_7_round_trips_and_format_6_still_loads() {
    let text = "format = 7\nname = \"w\"\n[controller]\nkind = \"fake\"\n[[inputs]]\nid = \"dial\"\nhook = \"jog-input\"\nargs = [2]\n";
    let parsed = config_file::parse(text).unwrap();
    assert_eq!(parsed.format, 7);
    assert_eq!(parsed.machines[0].inputs, vec![dial_input()]);
    let again = config_file::parse(&config_file::to_text(&parsed)).unwrap();
    assert_eq!(again, parsed);
    assert!(config_file::to_text(&parsed).contains("[[machines.inputs]]"));
    // No inputs: the lowest format that holds the file is not raised by this slice.
    let plain =
        config_file::parse("format = 6\nname = \"w\"\n[controller]\nkind = \"fake\"\n").unwrap();
    assert_eq!(plain.format, 6);
    assert!(plain.machines[0].inputs.is_empty());
    assert!(!config_file::to_text(&plain).contains("inputs"));
    for format in 1..=6 {
        let old = format!("format = {format}\nname = \"w\"\n[controller]\nkind = \"fake\"\n");
        config_file::parse(&old).unwrap_or_else(|e| panic!("format {format}: {e}"));
    }
    assert!(
        config_file::parse("format = 12\nname = \"w\"\n[controller]\nkind = \"fake\"\n").is_err()
    );
}

/// (h) the connector's own check of what a name may be: not installed, a link to a file others
/// can write, not executable.
#[test]
fn s6_c01_apply_config_refuses_hooks_that_are_not_installed_or_not_safe() {
    let rig = rig(&Device::Fifo);
    let mut ctl = rig.open(ClientKind::Ctl, &rig.owner);
    let hooks = rig.dir.path().join("hooks");
    // A link to a file anybody can write.
    let elsewhere = tempfile::tempdir().unwrap();
    let target = elsewhere.path().join("evil");
    std::fs::write(&target, "#!/bin/sh\ncat >/dev/null\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::os::unix::fs::symlink(&target, hooks.join("linked")).unwrap();
    // A file that cannot run.
    std::fs::write(hooks.join("plain"), "#!/bin/sh\ncat >/dev/null\n").unwrap();
    std::fs::set_permissions(hooks.join("plain"), std::fs::Permissions::from_mode(0o644)).unwrap();
    for name in ["nosuch", "linked", "plain"] {
        let Message::Config { mut config } = answer(&mut ctl, &Message::GetConfig) else {
            panic!("no config");
        };
        config.machines[0].inputs = vec![InputConfig {
            id: "other".into(),
            hook: name.into(),
            args: vec![],
        }];
        let applied = answer(
            &mut ctl,
            &Message::ApplyConfig {
                config,
                client_name: "curvyoctl@bench".into(),
            },
        );
        assert!(
            code_of(&applied).is_some(),
            "{name} was accepted as an input hook: {applied:?}"
        );
    }
}

/// A hostile or broken device value must not kill the program: a D-pad value of `i32::MIN` on
/// the Y hat (negated by the map) panics with "attempt to negate with overflow" in a debug build.
#[test]
fn s6_c03_the_extreme_value_of_a_hat_does_not_kill_the_hook() {
    let rig = rig(&Device::Fifo);
    let mut pad = Pad::plug(&rig.marker);
    let pid = rig.hook_pid().expect("the hook runs");
    pad.event(EV_ABS, 0x11, i32::MIN);
    pad.event(EV_ABS, 0x10, i32::MIN);
    pad.event(EV_ABS, 0x10, i32::MAX);
    pad.event(EV_ABS, 0x11, i32::MAX);
    let until = Instant::now() + Duration::from_millis(1_500);
    while Instant::now() < until {
        assert_eq!(rig.hook_pid(), Some(pid), "the hook died of a device value");
        assert_eq!(rig.starts(), 1);
        std::thread::sleep(Duration::from_millis(20));
    }
}
