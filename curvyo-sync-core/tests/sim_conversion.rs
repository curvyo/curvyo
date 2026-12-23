//! A workspace room converted to stream tags by its clients (plan C2.2 stage 2, ADR 17n3 notes
//! 2026-12-22, criteria 41 d to f, 47, 51 b, 56): an untagged room made by a protocol 4 device is
//! converted at a version 5 device's next due snapshot; a conversion cut midway converts again;
//! two devices converting at once, a device that was offline during it and a protocol 4 device
//! that meets the converted room; a room made by a version 5 device is tagged from its first
//! snapshot. Every device ends with the same documents.
//!
//! Each device holds its workspace's streams (the list and the documents) as `Document` replicas
//! keyed by stream id and answers its session's events as the editor does: whole snapshots on a
//! protocol 4 connection or an old build, one snapshot per stream from a version 5 one.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod support;

use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::keyring::Role;
use curvyo_document_core::{Document, DocumentVersion, Length, Point, RectBounds, pack, unpack};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, ConnectionId, MemoryStore, Millis, RecordKind,
    RefusalReason, Relay, RelayOutput, RoomId, SessionConfig, SessionEvent, SessionStart,
    SnapshotAssembler, StreamEntry, TaggedSnapshots, decode_inner_record, encode_inner_record,
    encode_snapshot_stream, split_snapshot,
};
use support::{device, seed};

const WORKSPACE: RoomId = RoomId([0x58; 16]);
const LIST: [u8; 16] = [0x58; 16];
const DOCS: [[u8; 16]; 3] = [[0x01; 16], [0x02; 16], [0x03; 16]];
const STEP_MS: u64 = 10;

struct Dev {
    n: u8,
    session: Option<ClientSession>,
    conn: Option<ConnectionId>,
    streams: BTreeMap<[u8; 16], Document>,
    whole: Option<(u64, SnapshotAssembler)>,
    tagged: TaggedSnapshots,
    /// A build of protocol 4 (slices a to c1b): its `Hello` names 4, it pushes and snapshots
    /// untagged.
    old: bool,
    link_up: bool,
    /// Cuts the link when this many tagged snapshot frames went out (a conversion cut midway).
    cut_after: Option<usize>,
    tagged_frames: usize,
    events: Vec<SessionEvent>,
    peers: u64,
    /// Holds its conversion back until `answer_held`, so two devices build theirs from the same
    /// records before either went out.
    hold: bool,
    held: Vec<SessionEvent>,
}

impl Dev {
    fn session(&mut self) -> &mut ClientSession {
        self.session.as_mut().expect("a session")
    }

    fn fresh_peer(&mut self) -> u64 {
        self.peers += 1;
        (u64::from(self.n) << 32) | self.peers
    }

    fn json(&self) -> BTreeMap<[u8; 16], Vec<u8>> {
        self.streams
            .iter()
            .map(|(id, doc)| (*id, doc.export_json().unwrap()))
            .collect()
    }

    fn merge(&mut self, entry: &StreamEntry) {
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
    }

    fn import(&mut self, bytes: &[u8]) {
        let (header, payload) = decode_inner_record(bytes).unwrap();
        // A replica made from the snapshot holds the stream; updates come after it.
        let doc = self
            .streams
            .get(&header.stream)
            .expect("the stream's replica");
        doc.import_updates(payload).unwrap();
    }

    fn entries(&self, only: Option<[u8; 16]>) -> Vec<StreamEntry> {
        self.streams
            .iter()
            .filter(|(id, _)| only.is_none_or(|o| o == **id))
            .map(|(id, doc)| StreamEntry {
                stream: *id,
                bytes: pack(doc, "sim").unwrap(),
            })
            .collect()
    }

    /// What the editor does with each event (workspace room, ADR 0037 decisions 5, 7, 8).
    fn apply(&mut self, event: &SessionEvent) {
        match event {
            SessionEvent::Remote { seq, kind, bytes } => match kind {
                RecordKind::Snapshot => {
                    let fresh = self.whole.as_ref().is_none_or(|(at, _)| at != seq);
                    if fresh {
                        self.whole = Some((*seq, SnapshotAssembler::default()));
                    }
                    let (_, assembler) = self.whole.as_mut().unwrap();
                    let entries = assembler.push_part(bytes).unwrap();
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
                assert!(
                    !self.old,
                    "a protocol 4 connection is sent no tagged record"
                );
                if *kind == RecordKind::Snapshot {
                    let got = self.tagged.push(*tag, *seq, bytes).unwrap();
                    assert!(!got.mismatched);
                    for entry in got.entries {
                        self.merge(&entry);
                    }
                } else {
                    self.import(bytes);
                }
            }
            SessionEvent::SnapshotDue { .. } if self.hold => self.held.push(event.clone()),
            SessionEvent::SnapshotDue { covers_seq } => {
                let entries = self.entries(None);
                let covers = *covers_seq;
                let tags = !self.old && self.session().tags_streams();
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

struct Ws {
    relay: Relay,
    store: MemoryStore,
    now: Millis,
    devs: Vec<Dev>,
    nonce: u8,
}

impl Ws {
    fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            now: Millis(1_800_000_000_000),
            devs: Vec::new(),
            nonce: 0,
        }
    }

    fn add(&mut self, n: u8, old: bool) -> usize {
        self.devs.push(Dev {
            n,
            session: None,
            conn: None,
            streams: BTreeMap::new(),
            whole: None,
            tagged: TaggedSnapshots::new(WORKSPACE),
            old,
            link_up: true,
            cut_after: None,
            tagged_frames: 0,
            events: Vec::new(),
            peers: 0,
            hold: false,
            held: Vec::new(),
        });
        self.devs.len() - 1
    }

    fn start(&mut self, i: usize, start: SessionStart) {
        self.start_at(i, start, 0);
    }

    /// Device `i` restarts: its session ends and a new one starts as the member it is, from the
    /// cursor it saved, knowing nothing of the room's tags (nothing of it is saved).
    fn restart(&mut self, i: usize) {
        self.restart_knowing(i, false);
    }

    /// As [`Ws::restart`], the host passing in its stored "the room is tagged" (`tagged`).
    fn restart_knowing(&mut self, i: usize, tagged: bool) {
        self.cut(i);
        let old = self.devs[i].session.take().expect("a session");
        let since = old.cursor();
        let start = SessionStart::Member {
            keyring: old.keyring_entries(),
            epoch_keys: old.epoch_keys(),
        };
        self.devs[i].tagged = TaggedSnapshots::new(WORKSPACE);
        self.devs[i].whole = None;
        self.start_at(i, start, since);
        if tagged {
            self.devs[i].session.as_mut().unwrap().assume_tagged();
        }
        self.run(500);
    }

    fn start_at(&mut self, i: usize, start: SessionStart, since_seq: u64) {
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
        self.devs[i].session = Some(session);
        self.pump();
    }

    /// Device `i` makes the workspace: the list and three documents, then shares it.
    fn share(&mut self, i: usize) {
        for id in std::iter::once(LIST).chain(DOCS) {
            let peer = self.devs[i].fresh_peer();
            let doc = Document::new(peer);
            rect(&doc, f64::from(id[0]));
            self.devs[i].streams.insert(id, doc);
        }
        self.start(i, SessionStart::Share);
        self.run(500);
    }

    /// Admin `a` adds device `i`, which connects as a member and receives the workspace.
    fn admit(&mut self, a: usize, i: usize) {
        let identity = device(self.devs[i].n).identity();
        self.devs[a]
            .session()
            .add_member(identity, Role::Admin)
            .unwrap();
        self.pump();
        self.start(
            i,
            SessionStart::Member {
                keyring: Vec::new(),
                epoch_keys: Vec::new(),
            },
        );
        self.run(500);
    }

    /// `count` edits of document `doc` on device `i`, each pushed as one update.
    fn edit(&mut self, i: usize, doc: [u8; 16], count: usize) {
        for k in 0..count {
            let dev = &mut self.devs[i];
            let replica = dev.streams.get(&doc).expect("the document");
            let before = replica.version();
            rect(replica, f64::from(u32::try_from(k).unwrap()));
            let bytes = replica.export_updates(&before).unwrap();
            let record = encode_inner_record(doc, 0, &bytes);
            let old = dev.old;
            let session = dev.session();
            if old {
                session.push(RecordKind::Update, record).unwrap();
            } else {
                session
                    .push_stream(RecordKind::Update, doc, record)
                    .unwrap();
            }
            self.pump();
        }
    }

    fn set_link(&mut self, i: usize, up: bool) {
        self.devs[i].link_up = up;
        if !up {
            self.cut(i);
        }
    }

    fn cut(&mut self, i: usize) {
        if let Some(conn) = self.devs[i].conn.take() {
            let out = self.relay.disconnect(conn);
            self.store.settle(out);
        }
        let now = self.now;
        if let Some(session) = self.devs[i].session.as_mut() {
            session.disconnected(now);
        }
    }

    fn run(&mut self, ms: u64) {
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

    fn pump(&mut self) {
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
                let now = self.now;
                if let Some(session) = self.devs[to].session.as_mut() {
                    session.received(&bytes, now);
                }
            }
            if !moved {
                return;
            }
        }
    }

    fn carry_out(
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
            ClientOutput::Send(mut bytes) => {
                let Some(conn) = self.devs[i].conn else {
                    return;
                };
                match ClientFrame::decode(&bytes) {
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
                    Ok(ClientFrame::TaggedSnapshotPart { .. }) => {
                        self.devs[i].tagged_frames += 1;
                        if self.devs[i]
                            .cut_after
                            .is_some_and(|n| self.devs[i].tagged_frames > n)
                        {
                            self.devs[i].cut_after = None;
                            self.set_link(i, false);
                            return;
                        }
                    }
                    _ => {}
                }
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
                                // What was sent before the close arrives first.
                                let frames: Vec<_> = queue.drain(..).collect();
                                for (k, frame) in frames {
                                    self.devs[k].session.as_mut().unwrap().received(&frame, now);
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

    fn index(&self) -> curvyo_sync_core::RoomIndex {
        self.store
            .indexes()
            .into_iter()
            .find(|r| r.room == WORKSPACE)
            .unwrap()
    }

    /// The room holds one tagged snapshot per stream and an untagged snapshot with no entry,
    /// all covering the same records (a complete conversion).
    fn converted(&self) -> bool {
        let index = self.index();
        index.streams.len() == 4
            && index.snapshot.as_ref().is_some_and(|zero| {
                index
                    .streams
                    .iter()
                    .all(|(_, s)| s.covers_seq >= zero.covers_seq)
            })
    }

    fn equal(&self, devs: &[usize]) -> bool {
        let first = self.devs[devs[0]].json();
        first.len() == 4 && devs.iter().all(|&i| self.devs[i].json() == first)
    }
}

fn rect(doc: &Document, x: f64) {
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
}

fn online(ws: &Ws, i: usize) -> bool {
    ws.devs[i]
        .session
        .as_ref()
        .is_some_and(ClientSession::is_online)
}

/// An untagged room made by a protocol 4 device `a`, with version 5 devices joined.
fn untagged_room(joiners: &[(u8, bool)]) -> (Ws, Vec<usize>) {
    let mut ws = Ws::new();
    let a = ws.add(1, true);
    ws.share(a);
    let mut devs = vec![a];
    for &(n, old) in joiners {
        let i = ws.add(n, old);
        ws.admit(a, i);
        devs.push(i);
    }
    assert!(ws.index().streams.is_empty(), "made untagged");
    assert!(ws.equal(&devs));
    (ws, devs)
}

#[test]
fn a_version_5_device_converts_an_untagged_room_at_its_next_due_snapshot() {
    let (mut ws, devs) = untagged_room(&[(2, false)]);
    let b = devs[1];
    // A protocol 4 device keeps working in the room until it is converted (41 d).
    ws.edit(devs[0], DOCS[0], 10);
    ws.edit(b, DOCS[1], 10);
    ws.run(200);
    assert!(ws.equal(&devs));
    assert!(ws.index().streams.is_empty());
    assert!(!ws.devs[b].session.as_ref().unwrap().is_tagged());
    // 500 records since the snapshot make it due: B converts.
    ws.edit(b, DOCS[1], 490);
    ws.run(500);
    assert!(ws.converted(), "{:?}", ws.index());
    assert!(ws.devs[b].session.as_ref().unwrap().is_tagged());
    // The protocol 4 device is refused and closed at once (41 c), its copy unchanged (41 e).
    let before = ws.devs[devs[0]].json();
    assert!(
        ws.devs[devs[0]]
            .events
            .contains(&SessionEvent::Refused(RefusalReason::Protocol))
    );
    assert!(ws.devs[devs[0]].session.as_ref().unwrap().has_ended());
    assert_eq!(ws.devs[devs[0]].json(), before);
    // After the conversion B pushes tagged records; a fresh version 5 device joins in all mode.
    ws.edit(b, DOCS[2], 5);
    let records = ws.index().records;
    assert!(records.iter().rev().take(5).all(|r| r.tag != [0; 16]));
    let c = ws.add(3, false);
    ws.admit(b, c);
    assert!(ws.equal(&[b, c]));
    assert!(online(&ws, c));
}

#[test]
fn a_conversion_cut_midway_is_harmless_and_the_next_due_snapshot_converts_again() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, false)]);
    let (b, c) = (devs[1], devs[2]);
    // B's conversion is cut after its first two stream snapshots (the list and one document).
    ws.devs[b].cut_after = Some(2);
    ws.edit(b, DOCS[0], 500);
    ws.run(100);
    let index = ws.index();
    assert_eq!(index.streams.len(), 2, "two stream snapshots stored");
    assert!(!ws.converted());
    // Readers import both halves without harm: C keeps syncing, and so does B after the cut.
    ws.set_link(b, true);
    ws.run(15_000);
    assert!(online(&ws, b) && online(&ws, c));
    ws.edit(c, DOCS[1], 5);
    ws.edit(b, DOCS[2], 5);
    ws.run(200);
    assert!(ws.equal(&[b, c]));
    // The next due snapshot converts again, this time whole.
    ws.edit(c, DOCS[1], 500);
    ws.run(500);
    assert!(ws.converted(), "{:?}", ws.index());
    // A device joining now reads the converted room and equals the others.
    let d = ws.add(4, false);
    ws.admit(b, d);
    ws.run(200);
    assert!(ws.equal(&[b, c, d]));
}

#[test]
fn two_devices_converting_at_once_leave_every_document_equal() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, false)]);
    let (b, c) = (devs[1], devs[2]);
    ws.devs[b].hold = true;
    ws.devs[c].hold = true;
    // A snapshot is checked at a device's own acknowledgement: alternating edits make both due.
    for _ in 0..251 {
        ws.edit(b, DOCS[0], 1);
        ws.edit(c, DOCS[1], 1);
    }
    assert_eq!(ws.devs[b].held.len(), 1);
    assert_eq!(ws.devs[c].held.len(), 1);
    // Both build their conversion before either went out.
    for i in [b, c] {
        ws.devs[i].hold = false;
        for event in std::mem::take(&mut ws.devs[i].held) {
            ws.devs[i].apply(&event);
        }
    }
    ws.pump();
    ws.run(500);
    assert!(ws.converted(), "{:?}", ws.index());
    assert!(ws.devs[b].session.as_ref().unwrap().is_tagged());
    assert!(ws.devs[c].session.as_ref().unwrap().is_tagged());
    ws.edit(b, DOCS[2], 3);
    ws.edit(c, DOCS[2], 3);
    ws.run(200);
    assert!(ws.equal(&[b, c]));
}

#[test]
fn a_device_offline_during_the_conversion_catches_up_and_pushes_without_loss() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, false)]);
    let (b, c) = (devs[1], devs[2]);
    ws.set_link(c, false);
    // C edits offline: its pushes wait in the outbox.
    ws.edit(c, DOCS[2], 3);
    ws.edit(b, DOCS[0], 500);
    ws.run(500);
    assert!(ws.converted());
    ws.set_link(c, true);
    ws.run(15_000);
    assert!(online(&ws, c));
    assert_eq!(ws.devs[c].session.as_ref().unwrap().waiting(), 0);
    ws.edit(b, DOCS[1], 2);
    ws.edit(c, DOCS[0], 2);
    ws.run(200);
    assert!(ws.equal(&[b, c]));
    // A device that missed the conversion learns it from the first tagged record.
    assert!(ws.devs[c].session.as_ref().unwrap().is_tagged());
}

#[test]
fn a_protocol_4_device_meets_a_converted_room_with_a_refusal_and_keeps_its_copy() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, true)]);
    let (b, old) = (devs[1], devs[2]);
    ws.set_link(old, false);
    ws.edit(old, DOCS[0], 2);
    ws.edit(b, DOCS[1], 500);
    ws.run(500);
    assert!(ws.converted());
    let before = ws.devs[old].json();
    ws.set_link(old, true);
    ws.run(15_000);
    let events = &ws.devs[old].events;
    assert!(events.contains(&SessionEvent::Refused(RefusalReason::Protocol)));
    let refused = events
        .iter()
        .position(|e| *e == SessionEvent::Refused(RefusalReason::Protocol))
        .unwrap();
    assert!(
        events[refused..]
            .iter()
            .all(|e| !matches!(e, SessionEvent::Remote { .. } | SessionEvent::Online)),
        "nothing of the room arrives after the refusal"
    );
    assert!(ws.devs[old].session.as_ref().unwrap().has_ended());
    assert_eq!(
        ws.devs[old].json(),
        before,
        "its copy and unsent edits stay"
    );
    assert_eq!(ws.devs[old].session.as_ref().unwrap().waiting(), 2);
}

#[test]
fn a_room_made_by_a_version_5_device_is_tagged_from_its_first_snapshot() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a);
    let index = ws.index();
    assert_eq!(index.streams.len(), 4, "{index:?}");
    assert!(ws.converted());
    assert!(ws.devs[a].session.as_ref().unwrap().is_tagged());
    let b = ws.add(2, false);
    ws.admit(a, b);
    ws.edit(a, DOCS[0], 3);
    ws.edit(b, DOCS[1], 3);
    ws.run(200);
    assert!(ws.equal(&[a, b]));
    // A protocol 4 device of the group cannot join it (41 f).
    let old = ws.add(3, true);
    ws.admit(a, old);
    assert!(
        ws.devs[old]
            .events
            .contains(&SessionEvent::Refused(RefusalReason::Protocol))
    );
    assert!(ws.devs[old].streams.is_empty());
}

#[test]
fn per_stream_snapshots_follow_the_due_rule_and_the_cursor_follows_acknowledgements() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a);
    let b = ws.add(2, false);
    ws.admit(a, b);
    let covers_before = ws.index().streams.iter().map(|(_, s)| s.covers_seq).max();
    ws.edit(a, DOCS[0], 199);
    ws.run(100);
    assert_eq!(
        ws.index().streams.iter().map(|(_, s)| s.covers_seq).max(),
        covers_before,
        "199 records: nothing due"
    );
    ws.edit(a, DOCS[0], 1);
    ws.run(100);
    let due: Vec<_> = ws.devs[a]
        .events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::StreamSnapshotDue { stream, .. } => Some(*stream),
            _ => None,
        })
        .collect();
    assert!(due.contains(&DOCS[0]));
    assert!(!due.contains(&DOCS[1]));
    // Only that stream's snapshot moved; its records were pruned, the others' untouched.
    let index = ws.index();
    let doc0 = curvyo_sync_core::stream_tag(WORKSPACE, DOCS[0]);
    let covers = index
        .streams
        .iter()
        .find(|(t, _)| *t == doc0)
        .unwrap()
        .1
        .covers_seq;
    assert!(covers > covers_before.unwrap());
    assert!(
        !index
            .records
            .iter()
            .any(|r| r.tag == doc0 && r.seq <= covers)
    );
    // A's cursor of the stream is the room's acknowledged sequence of its last push.
    let acked = ws.devs[a]
        .events
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::Acked { seq, .. } => Some(*seq),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ws.devs[a].session.as_ref().unwrap().stream_cursor(DOCS[0]),
        acked
    );
    assert_eq!(
        ws.devs[b].session.as_ref().unwrap().stream_cursor(DOCS[0]),
        acked
    );
    ws.run(200);
    assert!(ws.equal(&[a, b]));
}

/// The restart question of stage 3 (whether a room is tagged is not saved): a device that
/// restarts into a tagged room and pushes before it has received any tagged record pushes
/// untagged; the relay does not store such a push in a tagged room but answers it
/// `Nack{tagged}`, and the session sends it again under its stream's tag. Nothing is lost, every
/// push is acknowledged, and none lands in the untagged part.
#[test]
fn a_device_restarting_into_a_tagged_room_pushes_into_its_streams_only() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a);
    let b = ws.add(2, false);
    ws.admit(a, b);
    assert!(ws.devs[b].session.as_ref().unwrap().is_tagged());
    // Records after the snapshots: the restarted cursor is past every snapshot.
    ws.edit(a, DOCS[1], 3);
    ws.run(200);
    let records_before = ws.index().records.len();
    ws.restart(b);
    assert!(online(&ws, b));
    assert!(
        !ws.devs[b].session.as_ref().unwrap().is_tagged(),
        "the catch-up from a current cursor brings nothing tagged"
    );
    ws.edit(b, DOCS[0], 3);
    ws.run(500);
    let records = ws.index().records;
    assert_eq!(records.len(), records_before + 3, "each push stored once");
    let tag = curvyo_sync_core::stream_tag(WORKSPACE, DOCS[0]);
    assert!(records.iter().skip(records_before).all(|r| r.tag == tag));
    let session = ws.devs[b].session.as_ref().unwrap();
    assert_eq!(session.waiting(), 0, "every push acknowledged");
    assert!(session.is_tagged());
    assert_eq!(session.stream_cursor(DOCS[0]), records.last().unwrap().seq);
    assert!(ws.equal(&[a, b]));
}

/// The same for a device that was online while another converted the room: it learns of the
/// tags from the relay's answer to its first untagged push.
#[test]
fn a_device_online_during_another_ones_conversion_pushes_into_its_streams() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, false)]);
    let (b, c) = (devs[1], devs[2]);
    ws.set_link(devs[0], false);
    ws.edit(b, DOCS[0], 500);
    ws.run(500);
    assert!(ws.converted(), "{:?}", ws.index());
    let zero = |ws: &Ws| {
        ws.index()
            .records
            .iter()
            .filter(|r| r.tag == [0; 16])
            .count()
    };
    assert_eq!(zero(&ws), 0, "the conversion pruned the untagged part");
    ws.edit(c, DOCS[1], 2);
    ws.run(500);
    // C, not knowing, also converts at its own due snapshot (harmless); its pushes are stored
    // under the document's tag, never in the untagged part.
    assert_eq!(zero(&ws), 0, "{:?}", ws.index().records);
    assert!(ws.devs[c].session.as_ref().unwrap().is_tagged());
    assert_eq!(ws.devs[c].session.as_ref().unwrap().waiting(), 0);
    assert!(ws.equal(&[b, c]));
}

/// Should 7 of architect review 1: the host stores whether the room is tagged and passes it in
/// at the next start. Stored right, the first push goes under its stream's tag at once, without
/// the `Nack{tagged}` round of an unknown room (the test above).
#[test]
fn a_stored_tagged_flag_sends_the_first_push_tagged() {
    let mut ws = Ws::new();
    let a = ws.add(1, false);
    ws.share(a);
    let b = ws.add(2, false);
    ws.admit(a, b);
    ws.edit(a, DOCS[1], 3);
    ws.run(200);
    let records_before = ws.index().records.len();
    ws.restart_knowing(b, true);
    ws.edit(b, DOCS[0], 3);
    ws.run(500);
    let records = ws.index().records;
    assert_eq!(records.len(), records_before + 3);
    let tag = curvyo_sync_core::stream_tag(WORKSPACE, DOCS[0]);
    assert!(records.iter().skip(records_before).all(|r| r.tag == tag));
    assert_eq!(ws.devs[b].session.as_ref().unwrap().waiting(), 0);
    assert!(ws.equal(&[a, b]));
}

/// A stored flag that is wrong (the room is untagged) is harmless: the device's pushes go
/// tagged, which is what its own next due snapshot does anyway; every version 5 device routes
/// them by their sealed stream id, every push is acknowledged once, and the documents stay equal.
#[test]
fn a_wrong_stored_tagged_flag_loses_nothing() {
    let (mut ws, devs) = untagged_room(&[(2, false), (3, false)]);
    let (b, c) = (devs[1], devs[2]);
    ws.set_link(devs[0], false);
    let records_before = ws.index().records.len();
    ws.restart_knowing(b, true);
    ws.edit(b, DOCS[0], 3);
    ws.edit(c, DOCS[1], 2);
    ws.run(500);
    let records = ws.index().records;
    assert_eq!(records.len(), records_before + 5, "each push stored once");
    let tag = curvyo_sync_core::stream_tag(WORKSPACE, DOCS[0]);
    assert_eq!(records.iter().filter(|r| r.tag == tag).count(), 3);
    assert_eq!(ws.devs[b].session.as_ref().unwrap().waiting(), 0);
    assert_eq!(ws.devs[c].session.as_ref().unwrap().waiting(), 0);
    assert!(ws.equal(&[b, c]));
    // A device joining afterwards reads the room whole and equals them.
    let d = ws.add(4, false);
    ws.admit(b, d);
    ws.run(200);
    assert!(ws.equal(&[b, c, d]));
}
