//! Tests of one machine's link with virtual controllers.

use curvyo_connector_core::virtual_duet::VirtualDuet;

use super::*;
use crate::hub::{ControllerChoice, HubSettings};
use crate::spki::SpkiHash;

/// The virtual Duet as a stream: what is written is received, what it answers is read; once
/// it closed the connection and has nothing left to say, a read fails as a closed port does
/// on Windows (`ConnectionAborted`).
struct Loop {
    duet: VirtualDuet,
    pending: Vec<u8>,
}

impl Read for Loop {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty() {
            self.pending = self.duet.advance(0.05);
        }
        if self.pending.is_empty() {
            let kind = if self.duet.closed() {
                IoKind::ConnectionAborted
            } else {
                IoKind::TimedOut
            };
            return Err(kind.into());
        }
        let n = self.pending.len().min(buf.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

impl Write for Loop {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.duet.receive(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// S3j-C10: the Duet's web port closing after an answer is no loss: the stream is dropped at
/// once to be opened again, the hub keeps its controller and nothing is said.
#[test]
fn s3j_c10_a_connection_aborted_after_a_closing_answer_reopens_without_a_loss() {
    let dir = tempfile::tempdir().unwrap();
    let tcp = TcpSettings {
        host: "127.0.0.1".into(),
        port: 80,
        spindle: false,
        timing: crate::grbl::Timing::default(),
    };
    let duet = DuetSettings {
        tcp,
        config_g: None,
    };
    let name = duet.tcp.link_name();
    let (hub, notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Duet(duet.clone()),
            require_local_start: false,
            connector_name: "Test mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        Instant::now(),
    );
    let hub = Arc::new(hub);
    hub.attach_linked(&name, Instant::now());
    let mut link = Link {
        endpoint: Endpoint::Duet(duet),
        hub: Arc::clone(&hub),
        stream: Some(Box::new(Loop {
            duet: VirtualDuet::new(false),
            pending: Vec::new(),
        })),
        claim: None,
        next_try: Instant::now() + Duration::from_hours(1),
        last_problem: None,
        said_retry: false,
        next_pin: Instant::now(),
    };
    let mut buf = [0_u8; 1024];
    for _ in 0..400 {
        if link.stream.is_none() {
            break;
        }
        link.turn(&mut buf);
    }
    assert!(link.stream.is_none(), "the aborted stream was kept");
    assert!(
        link.next_try <= Instant::now(),
        "the reopen waits for the retry"
    );
    assert!(notices.try_recv().is_err(), "a notice was printed");
    assert!(
        hub.board_closed(&name),
        "the hub lost its controller or forgot the close"
    );
}

/// A stream that records what is written and panics when read: a fault in the thread's turn
/// outside the controller's own calls.
struct Faulty(Arc<std::sync::Mutex<Vec<u8>>>);

impl Read for Faulty {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        panic!("the read panics");
    }
}

impl Write for Faulty {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn c11_a_panic_of_the_link_turn_stops_the_machine_and_closes_the_port() {
    let dir = tempfile::tempdir().unwrap();
    let tcp = TcpSettings {
        host: "127.0.0.1".into(),
        port: 23,
        spindle: false,
        timing: crate::grbl::Timing::default(),
    };
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Tcp(tcp.clone()),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        Instant::now(),
    );
    let hub = Arc::new(hub);
    hub.attach_tcp(&tcp, Instant::now());
    let written = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut link = Link {
        endpoint: Endpoint::Tcp(tcp),
        hub: Arc::clone(&hub),
        stream: Some(Box::new(Faulty(Arc::clone(&written)))),
        claim: None,
        next_try: Instant::now(),
        last_problem: None,
        said_retry: false,
        next_pin: Instant::now(),
    };
    link.guarded_turn(&mut [0_u8; 16]);
    assert!(link.stream.is_none(), "the port stays open");
    assert_eq!(*written.lock().unwrap(), SAFETY);
    assert_eq!(hub.state(), curvyo_connector_core::State::NoController);
}
