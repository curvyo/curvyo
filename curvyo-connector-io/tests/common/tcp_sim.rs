//! The GRBL simulator behind a TCP listener on 127.0.0.1 (`specs/0173` adrs NT6): the same
//! driver as the pty, with a socket in place of the pty. It can drop the connection, refuse new
//! ones and go silent on cue. The simulator outlives a connection, as a machine does.
#![cfg(target_os = "linux")]
#![allow(dead_code, clippy::unwrap_used)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::grbl_sim::GrblSim;

#[derive(Default)]
struct Switches {
    stop: AtomicBool,
    /// Close the connection now.
    drop_now: AtomicBool,
    /// Accept no new connection (a closed port).
    refuse: AtomicBool,
    /// Read and say nothing (a Wi-Fi link that went quiet).
    silent: AtomicBool,
}

pub struct TcpSim {
    pub sim: Arc<Mutex<GrblSim>>,
    pub port: u16,
    switches: Arc<Switches>,
    thread: Option<JoinHandle<()>>,
}

fn serve(mut stream: TcpStream, sim: &Mutex<GrblSim>, switches: &Switches) {
    stream
        .set_read_timeout(Some(Duration::from_millis(5)))
        .unwrap();
    let mut buf = [0_u8; 512];
    while !switches.stop.load(Ordering::Relaxed) && !switches.drop_now.load(Ordering::Relaxed) {
        let n = match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
            Err(_) => return,
        };
        let out = {
            let mut sim = sim.lock().unwrap();
            if switches.silent.load(Ordering::Relaxed) {
                Vec::new()
            } else {
                sim.receive(&buf[..n]);
                sim.step()
            }
        };
        if !out.is_empty() && stream.write_all(&out).is_err() {
            return;
        }
    }
}

impl TcpSim {
    pub fn start(sim: GrblSim) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let sim = Arc::new(Mutex::new(sim));
        let switches = Arc::new(Switches::default());
        let (s, sw) = (Arc::clone(&sim), Arc::clone(&switches));
        let thread = std::thread::spawn(move || {
            let mut listener = Some(listener);
            while !sw.stop.load(Ordering::Relaxed) {
                // A refused port is a closed listener: the connector gets "connection refused".
                if sw.refuse.load(Ordering::Relaxed) {
                    listener = None;
                } else if listener.is_none() {
                    listener = TcpListener::bind(("127.0.0.1", port)).ok();
                    if let Some(l) = &listener {
                        l.set_nonblocking(true).unwrap();
                    }
                }
                let Some(l) = &listener else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                match l.accept() {
                    Ok((stream, _)) => {
                        sw.drop_now.store(false, Ordering::Relaxed);
                        serve(stream, &s, &sw);
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self {
            sim,
            port,
            switches,
            thread: Some(thread),
        }
    }

    /// Closes the connection the way a machine that was switched off does.
    pub fn drop_connection(&self) {
        self.switches.drop_now.store(true, Ordering::Relaxed);
    }

    /// Closes the port and takes no new connection until [`Self::accept_again`].
    pub fn refuse(&self) {
        self.switches.refuse.store(true, Ordering::Relaxed);
        self.drop_connection();
    }

    pub fn accept_again(&self) {
        self.switches.refuse.store(false, Ordering::Relaxed);
    }

    pub fn go_silent(&self) {
        self.switches.silent.store(true, Ordering::Relaxed);
    }
}

impl Drop for TcpSim {
    fn drop(&mut self) {
        self.switches.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
