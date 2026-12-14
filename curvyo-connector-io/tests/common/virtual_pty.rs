//! The virtual GRBL of `curvyo-connector-core` behind a pseudo-terminal, its clock fast, and a
//! paired connection to a connector whose grbl-serial controller drives it (`specs/0161`).
#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{ClientKind, State};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, Connection, connect, connect_as, open_paired, open_paired_as,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, SerialSettings};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerConfig};
use serialport::{SerialPort as _, TTYPort};

use super::{WAIT, state_of, wait_state};

/// The virtual GRBL behind a pty reached through `link`, its clock fast.
pub struct VirtualPty {
    pub grbl: Arc<Mutex<VirtualGrbl>>,
    /// Every byte the connector sent to the machine, in order (the recording controller).
    pub received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    /// While set, the machine's clock stands still: a dwell never ends by itself.
    pub frozen: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl VirtualPty {
    pub fn plug(link: &std::path::Path) -> Self {
        Self::plug_with(link, &[])
    }

    /// [`plug`](Self::plug) with more settings, such as `$22=1` for a machine that homes.
    pub fn plug_with(link: &std::path::Path, extra: &[(u16, &str)]) -> Self {
        let mut settings = GrblSettings::default();
        for (n, v) in [(30, "12000"), (130, "300"), (131, "300"), (132, "60")] {
            settings.set(n, v).unwrap();
        }
        for (n, v) in extra {
            settings.set(*n, v).unwrap();
        }
        let grbl = Arc::new(Mutex::new(VirtualGrbl::new(settings)));
        let (mut master, slave) = TTYPort::pair().unwrap();
        std::os::unix::fs::symlink(slave.name().unwrap(), link).unwrap();
        drop(slave);
        let stop = Arc::new(AtomicBool::new(false));
        let received = Arc::new(Mutex::new(Vec::new()));
        let frozen = Arc::new(AtomicBool::new(false));
        let (g, s, rec) = (Arc::clone(&grbl), Arc::clone(&stop), Arc::clone(&received));
        let fz = Arc::clone(&frozen);
        let thread = std::thread::spawn(move || {
            master.set_timeout(Duration::from_millis(5)).unwrap();
            let mut buf = [0_u8; 512];
            while !s.load(Ordering::Relaxed) {
                let n = master.read(&mut buf).unwrap_or(0);
                rec.lock().unwrap().extend_from_slice(&buf[..n]);
                let out = {
                    let mut g = g.lock().unwrap();
                    g.receive(&buf[..n]);
                    // Arcs run as many short chords, slower on the machine clock than lines.
                    g.advance(if fz.load(Ordering::Relaxed) { 0.0 } else { 0.2 })
                };
                if !out.is_empty() {
                    let _ = master.write_all(&out);
                }
            }
        });
        Self {
            grbl,
            received,
            stop,
            frozen,
            thread: Some(thread),
        }
    }
}

impl Drop for VirtualPty {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

pub fn server(link: &std::path::Path, dir: &std::path::Path, spindle: bool) -> RunningServer {
    RunningServer::start(&ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.join("state"),
        controller: ControllerChoice::Serial(SerialSettings {
            port: link.to_str().unwrap().to_owned(),
            baud: 115_200,
            spindle,
            timing: Timing {
                retry: Duration::from_millis(100),
                identify: Duration::from_secs(2),
                poll_fast: Duration::from_millis(50),
                poll_slow: Duration::from_millis(200),
                ..Timing::default()
            },
            cutter: None,
        }),
        require_local_start: false,
        connector_name: "Test connector".to_owned(),
        issue_code: false,
    })
    .unwrap()
}

/// A connector in `spindle` mode or not on the virtual GRBL, paired and `Idle`: `run` gets the
/// connection, the machine and the state directory; its answer comes back once the connector
/// is shut down.
pub fn connected<T>(
    spindle: bool,
    run: impl FnOnce(&mut Connection, &Arc<Mutex<VirtualGrbl>>, &Path) -> T,
) -> T {
    connected_with(spindle, |c, pty, state| run(c, &pty.grbl, state))
}

/// [`connected`] with the whole virtual machine, its recording of the bytes included.
pub fn connected_with<T>(
    spindle: bool,
    run: impl FnOnce(&mut Connection, &VirtualPty, &Path) -> T,
) -> T {
    connected_with_settings(spindle, &[], run)
}

/// [`connected_with`] on a machine with `extra` settings.
pub fn connected_with_settings<T>(
    spindle: bool,
    extra: &[(u16, &str)],
    run: impl FnOnce(&mut Connection, &VirtualPty, &Path) -> T,
) -> T {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("ttyVGRBL");
    let pty = VirtualPty::plug_with(&link, extra);
    let server = server(&link, dir.path(), spindle);
    let address = server.addr().to_string();
    let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "Laptop",
            Instant::now() + WAIT,
        )
        .unwrap();
    let (mut c, first) =
        open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT).unwrap();
    let state = state_of(&first);
    if !extra.is_empty() && state != State::Idle {
        // A machine that homes powers up locked (`$22=1`): the maker unlocks it first.
        if state != State::Alarm {
            wait_state(&mut c, State::Alarm);
        }
        c.send(&curvyo_connector_core::Message::Unlock).unwrap();
        wait_state(&mut c, State::Idle);
    } else if state != State::Idle {
        wait_state(&mut c, State::Idle);
    }
    let answer = run(&mut c, &pty, &dir.path().join("state"));
    server.shutdown();
    drop(pty);
    answer
}

/// [`connected_with`] and a second paired connection that greets as `curvyoctl` (the lock calls
/// of ADR xw54 are its own): `run` gets the app's and the command line's connection.
pub fn connected_with_ctl<T>(
    run: impl FnOnce(&mut Connection, &mut Connection, &VirtualPty, &Path) -> T,
) -> T {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("ttyVGRBL");
    let pty = VirtualPty::plug(&link);
    let server = server(&link, dir.path(), false);
    let address = server.addr().to_string();
    let pair = |kind: ClientKind, name: &str, code: String| {
        let record = connect_as(kind, &address, PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(&code, name, Instant::now() + WAIT)
            .unwrap();
        open_paired_as(kind, &address, record.spki, &record.token, CONNECT_TIMEOUT).unwrap()
    };
    let (mut app, first) = pair(ClientKind::App, "Laptop", server.current_code().unwrap());
    if state_of(&first) != State::Idle {
        wait_state(&mut app, State::Idle);
    }
    let (mut ctl, _) = pair(
        ClientKind::Ctl,
        "curvyoctl@test",
        server.new_code().unwrap(),
    );
    let answer = run(&mut app, &mut ctl, &pty, &dir.path().join("state"));
    server.shutdown();
    drop(pty);
    answer
}
