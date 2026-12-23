//! The simulator of a tagged workspace room shared by the subset and thumbnail tests: a relay
//! with its memory store, a desktop `A` in all mode and browsers in subset mode, each holding
//! the streams it has as `Document` replicas.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, VecDeque};

use super::support::{device, seed};
use curvyo_crypto_core::keyring::Role;
use curvyo_document_core::{Document, DocumentVersion, Length, Point, RectBounds, pack, unpack};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, ConnectionId, MemoryStore, Millis, RecordKind, Relay,
    RelayFrame, RelayOutput, RoomId, SessionConfig, SessionEvent, SessionStart, SnapshotAssembler,
    StreamEntry, StreamTag, TaggedSnapshots, decode_inner_record, encode_inner_record,
    encode_snapshot_stream, split_snapshot, stream_tag,
};

pub const WORKSPACE: RoomId = RoomId([0x5a; 16]);
pub const LIST: [u8; 16] = [0x5a; 16];
pub const STEP_MS: u64 = 10;

/// A subset start: the untagged part's stored cursor and the held streams with theirs.
pub type SubsetStart<'a> = (u64, &'a [([u8; 16], u64)]);

pub fn doc(n: u8) -> [u8; 16] {
    [n; 16]
}

#[allow(clippy::struct_excessive_bools)] // A simulated device's switches.
pub struct Dev {
    pub n: u8,
    pub session: Option<ClientSession>,
    pub conn: Option<ConnectionId>,
    pub streams: BTreeMap<[u8; 16], Document>,
    /// Untagged records of a document this device does not hold yet, in order (rule E).
    pub loose: BTreeMap<[u8; 16], Vec<Vec<u8>>>,
    pub whole: Option<(u64, SnapshotAssembler)>,
    pub tagged: TaggedSnapshots,
    /// A build of protocol 4: its `Hello` names 4, it pushes and snapshots untagged.
    pub old: bool,
    pub link_up: bool,
    /// Pongs to this device are held back while set.
    pub hold_pongs: bool,
    /// Every relay frame to this device is held back while set (a device that has not heard of
    /// the room's newest entries yet).
    pub hold_all: bool,
    pub held_pongs: Vec<Vec<u8>>,
    /// The relay in front of this device is a protocol 4 stand-in: a `Hello` naming protocol 5
    /// is refused `protocol` before any `Challenge`.
    pub refuse5: bool,
    /// Snapshot requests are recorded, not answered.
    pub no_snapshots: bool,
    pub cut_after: Option<usize>,
    pub tagged_frames: usize,
    pub events: Vec<SessionEvent>,
    /// Every frame this device sent, decoded, and every message on its wire both ways.
    pub sent: Vec<ClientFrame>,
    pub wire: Vec<Vec<u8>>,
    /// Rewrites this device's `BlobPut`s on their way, as a hostile member or relay would.
    pub blob_tamper: Option<fn(&mut StreamTag, &mut Vec<u8>)>,
    /// Bytes of every relay frame this device received, and the `Fetch` frames it sent.
    pub rx_bytes: u64,
    pub fetches: Vec<Vec<(StreamTag, u64)>>,
    pub peers: u64,
}

impl Dev {
    pub fn session(&mut self) -> &mut ClientSession {
        self.session.as_mut().expect("a session")
    }

    pub fn s(&self) -> &ClientSession {
        self.session.as_ref().expect("a session")
    }

    pub fn fresh_peer(&mut self) -> u64 {
        self.peers += 1;
        (u64::from(self.n) << 32) | self.peers
    }

    pub fn json(&self, only: &[[u8; 16]]) -> BTreeMap<[u8; 16], Vec<u8>> {
        self.streams
            .iter()
            .filter(|(id, _)| only.is_empty() || only.contains(id))
            .map(|(id, doc)| (*id, doc.export_json().unwrap()))
            .collect()
    }

    pub fn merge(&mut self, entry: &StreamEntry) {
        let peer = self.fresh_peer();
        let received = unpack(peer, &entry.bytes).unwrap();
        match self.streams.get(&entry.stream) {
            None => {
                self.streams.insert(entry.stream, received);
            }
            Some(doc) => {
                let all = received.export_updates(&DocumentVersion::never()).unwrap();
                doc.import_updates(&all).unwrap();
            }
        }
        for bytes in self.loose.remove(&entry.stream).unwrap_or_default() {
            self.streams[&entry.stream].import_updates(&bytes).unwrap();
        }
    }

    pub fn import(&mut self, bytes: &[u8]) {
        let (header, payload) = decode_inner_record(bytes).unwrap();
        match self.streams.get(&header.stream) {
            Some(doc) => doc.import_updates(payload).unwrap(),
            // Rule E: an untagged record of a document not held is kept, never dropped.
            None => self
                .loose
                .entry(header.stream)
                .or_default()
                .push(payload.to_vec()),
        }
    }

    pub fn entries(&self, only: Option<[u8; 16]>) -> Vec<StreamEntry> {
        self.streams
            .iter()
            .filter(|(id, _)| only.is_none_or(|o| o == **id))
            .map(|(id, doc)| StreamEntry {
                stream: *id,
                bytes: pack(doc, "sim").unwrap(),
            })
            .collect()
    }

    pub fn apply(&mut self, event: &SessionEvent) {
        match event {
            SessionEvent::Remote { seq, kind, bytes } => match kind {
                RecordKind::Snapshot => {
                    let fresh = self.whole.as_ref().is_none_or(|(at, _)| at != seq);
                    if fresh {
                        self.whole = Some((*seq, SnapshotAssembler::default()));
                    }
                    let (_, assembler) = self.whole.as_mut().unwrap();
                    // A reconnect sends a snapshot from its first part again.
                    let entries = assembler.push_part(bytes).unwrap_or_else(|_| {
                        *assembler = SnapshotAssembler::default();
                        assembler.push_part(bytes).unwrap()
                    });
                    for entry in entries {
                        self.merge(&entry);
                    }
                }
                _ => self.import(bytes),
            },
            SessionEvent::StreamRemote {
                tag,
                seq,
                kind,
                bytes,
            } => {
                if *kind == RecordKind::Snapshot {
                    let got = self.tagged.push(*tag, *seq, bytes).unwrap();
                    if got.mismatched {
                        self.session().note_stream_fault(*tag);
                    }
                    for entry in got.entries {
                        self.merge(&entry);
                    }
                } else {
                    self.import(bytes);
                }
            }
            SessionEvent::SnapshotDue { .. } | SessionEvent::StreamSnapshotDue { .. }
                if self.no_snapshots => {}
            SessionEvent::SnapshotDue { covers_seq } => {
                let entries = self.entries(None);
                let covers = *covers_seq;
                let tags = !self.old && self.s().tags_streams();
                let session = self.session();
                if tags {
                    session
                        .upload_stream_snapshots(&entries, covers, true)
                        .unwrap();
                } else {
                    let id = session.fresh_snapshot_id();
                    let parts = split_snapshot(&encode_snapshot_stream(&entries), id);
                    session.upload_snapshot_parts(&parts, covers).unwrap();
                }
            }
            SessionEvent::StreamSnapshotDue { stream, covers_seq } => {
                let entries = self.entries(Some(*stream));
                let covers = *covers_seq;
                self.session()
                    .upload_stream_snapshots(&entries, covers, false)
                    .unwrap();
            }
            _ => {}
        }
    }
}

pub struct Ws {
    pub relay: Relay,
    pub store: MemoryStore,
    pub now: Millis,
    pub devs: Vec<Dev>,
    pub nonce: u8,
}

impl Ws {
    pub fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            now: Millis(1_800_000_000_000),
            devs: Vec::new(),
            nonce: 0,
        }
    }

    pub fn add(&mut self, n: u8, old: bool) -> usize {
        self.devs.push(Dev {
            n,
            session: None,
            conn: None,
            streams: BTreeMap::new(),
            loose: BTreeMap::new(),
            whole: None,
            tagged: TaggedSnapshots::new(WORKSPACE),
            old,
            link_up: true,
            hold_pongs: false,
            hold_all: false,
            held_pongs: Vec::new(),
            refuse5: false,
            no_snapshots: false,
            cut_after: None,
            tagged_frames: 0,
            sent: Vec::new(),
            wire: Vec::new(),
            blob_tamper: None,
            events: Vec::new(),
            rx_bytes: 0,
            fetches: Vec::new(),
            peers: 0,
        });
        self.devs.len() - 1
    }

    pub fn start(&mut self, i: usize, start: SessionStart, subset: Option<&[([u8; 16], u64)]>) {
        self.start_at(i, start, 0, subset.map(|held| (0, held)));
    }

    /// Starts device `i`'s session made with the cursor `since_seq` (its marker's `server_seq`)
    /// and, for subset mode, the untagged part's stored cursor and the held streams.
    pub fn start_at(
        &mut self,
        i: usize,
        start: SessionStart,
        since_seq: u64,
        subset: Option<SubsetStart<'_>>,
    ) {
        let n = self.devs[i].n;
        let mut session = ClientSession::new(
            SessionConfig {
                room: WORKSPACE,
                identity: device(n),
                peer_id: 0,
                nonce_seed: seed(n, 1),
                entropy_seed: seed(n, 2),
                since_seq,
                start,
            },
            self.now,
        )
        .unwrap();
        session.use_workspace_snapshots();
        if let Some((zero, held)) = subset {
            session.use_subset(zero, held);
        }
        self.devs[i].session = Some(session);
        self.pump();
    }

    /// Device `i` makes the workspace with `docs` documents of `objects` objects each.
    pub fn share(&mut self, i: usize, docs: u8, objects: usize) {
        for id in std::iter::once(LIST).chain((1..=docs).map(doc)) {
            let peer = self.devs[i].fresh_peer();
            let replica = Document::new(peer);
            for k in 0..objects.max(1) {
                rect(
                    &replica,
                    f64::from(id[0]) + f64::from(u32::try_from(k).unwrap()),
                );
            }
            self.devs[i].streams.insert(id, replica);
        }
        self.start(i, SessionStart::Share, None);
        self.run(500);
    }

    /// Admin `a` adds device `i`, which connects as a member (subset mode with `held`).
    pub fn admit(&mut self, a: usize, i: usize, subset: Option<&[([u8; 16], u64)]>) {
        let identity = device(self.devs[i].n).identity();
        self.devs[a]
            .session()
            .add_member(identity, Role::Admin)
            .unwrap();
        self.pump();
        let member = SessionStart::Member {
            keyring: Vec::new(),
            epoch_keys: Vec::new(),
        };
        self.start(i, member, subset);
        self.run(500);
    }

    /// The browser evicts document `id` of subset device `i` while its workspace is not open
    /// (`browserStreams.ts` `evictWithinCap`): the document's file, its stored cursor and the
    /// untagged part's stored cursor go (architect review 2 of c2, must 2); the other streams'
    /// stored cursors stay. The next start of the link (`heldStreamsOf`) is a fresh session from
    /// what is stored, made with `since_seq` (the marker's `server_seq`).
    pub fn evict_and_restart(&mut self, i: usize, id: [u8; 16], since_seq: u64) {
        let held: Vec<([u8; 16], u64)> = {
            let s = self.devs[i].s();
            s.fetched_streams()
                .into_iter()
                .filter(|stream| *stream != id)
                .filter_map(|stream| s.stored_stream_cursor(stream).map(|c| (stream, c)))
                .collect()
        };
        let zero = 0;
        if let Some(conn) = self.devs[i].conn.take() {
            let out = self.relay.disconnect(conn);
            self.store.settle(out);
        }
        let dev = &mut self.devs[i];
        dev.session = None;
        dev.streams.remove(&id);
        dev.loose.remove(&id);
        dev.whole = None;
        dev.tagged = TaggedSnapshots::new(WORKSPACE);
        let member = SessionStart::Member {
            keyring: Vec::new(),
            epoch_keys: Vec::new(),
        };
        self.start_at(i, member, since_seq, Some((zero, &held)));
        self.run(500);
    }

    pub fn edit(&mut self, i: usize, id: [u8; 16], count: usize) {
        for k in 0..count {
            let dev = &mut self.devs[i];
            let replica = dev.streams.get(&id).expect("the document");
            let before = replica.version();
            rect(replica, f64::from(u32::try_from(k).unwrap()));
            let bytes = replica.export_updates(&before).unwrap();
            let record = encode_inner_record(id, 0, &bytes);
            let old = dev.old;
            let session = dev.session();
            if old {
                session.push(RecordKind::Update, record).unwrap();
            } else {
                session.push_stream(RecordKind::Update, id, record).unwrap();
            }
            self.pump();
        }
    }

    pub fn set_link(&mut self, i: usize, up: bool) {
        self.devs[i].link_up = up;
        if !up {
            if let Some(conn) = self.devs[i].conn.take() {
                let out = self.relay.disconnect(conn);
                self.store.settle(out);
            }
            let now = self.now;
            if let Some(session) = self.devs[i].session.as_mut() {
                session.disconnected(now);
            }
        }
    }

    pub fn release_pongs(&mut self, i: usize) {
        self.devs[i].hold_pongs = false;
        let now = self.now;
        for frame in std::mem::take(&mut self.devs[i].held_pongs) {
            self.devs[i].session().received(&frame, now);
        }
        self.pump();
    }

    pub fn run(&mut self, ms: u64) {
        let until = self.now.plus(ms);
        while self.now < until {
            self.now = self.now.plus(STEP_MS);
            let now = self.now;
            for dev in &mut self.devs {
                if let Some(session) = dev.session.as_mut() {
                    session.tick(now);
                }
            }
            self.pump();
        }
    }

    pub fn pump(&mut self) {
        let mut queue: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
        loop {
            let mut moved = false;
            for i in 0..self.devs.len() {
                let outputs = self.devs[i]
                    .session
                    .as_mut()
                    .map(ClientSession::drain)
                    .unwrap_or_default();
                for output in outputs {
                    moved = true;
                    self.carry_out(i, output, &mut queue);
                }
            }
            while let Some((to, bytes)) = queue.pop_front() {
                moved = true;
                self.deliver(to, bytes);
            }
            if !moved {
                return;
            }
        }
    }

    pub fn deliver(&mut self, to: usize, bytes: Vec<u8>) {
        let now = self.now;
        let dev = &mut self.devs[to];
        if dev.hold_all
            || dev.hold_pongs && matches!(RelayFrame::decode(&bytes), Ok(RelayFrame::Pong))
        {
            dev.held_pongs.push(bytes);
            return;
        }
        dev.rx_bytes += bytes.len() as u64;
        dev.wire.push(bytes.clone());
        if let Some(session) = dev.session.as_mut() {
            session.received(&bytes, now);
        }
    }

    /// What the wire does to device `i`'s frame on its way to the relay: the stand-ins of an
    /// older relay or build, a cut link, a tampered blob; `None` when it does not arrive.
    fn on_the_way(
        &mut self,
        i: usize,
        mut bytes: Vec<u8>,
        queue: &mut VecDeque<(usize, Vec<u8>)>,
    ) -> Option<Vec<u8>> {
        match ClientFrame::decode(&bytes) {
            Ok(ClientFrame::Hello { protocol: 5, .. }) if self.devs[i].refuse5 => {
                let refused = RelayFrame::Refused {
                    reason: curvyo_sync_core::RefusalReason::Protocol,
                };
                queue.push_back((i, refused.encode()));
                return None;
            }
            Ok(ClientFrame::Hello {
                room,
                since_seq,
                identity,
                ..
            }) if self.devs[i].old => {
                bytes = ClientFrame::Hello {
                    protocol: 4,
                    room,
                    since_seq,
                    identity,
                }
                .encode();
            }
            Ok(ClientFrame::Fetch { streams }) => self.devs[i].fetches.push(streams),
            Ok(ClientFrame::TaggedSnapshotPart { .. }) => {
                self.devs[i].tagged_frames += 1;
                if self.devs[i]
                    .cut_after
                    .is_some_and(|n| self.devs[i].tagged_frames > n)
                {
                    self.devs[i].cut_after = None;
                    self.set_link(i, false);
                    return None;
                }
            }
            Ok(ClientFrame::BlobPut {
                client_id,
                mut tag,
                mut envelope,
            }) if self.devs[i].blob_tamper.is_some() => {
                if let Some(tamper) = self.devs[i].blob_tamper {
                    tamper(&mut tag, &mut envelope);
                }
                bytes = ClientFrame::BlobPut {
                    client_id,
                    tag,
                    envelope,
                }
                .encode();
            }
            _ => {}
        }
        Some(bytes)
    }

    pub fn carry_out(
        &mut self,
        i: usize,
        output: ClientOutput,
        queue: &mut VecDeque<(usize, Vec<u8>)>,
    ) {
        let now = self.now;
        match output {
            ClientOutput::Connect => {
                if self.devs[i].link_up {
                    self.devs[i].conn = Some(self.relay.connect());
                    self.devs[i].session().connected(now);
                } else {
                    self.devs[i].session().disconnected(now);
                }
            }
            ClientOutput::Send(bytes) => {
                let Some(conn) = self.devs[i].conn else {
                    return;
                };
                let Some(bytes) = self.on_the_way(i, bytes, queue) else {
                    return;
                };
                if let Ok(frame) = ClientFrame::decode(&bytes) {
                    self.devs[i].sent.push(frame);
                }
                self.devs[i].wire.push(bytes.clone());
                self.nonce = self.nonce.wrapping_add(1);
                let out = self.relay.receive(conn, &bytes, now, [self.nonce; 32]);
                for o in self.store.settle(out) {
                    match o {
                        RelayOutput::Send { connection, frame } => {
                            if let Some(to) =
                                self.devs.iter().position(|d| d.conn == Some(connection))
                            {
                                queue.push_back((to, frame.encode()));
                            }
                        }
                        RelayOutput::Close { connection } => {
                            if let Some(to) =
                                self.devs.iter().position(|d| d.conn == Some(connection))
                            {
                                self.devs[to].conn = None;
                                let frames: Vec<_> = queue.drain(..).collect();
                                for (k, frame) in frames {
                                    self.deliver(k, frame);
                                }
                                self.devs[to].session().disconnected(now);
                            }
                        }
                        RelayOutput::Store(_) => {}
                    }
                }
            }
            ClientOutput::Close => {
                if let Some(conn) = self.devs[i].conn.take() {
                    let out = self.relay.disconnect(conn);
                    self.store.settle(out);
                }
            }
            ClientOutput::Event(event) => {
                self.devs[i].apply(&event);
                self.devs[i].events.push(event);
            }
        }
    }

    pub fn index(&self) -> curvyo_sync_core::RoomIndex {
        self.store
            .indexes()
            .into_iter()
            .find(|r| r.room == WORKSPACE)
            .unwrap()
    }

    /// Every stored envelope byte of the room: its records and its snapshots.
    pub fn room_bytes(&self) -> u64 {
        let index = self.index();
        let records: u64 = index.records.iter().map(|r| u64::from(r.length)).sum();
        let parts = |s: &curvyo_sync_core::SnapshotIndex| -> u64 {
            s.parts.iter().map(|p| u64::from(*p)).sum()
        };
        let snapshots: u64 = index.streams.iter().map(|(_, s)| parts(s)).sum();
        records + snapshots + index.snapshot.as_ref().map_or(0, parts)
    }
}

pub fn rect(doc: &Document, x: f64) {
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
}

pub fn tag(stream: [u8; 16]) -> StreamTag {
    stream_tag(WORKSPACE, stream)
}

/// A tagged room of three documents made by a version 5 desktop `A`, and a browser `W` in subset
/// mode that holds nothing yet.
pub fn tagged_room() -> (Ws, usize, usize) {
    tagged_room_on(Relay::new())
}

pub fn tagged_room_on(relay: Relay) -> (Ws, usize, usize) {
    let mut ws = Ws::new();
    ws.relay = relay;
    let a = ws.add(1, false);
    ws.share(a, 3, 1);
    assert_eq!(
        ws.index().streams.len(),
        4,
        "tagged from its first snapshot"
    );
    let w = ws.add(2, false);
    ws.admit(a, w, Some(&[]));
    (ws, a, w)
}

pub fn fetched_tags(dev: &Dev) -> Vec<StreamTag> {
    dev.fetches.iter().flatten().map(|(t, _)| *t).collect()
}
