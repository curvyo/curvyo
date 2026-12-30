//! The connector's budget of `specs/0159` criterion 103 (b): streaming a megabyte of HPGL to the
//! fake cutter (XOFF at 256 bytes) costs the connector at most 50 ms of thread CPU time, measured
//! over the hub's exchanges only, as the serial thread drives them. Asserted in release builds,
//! printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::format_collect
)]

mod common;
mod cpu_time;

use std::time::{Duration, Instant};

use common::hpgl_fake::HpglFake;
use curvyo_connector_core::{
    Dialect, FlowControl, JobKind, JobResult, MAX_CHUNK_BYTES, Message, Peer, State,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, Hub, HubSettings, SerialSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const TIMED: bool = !cfg!(debug_assertions);
const DT: Duration = Duration::from_millis(10);
const MEGABYTE: usize = 1 << 20;

/// About a megabyte of whole HPGL commands from the cut-and-draw golden.
fn megabyte() -> String {
    let path = format!(
        "{}/../curvyo-cutter-core/tests/fixtures/cutter_hpgl_cut_draw.plt",
        env!("CARGO_MANIFEST_DIR")
    );
    let golden = std::fs::read_to_string(path).unwrap();
    golden.repeat(MEGABYTE.div_ceil(golden.len()))
}

#[test]
fn p103_b_a_megabyte_of_hpgl_costs_the_connector_at_most_50_ms() {
    let dir = tempfile::tempdir().unwrap();
    let serial = SerialSettings {
        port: "/dev/ttyCutter".into(),
        baud: 9_600,
        spindle: false,
        timing: Timing::default(),
        cutter: Some(FlowControl::XonXoff),
    };
    let started = Instant::now();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Serial(serial.clone()),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    hub.attach_serial(&serial, started);
    let _ = hub.exchange(&[], started);
    let text = megabyte();
    let job_id = Uuid::from_u128(103);
    let host = Peer::host();
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    hub.handle_message(
        Message::SubmitJob {
            job_id,
            name: "megabyte".into(),
            kind: JobKind::Job,
            dialect: Dialect::Hpgl,
            mode: None,
            bytes: text.len() as u64,
            sha256,
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        &host,
        started,
    );
    let mut index = 0;
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let (part, tail) = rest.split_at(MAX_CHUNK_BYTES.min(rest.len()));
        hub.handle_message(
            Message::JobChunk {
                job_id,
                index,
                text: part.to_owned(),
            },
            &host,
            started,
        );
        index += 1;
        rest = tail;
    }
    hub.handle_message(Message::Start { job_id }, &host, started);
    assert_eq!(hub.state(), State::Running);

    let mut cutter = HpglFake::new(256, Duration::from_millis(30));
    let (mut read, mut at, mut spent) = (Vec::new(), Duration::ZERO, Duration::ZERO);
    while hub.state() == State::Running {
        at += DT;
        let (exchange, took) = cpu_time::cpu_time_of(|| hub.exchange(&read, started + at));
        spent += took;
        read = cutter.receive(&exchange.write);
        read.extend(cutter.advance(DT));
    }
    assert_eq!(
        hub.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(cutter.received, text.as_bytes());
    let per_megabyte = spent.mul_f64(MEGABYTE as f64 / text.len() as f64);
    eprintln!(
        "0159 103 b: {per_megabyte:?} of connector CPU per MB streamed (thread CPU, budget 50 ms)"
    );
    if TIMED {
        assert!(
            per_megabyte <= Duration::from_millis(50),
            "{per_megabyte:?} > 50 ms"
        );
    }
}
