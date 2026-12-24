//! SIGKILL during writes (`specs/yccg-cloud` criterion 102, plan E2.2): five devices write into
//! five rooms of the server binary, which is killed at random points (the seed is printed) and
//! started again on the same directory each time. It starts without repair, every write a device
//! received an `Ack` for is in its room (a member that reads the room from its start gets it, as
//! a record or under a snapshot that covers it), and a start that cut torn tails says so in UX
//! notes 23.2's words, with no room id. Ten points are nightly (`e2_nightly_...`), two in the gate.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds};
use curvyo_sync_core::{RecordKind, RoomId, SessionEvent, SessionStart};
use support::{Device, run_until};

const WRITERS: u8 = 5;

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

/// The server binary on `data`, listening on `listen`; its stdout lines are collected.
struct Process {
    child: Child,
    lines: Arc<Mutex<Vec<String>>>,
    addr: String,
}

fn spawn(data: &Path, listen: &str) -> Process {
    let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(["--listen", listen, "--data", data.to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let addr = first
        .split_once(" event=listening address=")
        .and_then(|(_, r)| r.split(' ').next())
        .unwrap_or_else(|| panic!("first line {first:?}"))
        .to_owned();
    let lines = Arc::new(Mutex::new(vec![first]));
    let sink = lines.clone();
    std::thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            sink.lock().unwrap().push(line);
        }
    });
    Process { child, lines, addr }
}

/// A seeded splitmix64.
struct Random(u64);

impl Random {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % below
    }
}

fn acked(device: &Device) -> BTreeSet<u64> {
    device
        .events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::Acked { seq, .. } => Some(*seq),
            _ => None,
        })
        .collect()
}

/// A member with `writer`'s keys reads `room` from its start: the sequences it holds (records
/// and, for a snapshot, every sequence up to the one it covers).
async fn read_back(n: u8, url: &str, room: RoomId, writer: &Device) -> (BTreeSet<u64>, u64) {
    let mut reader = Device::start(
        n,
        url,
        room,
        SessionStart::Member {
            keyring: writer.session.keyring_entries(),
            epoch_keys: writer.session.epoch_keys(),
        },
    );
    assert!(
        run_until(&mut [&mut reader], Duration::from_secs(20), |d| d[0]
            .is_online())
        .await
        .is_some(),
        "room {room:?}: a member reads the room after the restart"
    );
    let mut seqs = BTreeSet::new();
    let mut covered = 0;
    for event in &reader.events {
        if let SessionEvent::Remote { seq, kind, .. } = event {
            if *kind == RecordKind::Snapshot {
                covered = covered.max(*seq);
            } else {
                seqs.insert(*seq);
            }
        }
    }
    (seqs, covered)
}

async fn killed_at_random_points(points: u32) {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let seed = since.as_secs().wrapping_mul(1_000_000_007) ^ u64::from(since.subsec_nanos());
    println!("seed {seed}");
    let mut random = Random(seed);
    let data = tempfile::tempdir().unwrap();
    let mut process = spawn(data.path(), "127.0.0.1:0");
    let listen = process.addr.clone();
    let url = format!("ws://{listen}/");
    let mut writers: Vec<(RoomId, Device)> = (0..WRITERS)
        .map(|w| {
            let doc = Document::new(100);
            rect(&doc, 0.0);
            let room = RoomId([0x60 + w; 16]);
            (room, Device::share(10 + w, &url, room, doc))
        })
        .collect();
    let mut cut_lines = 0;
    for point in 0..points {
        let mut all: Vec<&mut Device> = writers.iter_mut().map(|(_, d)| d).collect();
        assert!(
            run_until(&mut all, Duration::from_secs(20), |d| d
                .iter()
                .all(|x| x.is_online()))
            .await
            .is_some(),
            "seed {seed}, point {point}: the writers are online"
        );
        // Write until a random number of acknowledgements, then SIGKILL in the middle of it.
        let before: usize = writers.iter().map(|(_, d)| acked(d).len()).sum();
        let target = before + 5 + usize::try_from(random.next(80)).unwrap();
        let start = Instant::now();
        let mut x = 0.0;
        while writers.iter().map(|(_, d)| acked(d).len()).sum::<usize>() < target
            && start.elapsed() < Duration::from_secs(2)
        {
            for (_, device) in &mut writers {
                // A few writes in flight per device, so a kill always meets some.
                if device.session.waiting() < 4 {
                    x += 1.0;
                    device.edit(|d| rect(d, x));
                }
                device.step().await;
            }
        }
        process.child.kill().unwrap();
        process.child.wait().unwrap();
        process = spawn(data.path(), &listen);
        for line in process.lines.lock().unwrap().iter() {
            if line.contains("event=cut-unfinished-writes") {
                cut_lines += 1;
                let msg = line.split_once(" msg=").unwrap().1;
                let n = msg
                    .trim_start_matches("\"Cut unfinished writes in ")
                    .split(' ')
                    .next()
                    .unwrap();
                let rooms = if n == "1" { "room" } else { "rooms" };
                assert_eq!(
                    msg,
                    format!(
                        "\"Cut unfinished writes in {n} {rooms}; they were never acknowledged.\""
                    )
                );
            }
        }
        for (i, (room, writer)) in writers.iter().enumerate() {
            let (seqs, covered) =
                read_back(10 + u8::try_from(i).unwrap(), &url, *room, writer).await;
            assert!(
                !acked(writer).is_empty(),
                "seed {seed}: the writer was acknowledged"
            );
            for seq in acked(writer) {
                assert!(
                    seq <= covered || seqs.contains(&seq),
                    "seed {seed}, point {point}: the acknowledged record {seq} is missing"
                );
            }
        }
    }
    println!("{cut_lines} of {points} starts cut torn tails");
    process.child.kill().unwrap();
    let _ = process.child.wait();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_sigkill_during_writes_keeps_every_acknowledged_write() {
    killed_at_random_points(2).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_nightly_sigkill_at_ten_random_points_under_five_writers() {
    killed_at_random_points(10).await;
}

/// UX notes 23.2: a torn tail in one room gives one start line without a room id; the next start
/// says nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_a_start_that_cut_a_torn_tail_says_so_once() {
    let data = tempfile::tempdir().unwrap();
    let mut process = spawn(data.path(), "127.0.0.1:0");
    let url = format!("ws://{}/", process.addr);
    let doc = Document::new(100);
    rect(&doc, 0.0);
    let room = RoomId([0x6f; 16]);
    let mut writer = Device::share(30, &url, room, doc);
    writer.edit(|d| rect(d, 1.0));
    assert!(
        run_until(&mut [&mut writer], Duration::from_secs(20), |d| !acked(
            d[0]
        )
        .is_empty())
        .await
        .is_some()
    );
    process.child.kill().unwrap();
    process.child.wait().unwrap();
    let log = data.path().join("6f".repeat(16)).join("log");
    let mut bytes = std::fs::read(&log).unwrap();
    bytes.extend_from_slice(&[1, 0, 0, 0, 9, 9]);
    std::fs::write(&log, bytes).unwrap();
    let mut process = spawn(data.path(), "127.0.0.1:0");
    let wanted = "msg=\"Cut unfinished writes in 1 room; they were never acknowledged.\"";
    let deadline = Instant::now() + Duration::from_secs(10);
    let seen = loop {
        let lines = process.lines.lock().unwrap().clone();
        if lines.iter().any(|l| l.contains("event=startup-scan")) || Instant::now() > deadline {
            break lines;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    std::thread::sleep(Duration::from_millis(200));
    let seen = [seen, process.lines.lock().unwrap().clone()].concat();
    let cut: Vec<&String> = seen.iter().filter(|l| l.contains(wanted)).collect();
    assert!(!cut.is_empty(), "{seen:?}");
    assert!(
        cut.iter()
            .all(|l| !l.contains(&"6f".repeat(16)) && !l.contains("6f6f6f6f"))
    );
    process.child.kill().unwrap();
    process.child.wait().unwrap();
    let mut again = spawn(data.path(), "127.0.0.1:0");
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        again
            .lines
            .lock()
            .unwrap()
            .iter()
            .all(|l| !l.contains("event=cut-unfinished-writes"))
    );
    again.child.kill().unwrap();
    let _ = again.child.wait();
}
