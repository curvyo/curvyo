//! `specs/yccg-cloud` criterion 55, the c1 part: a workspace's name, its documents' names and the
//! summaries of the File tab's rows (the workspace list's registers and the devices list's
//! `summaries`) never reach the server in a readable form. Real `ClientSession`s over real
//! `WebSocket`s to the server started in-process push a workspace list and a devices list that
//! carry a marker; afterwards no marker and no plaintext fragment is in the data directory, the
//! server's log or any byte that crossed either socket.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use curvyo_document_core::{
    ByteCount, Created, DevicesList, DocumentSummary, DocumentVersion, UnixMillis, WorkspaceList,
    WorkspaceSummary,
};
use curvyo_sync_core::{
    ClientOutput, ClientSession, RecordKind, RoomId, SessionConfig, SessionEvent, SessionStart,
};
use futures_util::{SinkExt, StreamExt};
use support::{Captured, identity, now, start};
use tokio_tungstenite::tungstenite::Message;

const MARKER: &str = "ZQX-CLOUD-4417";
/// A size no record holds by chance, written as a register and as a summary.
const BYTES: u64 = 4_417_000_123;
/// A time likewise (Unix milliseconds).
const MODIFIED: i64 = 1_744_170_004_417;
const WORKSPACE: [u8; 16] = [0x44; 16];
const GROUP: RoomId = RoomId([0x45; 16]);

/// One client whose every byte on the socket, both ways, is kept.
struct Wire {
    session: ClientSession,
    socket: Option<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
    url: String,
    /// The list's plaintext, sealed as the room's snapshot when the relay asks for one.
    snapshot: Vec<u8>,
    bytes: Vec<u8>,
}

impl Wire {
    fn new(n: u8, url: &str, room: RoomId, snapshot: Vec<u8>) -> Self {
        let config = SessionConfig {
            room,
            identity: identity(n),
            peer_id: u64::from(n),
            nonce_seed: [n; 32],
            entropy_seed: [n.wrapping_add(1); 32],
            since_seq: 0,
            start: SessionStart::Share,
        };
        Self {
            session: ClientSession::new(config, now()).unwrap(),
            socket: None,
            url: url.to_owned(),
            snapshot,
            bytes: Vec::new(),
        }
    }

    async fn carry_out(&mut self) {
        loop {
            let outputs = self.session.drain();
            if outputs.is_empty() {
                return;
            }
            for output in outputs {
                match output {
                    ClientOutput::Connect => {
                        match tokio_tungstenite::connect_async(&self.url).await {
                            Ok((socket, _)) => {
                                self.socket = Some(socket);
                                self.session.connected(now());
                            }
                            Err(_) => self.session.disconnected(now()),
                        }
                    }
                    ClientOutput::Send(bytes) => {
                        self.bytes.extend_from_slice(&bytes);
                        if let Some(socket) = self.socket.as_mut() {
                            socket.send(Message::Binary(bytes.into())).await.unwrap();
                        }
                    }
                    ClientOutput::Close => {
                        if let Some(mut socket) = self.socket.take() {
                            let _ = socket.close(None).await;
                        }
                    }
                    ClientOutput::Event(SessionEvent::SnapshotDue { covers_seq }) => {
                        let snapshot = self.snapshot.clone();
                        self.session.upload_snapshot(&snapshot, covers_seq).unwrap();
                    }
                    ClientOutput::Event(_) => {}
                }
            }
        }
    }

    async fn step(&mut self) {
        self.carry_out().await;
        while let Some(socket) = self.socket.as_mut() {
            match tokio::time::timeout(Duration::from_millis(2), socket.next()).await {
                Ok(Some(Ok(Message::Binary(bytes)))) => {
                    self.bytes.extend_from_slice(&bytes);
                    self.session.received(&bytes, now());
                }
                Ok(Some(Ok(_))) => {}
                Err(_) => break,
                Ok(Some(Err(_)) | None) => {
                    self.socket = None;
                    self.session.disconnected(now());
                }
            }
            self.carry_out().await;
        }
        self.session.tick(now());
        self.carry_out().await;
    }
}

async fn run(wires: &mut [&mut Wire], limit: Duration, done: impl Fn(&[&mut Wire]) -> bool) {
    let started = Instant::now();
    while started.elapsed() < limit && !done(wires) {
        for wire in wires.iter_mut() {
            wire.step().await;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(done(wires), "the clients did not get there in time");
}

/// The workspace list of a workspace a browser made: a folder and a document named with the
/// marker, the document's registers set.
fn workspace_list() -> WorkspaceList {
    let list = WorkspaceList::new(7);
    let created = |n: u8| Created {
        at: 1_800_000_000,
        id: [n; 16],
    };
    let folder = list
        .create_folder(None, &format!("{MARKER} Parts"), created(1))
        .unwrap();
    let node = list
        .create_document(
            Some(folder),
            &format!("{MARKER} Lid"),
            [0x46; 16],
            created(2),
        )
        .unwrap();
    list.set_document_summary(
        node,
        DocumentSummary {
            modified: UnixMillis::new(MODIFIED),
            bytes: ByteCount(BYTES),
            pages: 3,
        },
    )
    .unwrap();
    list
}

/// The group's devices list naming the workspace with the marker and holding its summary.
fn devices_list() -> DevicesList {
    let list = DevicesList::new(8);
    list.switch_workspace(WORKSPACE, &format!("{MARKER} Box job"), true)
        .unwrap();
    list.set_summary(
        WORKSPACE,
        &WorkspaceSummary {
            modified: Some(UnixMillis::new(MODIFIED)),
            bytes: Some(ByteCount(BYTES)),
            documents: Some(1),
        },
    )
    .unwrap();
    list
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for item in fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        if path.file_name().is_some_and(|n| n == "admin.sock") {
            continue;
        }
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The 16-byte windows of `plain` with at least eight distinct byte values.
fn fragments(plain: &[u8]) -> Vec<&[u8]> {
    plain
        .windows(16)
        .filter(|w| {
            let mut seen = [false; 256];
            w.iter().for_each(|&b| seen[usize::from(b)] = true);
            seen.iter().filter(|&&s| s).count() >= 8
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn names_and_summaries_reach_the_server_only_sealed() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());

    let workspace = workspace_list();
    let devices = devices_list();
    let list_plain = workspace.snapshot().unwrap();
    let devices_plain = devices.snapshot().unwrap();
    let list_update = workspace.export_updates(&DocumentVersion::never()).unwrap();
    let devices_update = devices.export_updates(&DocumentVersion::never()).unwrap();
    for plain in [&list_plain, &devices_plain, &list_update, &devices_update] {
        assert!(
            contains(plain, MARKER.as_bytes()),
            "the plaintext holds the marker, so the search below means something"
        );
    }

    let mut room = Wire::new(1, &url, RoomId(WORKSPACE), list_plain.clone());
    let mut group = Wire::new(1, &url, GROUP, devices_plain.clone());
    run(&mut [&mut room, &mut group], Duration::from_secs(10), |w| {
        w.iter().all(|w| w.session.is_online())
    })
    .await;
    room.session
        .push(RecordKind::Update, list_update.clone())
        .unwrap();
    group
        .session
        .push(RecordKind::Update, devices_update.clone())
        .unwrap();
    let start_bytes = files(data.path()).values().map(Vec::len).sum::<usize>();
    run(
        &mut [&mut room, &mut group],
        Duration::from_secs(10),
        |_| files(data.path()).values().map(Vec::len).sum::<usize>() > start_bytes,
    )
    .await;
    // A few more turns so every acknowledgement crossed the sockets too.
    for _ in 0..20 {
        room.step().await;
        group.step().await;
    }
    server.shutdown().await.unwrap();

    let mut seen: Vec<(String, Vec<u8>)> = files(data.path())
        .into_iter()
        .map(|(path, bytes)| (path.display().to_string(), bytes))
        .collect();
    seen.push(("log".to_owned(), log.bytes()));
    seen.push(("workspace socket".to_owned(), room.bytes.clone()));
    seen.push(("group socket".to_owned(), group.bytes.clone()));
    assert!(
        seen.iter()
            .any(|(name, _)| name.contains(&curvyo_sync_server::room_hex(GROUP)))
    );
    let numbers: [Vec<u8>; 6] = [
        BYTES.to_string().into_bytes(),
        MODIFIED.to_string().into_bytes(),
        BYTES.to_le_bytes().to_vec(),
        BYTES.to_be_bytes().to_vec(),
        MODIFIED.to_le_bytes().to_vec(),
        MODIFIED.to_be_bytes().to_vec(),
    ];
    for (name, bytes) in &seen {
        assert!(
            !contains(bytes, MARKER.as_bytes()),
            "{name} holds the marker"
        );
        for number in &numbers {
            assert!(!contains(bytes, number), "{name} holds a summary value");
        }
        for plain in [&list_plain, &devices_plain, &list_update, &devices_update] {
            for fragment in fragments(plain) {
                assert!(
                    !contains(bytes, fragment),
                    "{name} holds a plaintext fragment"
                );
            }
        }
    }
}
