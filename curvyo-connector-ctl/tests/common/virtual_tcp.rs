//! The virtual GRBL of `curvyo-connector-core` behind a TCP listener on 127.0.0.1, the machine a
//! `grbl-tcp` connector drives in the `curvyoctl settings` tests. It keeps every byte the
//! connector sent (the recording controller).
#![allow(dead_code, clippy::unwrap_used)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};

pub struct VirtualTcp {
    pub port: u16,
    pub received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl VirtualTcp {
    pub fn start() -> Self {
        Self::start_with(GrblSettings::default())
    }

    /// A machine whose settings are `settings` from the start.
    pub fn start_with(settings: GrblSettings) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let grbl = Arc::new(Mutex::new(VirtualGrbl::new(settings)));
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, s) = (Arc::clone(&received), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::yield_now();
                    continue;
                };
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut buf = [0_u8; 512];
                while !s.load(Ordering::Relaxed) {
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
                    let out = {
                        let mut g = grbl.lock().unwrap();
                        g.receive(&buf[..n]);
                        g.advance(0.2)
                    };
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

    /// Every byte the connector sent so far, as text.
    pub fn sent(&self) -> String {
        String::from_utf8_lossy(&self.received.lock().unwrap()).into_owned()
    }

    /// The lines that set a value (`$n=v`), in order. A status request is the single byte `?`
    /// with no line end, so it can stand before a line; a controller takes it out of the stream.
    pub fn writes(&self) -> Vec<String> {
        self.sent()
            .lines()
            .filter(|l| l.contains('='))
            .map(|l| l.trim_start_matches('?').to_owned())
            .collect()
    }
}

impl Drop for VirtualTcp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}
