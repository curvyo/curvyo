//! `specs/yccg-cloud` plan D3.6, criterion 70 (whole run): a job whose name and G-code carry a
//! unique marker is sent and run through a real `curvyo-sync-server` process `S` to a real
//! connector `K`; the marker is then found in none of: `S`'s data directory (every file, the audit
//! log included), `S`'s log (its stdout), the operator's admin listings, and the relay frames both
//! ways of every connection to `S`, captured on a hop in front of it and unmasked. The control:
//! the marker did reach `K` (its `jobs.log` names the job), and the capture's parser does see the
//! room id that `Hello` carries in clear. Criterion 108 (stage e3): a metrics scrape of `S` after
//! the job holds neither the marker, nor the room id, nor the connector's name, and `S`'s log
//! at the default level holds no room id; the control: the scrape counts the connections.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

use super::d2_check_yccg::cloud_relay::ROOM;
use super::d2_check_yccg::{D2, METRICS_TOKEN, sync_server_bin};
use curvyo_connector_core::{JobKind, JobResult, JobShape, Message, State, Uuid, job_messages};

const MARKER: &str = "ZQXMARK7c3e91";
const MARKER_NAME: &str = "ZQXMARK7c3e91-lid.gcode";

/// Every byte of every connection through the hop: one buffer per connection and direction.
type Capture = Arc<Mutex<Vec<Arc<Mutex<Vec<u8>>>>>>;

/// A TCP hop in front of `to` that keeps a copy of everything; its `ws://` address.
fn hop(to: &str) -> (String, Capture) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let front = format!("ws://{}", listener.local_addr().unwrap());
    let to = to.trim_start_matches("ws://").to_owned();
    let capture: Capture = Arc::default();
    let streams = capture.clone();
    std::thread::spawn(move || {
        for client in listener.incoming().map_while(Result::ok) {
            let Ok(server) = TcpStream::connect(&to) else {
                continue;
            };
            for (from, into) in [
                (client.try_clone().unwrap(), server.try_clone().unwrap()),
                (server, client),
            ] {
                let copy = Arc::new(Mutex::new(Vec::new()));
                streams.lock().unwrap().push(copy.clone());
                std::thread::spawn(move || pump(from, into, &copy));
            }
        }
    });
    (front, capture)
}

fn pump(mut from: TcpStream, mut into: TcpStream, copy: &Mutex<Vec<u8>>) {
    let mut buffer = [0u8; 16 * 1024];
    while let Ok(n) = from.read(&mut buffer) {
        if n == 0 || into.write_all(&buffer[..n]).is_err() {
            break;
        }
        copy.lock().unwrap().extend_from_slice(&buffer[..n]);
    }
    let _ = into.shutdown(Shutdown::Write);
}

/// The payloads of the WebSocket frames of one direction, unmasked and joined, after the HTTP
/// upgrade.
fn payloads(stream: &[u8]) -> Vec<u8> {
    let Some(head) = stream.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Vec::new();
    };
    let mut at = head + 4;
    let mut out = Vec::new();
    while at + 2 <= stream.len() {
        let masked = stream[at + 1] & 0x80 != 0;
        let mut len = usize::from(stream[at + 1] & 0x7f);
        at += 2;
        if len == 126 {
            len = usize::from(u16::from_be_bytes([stream[at], stream[at + 1]]));
            at += 2;
        } else if len == 127 {
            len = usize::try_from(u64::from_be_bytes(stream[at..at + 8].try_into().unwrap()))
                .unwrap();
            at += 8;
        }
        let key = if masked {
            let key = [stream[at], stream[at + 1], stream[at + 2], stream[at + 3]];
            at += 4;
            Some(key)
        } else {
            None
        };
        let end = (at + len).min(stream.len());
        out.extend(
            stream[at..end]
                .iter()
                .enumerate()
                .map(|(i, b)| key.map_or(*b, |k| b ^ k[i % 4])),
        );
        at = end;
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Every file below `dir` that holds `needle`.
fn files_holding(dir: &Path, needle: &[u8]) -> Vec<String> {
    let mut hits = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            hits.extend(files_holding(&path, needle));
        } else if let Ok(bytes) = std::fs::read(&path)
            && contains(&bytes, needle)
        {
            hits.push(path.display().to_string());
        }
    }
    hits
}

/// `GET /metrics` on `at` with the bearer token: the status line and the body.
fn scrape(at: &str) -> (String, String) {
    let mut stream = TcpStream::connect(at).unwrap();
    write!(
        stream,
        "GET /metrics HTTP/1.1\r\nHost: {at}\r\nAuthorization: Bearer {METRICS_TOKEN}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    (
        head.lines().next().unwrap_or("").to_owned(),
        body.to_owned(),
    )
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// Every listing of `admin` on `S`'s data directory, exit code ignored.
fn admin_output(data: &Path) -> String {
    let mut all = String::new();
    for listing in ["rooms", "settings", "accounts", "identities"] {
        let output = Command::new(sync_server_bin())
            .args(["admin", listing, "--data"])
            .arg(data)
            .output()
            .unwrap();
        all.push_str(&String::from_utf8_lossy(&output.stdout));
        all.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    all
}

#[test]
fn d3_70_the_marker_of_a_job_is_nowhere_on_the_cloud_server() {
    let mut capture = None;
    let mut d2 = D2::start_via(|url| {
        let (front, streams) = hop(url);
        capture = Some(streams);
        front
    });
    let capture = capture.unwrap();
    let job_id = Uuid::from_u128(0x70);
    let text = format!("; {MARKER}\nG0 X1\nG1 X2 F100 ; {MARKER}\nG1 X3\n");
    let (submit, chunks) = job_messages(
        job_id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        MARKER_NAME,
        &text,
    );
    d2.app.send(&submit);
    for chunk in chunks {
        d2.app.send(&chunk);
    }
    d2.app
        .wait_for("JobAccepted", |m| matches!(m, Message::JobAccepted { .. }));
    d2.app.send(&Message::Start { job_id });
    let done = d2.app.wait_for("the job's end", |m| {
        matches!(
            m,
            Message::Status {
                state: State::Done { .. },
                ..
            }
        )
    });
    assert!(
        matches!(
            done,
            Message::Status {
                state: State::Done {
                    result: JobResult::Completed
                },
                ..
            }
        ),
        "{done:?}"
    );
    // The control: the marker went through the cloud to the connector.
    assert!(d2.jobs_log().contains(MARKER), "{}", d2.jobs_log());

    let marker = MARKER.as_bytes();
    let data_hits = files_holding(d2.data.path(), marker);
    assert!(data_hits.is_empty(), "the data directory: {data_hits:?}");
    let log = d2.s.lines().join("\n");
    assert!(!log.is_empty() && !log.contains(MARKER), "S's log: {log}");
    let admin = admin_output(d2.data.path());
    assert!(admin.contains("ROOM"), "{admin}");
    assert!(!admin.contains(MARKER), "the admin output: {admin}");

    // Criterion 108: the metrics scrape and the log at the default level.
    let (status, metrics) = scrape(&d2.metrics);
    assert!(status.contains(" 200 "), "{status}");
    assert!(
        metrics.contains("curvyo_connections{kind=\"room\"}"),
        "{metrics}"
    );
    let room = hex(&ROOM.0);
    for (what, text) in [("the metrics", metrics.as_str()), ("S's log", log.as_str())] {
        assert!(!text.contains(MARKER), "{what}: the marker");
        assert!(!text.contains(&room[..8]), "{what}: the room id");
        assert!(
            !text.contains("workshop-laser"),
            "{what}: the connector's name"
        );
    }

    let streams = capture.lock().unwrap();
    assert!(streams.len() >= 4, "too few connections captured");
    let mut room_seen = false;
    for (n, stream) in streams.iter().enumerate() {
        let bytes = stream.lock().unwrap();
        let frames = payloads(&bytes);
        room_seen |= contains(&frames, &ROOM.0);
        assert!(
            !contains(&frames, marker) && !contains(&bytes, marker),
            "the marker on the wire, stream {n}"
        );
    }
    assert!(room_seen, "the capture's parser found no room id");
}
