//! yccg-cloud criterion 104 (plan E1.4, adrs.md §e.8): 100 idle devices on 10 rooms, each
//! keeping its connection with a `Ping` every 20 s, cost the server under 256 MB of resident
//! memory and under 5 percent of one core over 10 minutes.
//!
//! The server binary runs as a child process; its CPU time is the process's over all its threads
//! (`utime + stime` of `/proc/<pid>/stat`, in clock ticks), read at the start and the end of the
//! window, and its memory is `VmRSS` of `/proc/<pid>/status` at the end. The devices' own CPU is
//! not counted. The window is 600 s; `CURVYO_BUDGET_WINDOW_S` shortens it for a local look (the
//! verdict is always over the window that ran). Linux only.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{ClientFrame, PROTOCOL_VERSION, RelayFrame, RoomId};
use futures_util::{SinkExt, StreamExt};
use support::raw_room::genesis;
use tokio_tungstenite::tungstenite::Message;

const ROOMS: u8 = 10;
const DEVICES_PER_ROOM: u8 = 10;
const RSS_LIMIT_KB: u64 = 256 * 1024;
const CPU_SHARE_LIMIT: f64 = 0.05;
const PING_EVERY: Duration = Duration::from_secs(20);

struct Server(Child);

/// Counts a device's connection down when its task ends.
struct Gone(Arc<AtomicUsize>);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The process's CPU time over all its threads, in clock ticks.
fn cpu_ticks(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    // The command name can hold spaces; the fields after it are plain.
    let (_, rest) = stat.rsplit_once(") ").unwrap();
    let fields: Vec<&str> = rest.split(' ').collect();
    // `utime` and `stime` are fields 14 and 15 of the whole line, 12 and 13 after the name.
    fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap()
}

fn rss_kb(pid: u32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .unwrap()
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .unwrap()
}

fn clock_ticks_per_second() -> f64 {
    let out = Command::new("getconf").arg("CLK_TCK").output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// One device: enters `room` as `who` (the first founds it with every device as admin), then
/// sends a `Ping` every 20 s and reads what comes. Returns once admitted; the task runs on.
async fn device(
    url: &str,
    who: IdentityKeys,
    room: RoomId,
    found: Option<Vec<u8>>,
    connected: Arc<AtomicUsize>,
) {
    let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let (mut sink, mut stream) = socket.split();
    let send = |frame: ClientFrame| Message::Binary(frame.encode().into());
    sink.send(send(ClientFrame::Hello {
        protocol: PROTOCOL_VERSION,
        room,
        since_seq: 0,
        identity: who.identity().member,
    }))
    .await
    .unwrap();
    let mut admitted = false;
    while let Some(Ok(message)) = stream.next().await {
        let Message::Binary(bytes) = message else {
            continue;
        };
        match RelayFrame::decode(&bytes).unwrap() {
            RelayFrame::Challenge { nonce } => {
                let mut signed = b"curvyo-relay-v1".to_vec();
                signed.extend_from_slice(&room.0);
                signed.extend_from_slice(&nonce);
                sink.send(send(ClientFrame::Proof {
                    signature: who.sign(&signed),
                }))
                .await
                .unwrap();
                if let Some(entry) = &found {
                    sink.send(send(ClientFrame::Keyring {
                        entry: entry.clone(),
                    }))
                    .await
                    .unwrap();
                }
            }
            RelayFrame::Welcome { .. } => {
                admitted = true;
                break;
            }
            RelayFrame::Refused { reason } => panic!("not admitted: {reason:?}"),
            _ => {}
        }
    }
    assert!(admitted, "the connection closed before its Welcome");
    connected.fetch_add(1, Ordering::SeqCst);
    tokio::spawn(async move {
        let _gone = Gone(connected);
        let mut ping = tokio::time::interval(PING_EVERY);
        loop {
            tokio::select! {
                _ = ping.tick() => {
                    if sink.send(send(ClientFrame::Ping)).await.is_err() {
                        return;
                    }
                }
                message = stream.next() => {
                    if !matches!(message, Some(Ok(_))) {
                        return;
                    }
                }
            }
        }
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e1_104_one_hundred_idle_devices_on_ten_rooms_stay_in_the_budget() {
    let window = Duration::from_secs(
        std::env::var("CURVYO_BUDGET_WINDOW_S")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(600),
    );
    let data = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(["--listen", "127.0.0.1:0", "--data"])
        .arg(data.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let server = Server(child);
    let mut line = String::new();
    let addr = loop {
        line.clear();
        assert!(
            stdout.read_line(&mut line).unwrap() > 0,
            "the server exited"
        );
        if let Some((_, rest)) = line.split_once(" event=listening address=") {
            break rest.split(' ').next().unwrap().to_owned();
        }
    };
    // Its log is read on, so a full pipe never blocks it.
    std::thread::spawn(move || for _ in stdout.lines() {});
    let url = format!("ws://{addr}/");
    let connected = Arc::new(AtomicUsize::new(0));

    for r in 0..ROOMS {
        let room = RoomId([0x40 + r; 16]);
        let keys: Vec<IdentityKeys> = (0..DEVICES_PER_ROOM)
            .map(|d| support::identity(1 + r * DEVICES_PER_ROOM + d))
            .collect();
        let admins: Vec<&IdentityKeys> = keys.iter().collect();
        let entry = genesis(&admins, room);
        for (d, who) in keys.into_iter().enumerate() {
            let found = (d == 0).then(|| entry.clone());
            device(&url, who, room, found, Arc::clone(&connected)).await;
        }
    }

    let pid = server.0.id();
    let ticks_per_second = clock_ticks_per_second();
    let start = cpu_ticks(pid);
    tokio::time::sleep(window).await;
    let used = cpu_ticks(pid) - start;
    let rss = rss_kb(pid);
    #[allow(clippy::cast_precision_loss)]
    let cpu_seconds = used as f64 / ticks_per_second;
    let share = cpu_seconds / window.as_secs_f64();
    println!(
        "server over {} s with 100 idle devices on 10 rooms: CPU {cpu_seconds:.2} s ({:.2} percent \
         of one core), resident memory {} MB",
        window.as_secs(),
        share * 100.0,
        rss / 1024
    );
    assert!(
        rss < RSS_LIMIT_KB,
        "resident memory {rss} kB, budget {RSS_LIMIT_KB} kB"
    );
    assert!(
        share < CPU_SHARE_LIMIT,
        "CPU {cpu_seconds:.2} s over {} s = {:.2} percent of one core, budget 5 percent",
        window.as_secs(),
        share * 100.0
    );
    // Every device is still connected: the server dropped none as silent.
    assert_eq!(connected.load(Ordering::SeqCst), 100);
    drop(server);
}
