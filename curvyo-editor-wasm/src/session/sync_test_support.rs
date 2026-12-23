//! The test network of the sharing tests (`specs/0092-cooperative-editing`): editing sessions
//! against one in-process relay, with the transport carried out as the host would
//! (`TransportAction`s) on a virtual clock.

use std::collections::VecDeque;

use curvyo_sync_core::{
    ClientFrame, ConnectionId, MemoryStore, Millis, RefusalReason, Relay, RelayFrame, RelayOutput,
};
use serde_json::Value;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync::{SyncSeeds, TransportAction};

pub(super) const STEP_MS: u64 = 10;
pub(super) const START_MS: u64 = 1_800_000_000_000;
pub(super) const ROOM: [u8; 16] = [0x5a; 16];
pub(super) const SERVER: &str = "ws://127.0.0.1:8787";

pub(super) fn seeds(device: u8, salt: u8) -> SyncSeeds {
    let mut identity = [0; 64];
    for (i, b) in identity.iter_mut().enumerate() {
        *b = device
            .wrapping_mul(29)
            .wrapping_add(u8::try_from(i).unwrap());
    }
    SyncSeeds {
        identity,
        nonce: [device.wrapping_add(salt); 32],
        entropy: [device.wrapping_mul(7).wrapping_add(salt).wrapping_add(1); 32],
    }
}

pub(super) struct Device {
    pub(super) session: Session,
    pub(super) conn: Option<ConnectionId>,
    pub(super) link_up: bool,
    pub(super) connects: usize,
}

pub(super) struct Net {
    pub(super) relay: Relay,
    store: MemoryStore,
    pub(super) now: Millis,
    pub(super) devices: Vec<Device>,
    nonce: u8,
    /// A device whose handling of each received frame is timed, and the slowest time.
    pub(super) watch: Option<(usize, std::time::Duration)>,
    /// A device whose received frames are held back this long (ms), order kept: a slow link.
    pub(super) delay: Option<(usize, u64)>,
    held: VecDeque<(Millis, usize, Vec<u8>)>,
    /// A device whose protocol 5 `Hello` the relay answers with `Refused{Protocol}`, as one of
    /// protocol 4 does.
    pub(super) refuse5: Option<usize>,
}

enum Delivery {
    Bytes(usize, Vec<u8>),
    Closed(usize),
}

impl Net {
    pub(super) fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            now: Millis(START_MS),
            devices: Vec::new(),
            nonce: 0,
            watch: None,
            delay: None,
            held: VecDeque::new(),
            refuse5: None,
        }
    }

    pub(super) fn add(&mut self, session: Session) -> usize {
        self.devices.push(Device {
            session,
            conn: None,
            link_up: true,
            connects: 0,
        });
        self.devices.len() - 1
    }

    pub(super) fn s(&mut self, i: usize) -> &mut Session {
        &mut self.devices[i].session
    }

    fn device_of(&self, connection: ConnectionId) -> Option<usize> {
        self.devices.iter().position(|d| d.conn == Some(connection))
    }

    fn route(&mut self, out: Vec<RelayOutput>, queue: &mut VecDeque<Delivery>) {
        let out = self.store.settle(out);
        for output in out {
            match output {
                RelayOutput::Send { connection, frame } => {
                    if let Some(i) = self.device_of(connection) {
                        queue.push_back(Delivery::Bytes(i, frame.encode()));
                    }
                }
                RelayOutput::Close { connection } => {
                    if let Some(i) = self.device_of(connection) {
                        self.devices[i].conn = None;
                        queue.push_back(Delivery::Closed(i));
                    }
                }
                RelayOutput::Store(_) => {}
            }
        }
    }

    /// A device's `Hello` of protocol 4 as the relay of `refuse5` takes it: that relay speaks
    /// protocol 4 and admits the room, which this protocol 5 relay stands in for.
    fn as_protocol_5(&self, i: usize, bytes: Vec<u8>) -> Vec<u8> {
        match ClientFrame::decode(&bytes) {
            Ok(ClientFrame::Hello {
                protocol: 4,
                room,
                since_seq,
                identity,
            }) if self.refuse5 == Some(i) => ClientFrame::Hello {
                protocol: 5,
                room,
                since_seq,
                identity,
            }
            .encode(),
            _ => bytes,
        }
    }

    /// Carries out every transport action and delivery until nothing moves.
    pub(super) fn pump(&mut self) {
        let mut queue = VecDeque::new();
        loop {
            let mut moved = false;
            for i in 0..self.devices.len() {
                while let Some(action) = self.devices[i].session.sync_next_action() {
                    moved = true;
                    let now = self.now;
                    match action {
                        TransportAction::Connect(address) => {
                            assert_eq!(address, format!("{SERVER}/"));
                            // What a closed socket still held never arrives.
                            self.held.retain(|(_, d, _)| *d != i);
                            self.devices[i].connects += 1;
                            if self.devices[i].link_up {
                                let conn = self.relay.connect();
                                self.devices[i].conn = Some(conn);
                                self.devices[i].session.sync_connected(now);
                            } else {
                                self.devices[i].session.sync_disconnected(now);
                            }
                        }
                        TransportAction::Send(bytes) => {
                            if self.refuse5 == Some(i)
                                && matches!(
                                    ClientFrame::decode(&bytes),
                                    Ok(ClientFrame::Hello { protocol: 5, .. })
                                )
                            {
                                let refused = RelayFrame::Refused {
                                    reason: RefusalReason::Protocol,
                                };
                                queue.push_back(Delivery::Bytes(i, refused.encode()));
                            } else if let (true, Some(conn)) =
                                (self.devices[i].link_up, self.devices[i].conn)
                            {
                                self.nonce = self.nonce.wrapping_add(1);
                                let bytes = self.as_protocol_5(i, bytes);
                                let out = self.relay.receive(conn, &bytes, now, [self.nonce; 32]);
                                self.route(out, &mut queue);
                            }
                        }
                        TransportAction::Close => {
                            self.held.retain(|(_, d, _)| *d != i);
                            if let Some(conn) = self.devices[i].conn.take() {
                                let out = self.relay.disconnect(conn);
                                self.route(out, &mut queue);
                            }
                        }
                    }
                }
            }
            while let Some(delivery) = queue.pop_front() {
                moved = true;
                let now = self.now;
                match delivery {
                    Delivery::Bytes(i, bytes) => {
                        if let Some((_, ms)) = self.delay.filter(|(slow, _)| *slow == i) {
                            self.held.push_back((now.plus(ms), i, bytes));
                        } else if self.devices[i].link_up {
                            let session = &mut self.devices[i].session;
                            match self.watch.as_mut() {
                                Some((watched, slowest)) if *watched == i => {
                                    let took = thread_cpu(|| session.sync_received(&bytes, now));
                                    *slowest = (*slowest).max(took);
                                }
                                _ => session.sync_received(&bytes, now),
                            }
                        }
                    }
                    Delivery::Closed(i) => self.devices[i].session.sync_disconnected(now),
                }
            }
            if !moved {
                return;
            }
        }
    }

    /// The slow link is fast again and what it held is lost (its sockets are gone).
    pub(super) fn drop_delay(&mut self) {
        self.delay = None;
        self.held.clear();
    }

    /// The slow link is fast again: what it held arrives now, in order.
    pub(super) fn end_delay(&mut self) {
        self.delay = None;
        let now = self.now;
        while let Some((_, i, bytes)) = self.held.pop_front() {
            self.devices[i].session.sync_received(&bytes, now);
        }
        self.pump();
    }

    /// The slow link's frames arrive one at a time, each followed by its device's frame start, and
    /// what the device answers is held again until nothing is held: a frame runs between any two
    /// frames of the relay (a catch-up's records and its end). The link is fast afterwards.
    pub(super) fn deliver_held_framewise(&mut self) {
        while let Some((_, i, bytes)) = self.held.pop_front() {
            let now = self.now;
            if self.devices[i].link_up {
                self.devices[i].session.sync_received(&bytes, now);
                self.devices[i].session.sync_frame_start();
            }
            self.pump();
        }
        self.delay = None;
    }

    /// Cuts or restores a device's network; a cut closes its socket at the relay only.
    pub(super) fn set_link(&mut self, i: usize, up: bool) {
        self.devices[i].link_up = up;
        if !up && let Some(conn) = self.devices[i].conn.take() {
            let out = self.relay.disconnect(conn);
            let mut queue = VecDeque::new();
            self.route(out, &mut queue);
        }
    }

    /// Advances the clock by `ms`: each step ticks and starts a frame in every session.
    pub(super) fn run(&mut self, ms: u64) {
        let until = self.now.plus(ms);
        while self.now < until {
            self.now = self.now.plus(STEP_MS);
            let now = self.now;
            while self.held.front().is_some_and(|(due, _, _)| *due <= now) {
                if let Some((_, i, bytes)) = self.held.pop_front()
                    && self.devices[i].link_up
                {
                    self.devices[i].session.sync_received(&bytes, now);
                }
            }
            for d in &mut self.devices {
                d.session.sync_tick(now);
                d.session.sync_frame_start();
            }
            self.pump();
        }
    }

    /// Like [`Net::run`], and the relay ticks too: its `Usage` frames follow the quota.
    pub(super) fn run_ticking(&mut self, ms: u64) {
        let until = self.now.plus(ms);
        while self.now < until {
            self.run(STEP_MS);
            let mut queue = VecDeque::new();
            let out = self.relay.tick(self.now, STEP_MS);
            self.route(out, &mut queue);
            while let Some(Delivery::Bytes(i, bytes)) = queue.pop_front() {
                let now = self.now;
                self.devices[i].session.sync_received(&bytes, now);
            }
            self.pump();
        }
    }

    pub(super) fn json(&mut self, i: usize) -> Vec<u8> {
        self.devices[i].session.document.export_json().unwrap()
    }
}

/// The CPU time `work` costs this thread (`CLOCK_THREAD_CPUTIME_ID`), so a busy machine does
/// not count against a budget; wall time off Unix.
pub(super) fn thread_cpu(work: impl FnOnce()) -> std::time::Duration {
    #[cfg(unix)]
    {
        let read = || {
            let now = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
            std::time::Duration::new(
                u64::try_from(now.tv_sec).unwrap_or(0),
                u32::try_from(now.tv_nsec).unwrap_or(0),
            )
        };
        let start = read();
        work();
        super::sync_tests::cpu_time::budget_factor::scaled(read().saturating_sub(start))
    }
    #[cfg(not(unix))]
    {
        let start = std::time::Instant::now();
        work();
        super::sync_tests::cpu_time::budget_factor::scaled(start.elapsed())
    }
}

pub(super) fn view(session: &Session) -> Value {
    serde_json::from_str(&session.share_view_json()).unwrap()
}

/// The open document's id in the workspace of [`shared_pair`].
pub(super) const DOC: [u8; 16] = [0x5d; 16];

/// Device 1 ("Anna") shares a workspace (room [`ROOM`]) of the one document `session` holds,
/// from that document's session, which takes its record in place; its index.
pub(super) fn share_open(net: &mut Net, session: Session) -> usize {
    let bytes = curvyo_document_core::pack(&session.document, "test").unwrap();
    let mut builder = crate::WorkspaceShareBuilder::new(ROOM, 0xa1, 1_800_000_000, [4; 16]);
    builder
        .add_document(&["Poster.curvyo".to_owned()], &bytes, DOC)
        .unwrap();
    let (prepared, files) = builder.finish([6; 16]);
    let a = net.add(session);
    let now = net.now;
    net.s(a)
        .share_workspace(SERVER, "Anna", "Box job", prepared, &seeds(1, 0), now)
        .unwrap();
    net.pump();
    net.run(200);
    assert!(net.s(a).adopt_workspace_document(&files[0].1));
    a
}

/// `label` (device `device`, Loro peer `peer`) joins by `link` and opens the document; its
/// index.
pub(super) fn join_open(net: &mut Net, link: &str, label: &str, device: u8, peer: u64) -> usize {
    let now = net.now;
    let b = net.add(Session::new(peer));
    net.s(b)
        .join_workspace(link, label, "Box job", &seeds(device, 0), now)
        .unwrap();
    net.pump();
    net.run(1_000);
    let file = net
        .s(b)
        .take_workspace_writes()
        .into_iter()
        .find_map(|w| match w {
            super::workspace_sync::WorkspaceWrite::Document {
                document, bytes, ..
            } if document == DOC => Some(bytes),
            _ => None,
        })
        .expect("the joiner receives the document");
    net.s(b).workspace_document_written(DOC);
    let link = net.s(b).take_workspace_link().expect("a workspace link");
    let mut opened = Session::open(peer, &file).unwrap();
    opened.attach_workspace_link(link);
    net.devices[b].session = opened;
    net.pump();
    net.run(300);
    b
}

/// What a device keeps on disk to reopen a shared workspace: the open document's file, the
/// marker's three files and the epoch keys (for the credential store).
pub(super) type Kept = (Vec<u8>, super::MarkerFiles, Vec<(u32, [u8; 32])>);

/// What device `i` keeps on disk to reopen the shared workspace.
pub(super) fn kept(net: &mut Net, i: usize) -> Kept {
    let (_, keys) = net.s(i).take_key_update().unwrap_or_default();
    let file = net.s(i).pack_for_save().unwrap();
    net.s(i).mark_saved();
    let marker = net.s(i).take_workspace_marker().expect("the marker files");
    (file, marker, keys)
}

/// A session opened from `file` that resumes the workspace from `marker` and `keys`, as
/// `label` with `seeds`.
pub(super) fn reopen(
    net: &Net,
    peer: u64,
    (file, marker, keys): Kept,
    label: &str,
    seeds: &SyncSeeds,
) -> Session {
    let mut reopened = Session::open(peer, &file).unwrap();
    assert!(reopened.resume_workspace(
        &marker.share_json,
        &marker.keyring_log,
        &marker.list,
        "Box job",
        label,
        keys,
        seeds,
        net.now,
    ));
    reopened
}

/// A shares a workspace of one document holding one rectangle, from that document's session;
/// B ("Ben") joins by A's invite and opens the document (`specs/0105`: the workspace is the
/// only unit of sharing).
pub(super) fn shared_pair() -> (Net, usize, usize) {
    let mut net = Net::new();
    let mut a = Session::new(0xa1);
    draw_rect(&mut a, (10.0, 10.0), (40.0, 30.0));
    let a = share_open(&mut net, a);
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    net.pump();
    let b = join_open(&mut net, &link, "Ben", 2, 0xb2);
    (net, a, b)
}
