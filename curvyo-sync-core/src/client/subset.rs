//! The per-stream fetch state of a browser's subset session in protocol 5 (ADR 17n3 notes
//! 2026-12-22, plan C2.2).
//!
//! A subset session's `Hello` names `since_seq` `u64::MAX`: the relay sends the keyring and
//! `Welcome` only. Right after the `Welcome` the session sends one `Fetch` with the untagged part
//! (the zero tag), the workspace's list and every stream the host holds, each from its stored
//! cursor, and the `Ping` whose `Pong` ends their catch-up. A press on a document fetches its
//! stream on the open connection (never queued while offline); a cancel reconnects without it.
//! The room cursor is never moved in this mode: the host's `server_seq` stays what all mode left.
//! A stream's cursor is handed out ([`ClientSession::stored_stream_cursor`]) only once that
//! stream's catch-up ended and while no relay fault was seen on it ("stored means acknowledged"
//! per stream, architect review 1 of c2, D).

use std::collections::BTreeMap;

use super::{ClientOutput, ClientSession, SessionError, SessionEvent, State};
use crate::frame::{ClientFrame, FETCH_TAGS_MAX, PROTOCOL_TAGS, StreamTag};
use crate::relay::Bytes;
use crate::stream_tag::stream_tag;

/// The zero tag: the untagged part of a room.
const ZERO: StreamTag = [0; 16];

/// One stream a subset session receives.
#[derive(Debug, Clone)]
struct Fetched {
    /// The sealed stream id; `None` for the untagged part.
    stream: Option<[u8; 16]>,
    /// The cursor its next `Fetch` names.
    since: u64,
    /// The envelope bytes received for it since its last `Fetch` (snapshot parts and records).
    received: u64,
    /// Its catch-up ended once in this session (a `Pong` after its `Fetch`); a later fetch of it
    /// on a new connection keeps this, since the cursor it hands out stays true.
    caught_up: bool,
    /// Where its `Fetch` on this connection stands.
    fetch: FetchState,
    /// A tagged record or snapshot part of it arrived in this session.
    tagged_seen: bool,
    /// A record or snapshot entry under its tag was not its own (a relay fault): its cursor is
    /// never handed out in this session.
    fault: bool,
}

/// Where the `Fetch` of one stream on the open connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FetchState {
    /// None went out on this connection, or its catch-up ended.
    Idle,
    /// It went out and its `Pong` has not come.
    Sent,
    /// The `Pong` after it came while a record of it still waited for a key.
    Ponged,
}

/// How far the fetch of one stream is (criterion 47 c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchProgress {
    /// The envelope bytes received for it since its `Fetch`.
    pub received: Bytes,
    /// Its catch-up ended (the `Pong` after its `Fetch` came).
    pub done: bool,
}

impl FetchProgress {
    /// The number shown against `total` (the list's `bytes` register): `min(received, total)`,
    /// so it never passes the total and is held there until the `Pong` (ADR 17n3 note
    /// 2026-12-22, answer 20.13 A1). The total itself once done.
    #[must_use]
    pub fn shown(&self, total: Bytes) -> Bytes {
        if self.done {
            total
        } else {
            Bytes(self.received.0.min(total.0))
        }
    }
}

/// The subset part of a session's state.
#[derive(Debug, Default)]
pub(super) struct Subset {
    /// The host asked for subset mode.
    on: bool,
    /// Every stream the session receives, by tag, the zero tag first.
    streams: BTreeMap<StreamTag, Fetched>,
    /// Tags of a `Fetch` sent since the last `Ping`.
    unpinged: Vec<StreamTag>,
    /// The room head at which each stream was last read again ([`ClientSession::refetch_stream`]).
    refetched: BTreeMap<StreamTag, u64>,
    /// Fallen back to a relay below protocol 5, this session read the room from 0 to the end of
    /// a catch-up: its later connections read on from its cursor.
    read_whole: bool,
}

impl Subset {
    /// The tags of the `Fetch` before the next `Ping`.
    pub(super) fn take_unpinged(&mut self) -> Vec<StreamTag> {
        core::mem::take(&mut self.unpinged)
    }
}

impl ClientSession {
    /// Makes this a subset session (a browser that does not keep the workspace): the untagged
    /// part from `zero_since`, the workspace's list and every stream of `held` (stream id and
    /// its stored cursor) are fetched at each connection. Called before the socket opens; on an
    /// open connection the session reconnects. A relay of protocol 4 has no subset mode: the
    /// session then syncs the whole room as c1 did, read from 0 up to the end of its first
    /// catch-up (documents this browser evicted lie below the cursor it was made with, architect
    /// review 2 of c2, must 3), from its cursor after that.
    pub fn use_subset(&mut self, zero_since: u64, held: &[([u8; 16], u64)]) {
        self.subset.on = true;
        self.subset.read_whole = false;
        self.subset.streams.clear();
        self.subset.streams.insert(ZERO, fetched(None, zero_since));
        self.tagged.book.begin(ZERO, None, zero_since);
        let list = self.room.0;
        let list_since = held.iter().find(|(s, _)| *s == list).map_or(0, |(_, c)| *c);
        self.add_fetched(list, list_since);
        for (stream, since) in held {
            self.add_fetched(*stream, *since);
        }
        self.reconnect();
    }

    /// Makes this an all-mode session (a kept workspace, ADR 17n3 note 2026-12-22 decision 4):
    /// the whole room from `since` (the host's `server_seq`, 0 for a workspace it never held
    /// whole). On an open connection the session reconnects.
    pub fn use_all(&mut self, since: u64) {
        self.subset = Subset::default();
        self.delivered = since;
        self.pending.clear();
        self.reconnect();
    }

    /// Whether the host asked for subset mode (whatever the relay speaks).
    pub(super) fn subset_asked(&self) -> bool {
        self.subset.on
    }

    /// Whether the open or next connection is in subset mode: asked for, and the relay speaks
    /// protocol 5.
    #[must_use]
    pub fn is_subset(&self) -> bool {
        self.subset.on && self.protocol >= PROTOCOL_TAGS
    }

    /// Fetches the stream `stream` from `since` on the open connection (a document opened in a
    /// subset session); it is fetched again at every later connection. A stream fetched already
    /// changes nothing.
    ///
    /// # Errors
    /// `Offline` while the session is not online: nothing is queued (ux-notes 20.13 A7);
    /// `Ended`.
    pub fn fetch_stream(&mut self, stream: [u8; 16], since: u64) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if !self.is_online() || !self.is_subset() {
            return Err(SessionError::Offline);
        }
        let tag = stream_tag(self.room, stream);
        if self.subset.streams.contains_key(&tag) {
            return Ok(());
        }
        self.add_fetched(stream, since);
        self.send_fetch(&[tag]);
        self.send_ping();
        Ok(())
    }

    /// Stops receiving `stream`: the session reconnects without it (there is no unsubscribe),
    /// its outbox goes along, and what came of the stream is forgotten. The workspace's list and
    /// the untagged part cannot be cancelled.
    pub fn cancel_stream(&mut self, stream: [u8; 16]) {
        let tag = stream_tag(self.room, stream);
        if stream == self.room.0 || self.subset.streams.remove(&tag).is_none() {
            return;
        }
        self.tagged.book.forget(&tag);
        self.reconnect();
    }

    /// Reads the fetched stream `stream` again from its newest snapshot ("Get again from the
    /// cloud", or a record of it that does not apply here; c1 review 3 items 1 and 3): its cursor
    /// and the untagged part's go back to 0 (the stream's older records may be untagged, architect
    /// review 2 of c2, must 2), one `Fetch` of the two goes out on the open connection (offline,
    /// the next connection fetches them from 0) and their catch-up runs again; the other streams
    /// are untouched.
    /// Unless `force`, at most once per room head. `false` for an all-mode session or a stream
    /// not fetched: the caller reads the room whole instead ([`Self::refetch`]).
    pub fn refetch_stream(&mut self, stream: [u8; 16], force: bool) -> bool {
        if self.state == State::Ended || !self.is_subset() {
            return false;
        }
        let tag = stream_tag(self.room, stream);
        if !self.subset.streams.contains_key(&tag) {
            return false;
        }
        let head = self.head_seq;
        if !force
            && self
                .subset
                .refetched
                .get(&tag)
                .is_some_and(|at| *at >= head)
        {
            return true;
        }
        self.subset.refetched.insert(tag, head);
        let tags = [ZERO, tag];
        for t in &tags {
            self.tagged.book.rewind(t, 0);
            if let Some(f) = self.subset.streams.get_mut(t) {
                f.since = 0;
                f.caught_up = false;
            }
        }
        if self.is_online() {
            self.send_fetch(&tags);
            self.send_ping();
        }
        true
    }

    /// How far the fetch of `stream` is; `None` for a stream this session does not fetch.
    #[must_use]
    pub fn fetch_progress(&self, stream: [u8; 16]) -> Option<FetchProgress> {
        let fetched = self.subset.streams.get(&stream_tag(self.room, stream))?;
        Some(FetchProgress {
            received: Bytes(fetched.received),
            done: fetched.caught_up && fetched.fetch == FetchState::Idle,
        })
    }

    /// Whether a tagged record or snapshot part of the workspace's list arrived in this session:
    /// the room is converted (answer 20.13 A1). It turns `true` at the first such envelope, which
    /// may come before the list's catch-up ended; `false` until then.
    #[must_use]
    pub fn list_tagged(&self) -> bool {
        self.subset
            .streams
            .get(&stream_tag(self.room, self.room.0))
            .is_some_and(|f| f.tagged_seen)
    }

    /// The cursor the host may store for `stream` (its `|s|` key): every record of the stream up
    /// to it is delivered and every own push up to it acknowledged. `None` until the stream's
    /// catch-up ended, after a relay fault on it, or for a stream not fetched.
    #[must_use]
    pub fn stored_stream_cursor(&self, stream: [u8; 16]) -> Option<u64> {
        self.stored_cursor_of(&stream_tag(self.room, stream))
    }

    /// The cursor the host may store for the untagged part, as for a stream.
    #[must_use]
    pub fn stored_zero_cursor(&self) -> Option<u64> {
        self.stored_cursor_of(&ZERO)
    }

    /// The streams this subset session fetches (the list's included), in tag order.
    #[must_use]
    pub fn fetched_streams(&self) -> Vec<[u8; 16]> {
        self.subset
            .streams
            .values()
            .filter_map(|f| f.stream)
            .collect()
    }

    fn stored_cursor_of(&self, tag: &StreamTag) -> Option<u64> {
        let fetched = self.subset.streams.get(tag)?;
        (fetched.caught_up && !fetched.fault).then(|| self.tagged.book.cursor(tag))
    }

    /// The app found a snapshot entry under `tag` that is not its sealed stream's: that stream's
    /// cursor is not handed out in this session.
    pub fn note_stream_fault(&mut self, tag: StreamTag) {
        if let Some(fetched) = self.subset.streams.get_mut(&tag) {
            fetched.fault = true;
        }
        self.note_relay_fault();
    }

    fn add_fetched(&mut self, stream: [u8; 16], since: u64) {
        let tag = stream_tag(self.room, stream);
        self.tagged.book.begin(tag, Some(stream), since);
        self.subset
            .streams
            .entry(tag)
            .or_insert_with(|| fetched(Some(stream), since));
    }

    /// The tags of the streams a subset session holds whole: fetched, caught up and without a
    /// relay fault. Snapshots are built only from those (architect review 1 of c2, A and B).
    pub(super) fn subset_whole_tags(&self) -> Vec<StreamTag> {
        self.subset
            .streams
            .iter()
            .filter(|(tag, f)| **tag != ZERO && f.caught_up && !f.fault)
            .map(|(tag, _)| *tag)
            .collect()
    }

    /// A restored room (`restore.rs`): every stream's next `Fetch` names at most its head.
    pub(super) fn subset_rewind_all(&mut self, head: u64) {
        for f in self.subset.streams.values_mut() {
            f.since = f.since.min(head);
        }
    }

    /// The `Welcome` of a subset connection: one `Fetch` of every stream from its cursor; the
    /// `Ping` the caller sends next ends their catch-up.
    pub(super) fn fetch_on_welcome(&mut self) {
        if !self.is_subset() {
            return;
        }
        let tags: Vec<StreamTag> = self.subset.streams.keys().copied().collect();
        for tag in &tags {
            let since = self.tagged.book.cursor(tag);
            if let Some(f) = self.subset.streams.get_mut(tag) {
                f.since = f.since.max(since);
            }
        }
        self.send_fetch(&tags);
    }

    fn send_fetch(&mut self, tags: &[StreamTag]) {
        for chunk in tags.chunks(FETCH_TAGS_MAX) {
            let mut streams = Vec::with_capacity(chunk.len());
            for tag in chunk {
                if let Some(f) = self.subset.streams.get_mut(tag) {
                    f.received = 0;
                    f.fetch = FetchState::Sent;
                    streams.push((*tag, f.since));
                }
            }
            if streams.is_empty() {
                continue;
            }
            self.subset.unpinged.extend(streams.iter().map(|(t, _)| *t));
            self.send(&ClientFrame::Fetch { streams });
        }
    }

    /// Envelope bytes of `tag` arrived (progress), and whether they were tagged.
    pub(super) fn fetch_received(&mut self, tag: &StreamTag, len: usize) {
        if let Some(f) = self.subset.streams.get_mut(tag) {
            f.received = f
                .received
                .saturating_add(u64::try_from(len).unwrap_or(u64::MAX));
            f.tagged_seen |= *tag != ZERO;
        }
    }

    /// The `Pong` after a `Fetch` came: those streams' catch-up ends once nothing of them waits
    /// for a key.
    pub(super) fn fetches_ponged(&mut self, tags: &[StreamTag]) {
        for tag in tags {
            if let Some(f) = self.subset.streams.get_mut(tag)
                && f.fetch == FetchState::Sent
            {
                f.fetch = FetchState::Ponged;
            }
        }
        self.settle_fetches();
    }

    /// Ends the catch-up of every ponged stream of which no record waits for a key; each is
    /// told the host ([`SessionEvent::StreamFetched`]).
    pub(super) fn settle_fetches(&mut self) {
        let mut done = Vec::new();
        for (tag, f) in &mut self.subset.streams {
            if f.fetch == FetchState::Ponged
                && !self.pending.iter().any(|incoming| incoming.tag == *tag)
            {
                f.fetch = FetchState::Idle;
                f.caught_up = true;
                done.push(f.stream);
            }
        }
        for stream in done {
            self.event(SessionEvent::StreamFetched { stream });
        }
    }

    /// A resync in subset mode reads every stream again from 0; nothing is handed out until
    /// its catch-up ended again.
    pub(super) fn subset_resync(&mut self) {
        let tags: Vec<StreamTag> = self.subset.streams.keys().copied().collect();
        for tag in tags {
            self.tagged.book.rewind(&tag, 0);
            if let Some(f) = self.subset.streams.get_mut(&tag) {
                f.since = 0;
                f.caught_up = false;
            }
        }
    }

    /// The cursor the `Hello` of a session that asked for subset mode names while its relay is
    /// below protocol 5: 0 until one catch-up from 0 ended, with nothing delivered or waiting
    /// before it (must 3); `None` otherwise (subset mode, or all mode as asked).
    pub(super) fn fallback_since(&mut self) -> Option<u64> {
        if !self.subset.on || self.protocol >= PROTOCOL_TAGS || self.subset.read_whole {
            return None;
        }
        self.delivered = 0;
        self.pending.clear();
        Some(0)
    }

    /// A catch-up ended: a fallen-back session has read the room from 0.
    pub(super) fn subset_caught_up(&mut self) {
        if self.subset.on && self.protocol < PROTOCOL_TAGS {
            self.subset.read_whole = true;
        }
    }

    /// The link is lost: a fetch in flight starts again on the next connection.
    pub(super) fn subset_lost(&mut self) {
        self.subset.unpinged.clear();
        for f in self.subset.streams.values_mut() {
            f.fetch = FetchState::Idle;
        }
    }

    /// Closes the open connection and opens a new one; the outbox goes along. Offline, the next
    /// connection already carries the change.
    pub(super) fn reconnect(&mut self) {
        if !matches!(self.state, State::Handshake | State::Joined { .. }) {
            return;
        }
        self.peers.clear();
        // The old connection's `Challenge` and admission: a `Hello` of the new one refused before
        // its own `Challenge` comes from an older relay (`on_refused`).
        self.nonce = None;
        self.ticketed = None;
        self.grouped = None;
        for connection in self.presence.forget_all() {
            self.event(SessionEvent::PresenceGone { connection });
        }
        for item in self.outbox.values_mut() {
            item.sent = false;
        }
        self.subset_lost();
        self.share_link_lost();
        self.tagged_snapshot_not_stored();
        self.state = State::Connecting;
        self.out.push(ClientOutput::Close);
        self.out.push(ClientOutput::Connect);
    }
}

fn fetched(stream: Option<[u8; 16]>, since: u64) -> Fetched {
    Fetched {
        stream,
        since,
        received: 0,
        caught_up: false,
        fetch: FetchState::Idle,
        tagged_seen: false,
        fault: false,
    }
}
