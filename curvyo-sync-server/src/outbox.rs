//! One connection's outgoing frames (ADR 1zr0 decision 6): a byte-bounded queue to its socket
//! task, and behind it a backlog of frames and of envelopes not yet read from disk, taken in
//! order as the socket drains.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use curvyo_sync_core::{RecordKind, RelayFrame, RoomId, StoredRead};
use tokio::sync::mpsc;

use crate::store::{Store, StoreError};

/// The bound of a connection's queue to its socket and, separately, of the frames waiting in
/// memory behind it; a frame past the second bound closes the connection with 1013 and it
/// reconnects with its backoff. A frame is never split, so the queue may hold up to one message
/// more; envelopes still on disk cost no memory until the queue takes them.
pub(crate) const OUTGOING_MAX: usize = 16 * 1024 * 1024;

/// What the hub tells a connection's task.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// Send one binary message.
    Frame(Vec<u8>),
    /// Close the socket (after the frames before it).
    Close,
    /// Close the socket with 1013: it did not drain its queue.
    Overloaded,
}

/// What the connection's task shares with the hub: the channel and the bytes in it.
#[derive(Clone)]
pub(crate) struct Queue {
    tx: mpsc::UnboundedSender<Outgoing>,
    queued: Arc<AtomicUsize>,
}

impl Queue {
    /// A queue and its receiving end.
    pub(crate) fn new() -> (Self, mpsc::UnboundedReceiver<Outgoing>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let queue = Self {
            tx,
            queued: Arc::new(AtomicUsize::new(0)),
        };
        (queue, rx)
    }

    /// The socket task wrote `len` bytes; returns whether the queue is now empty (the hub may
    /// take more from the backlog).
    pub(crate) fn sent(&self, len: usize) -> bool {
        self.queued.fetch_sub(len, Ordering::AcqRel) == len
    }

    fn queued(&self) -> usize {
        self.queued.load(Ordering::Acquire)
    }

    fn send(&self, message: Outgoing) {
        if let Outgoing::Frame(bytes) = &message {
            self.queued.fetch_add(bytes.len(), Ordering::AcqRel);
        }
        // A socket that just closed reports `Gone` next; nothing to do here.
        let _ = self.tx.send(message);
    }
}

/// One frame or one envelope still to send.
enum Pending {
    Frame(Vec<u8>),
    Read(RoomId, StoredRead),
}

/// Why a connection must be closed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum OutboxError {
    /// More than [`OUTGOING_MAX`] bytes are waiting.
    #[error("the connection does not drain its queue")]
    Overflow,
    /// An envelope could not be read (a prune moved it, or the disk failed).
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// A connection's outgoing side in the hub.
pub(crate) struct Outbox {
    queue: Queue,
    backlog: VecDeque<Pending>,
    backlog_bytes: usize,
}

impl Outbox {
    pub(crate) fn new(queue: Queue) -> Self {
        Self {
            queue,
            backlog: VecDeque::new(),
            backlog_bytes: 0,
        }
    }

    /// Queues one frame behind everything before it.
    ///
    /// # Errors
    /// [`OutboxError::Overflow`] when the frames waiting behind a full queue would pass
    /// [`OUTGOING_MAX`].
    pub(crate) fn frame(&mut self, bytes: Vec<u8>) -> Result<(), OutboxError> {
        if self.backlog.is_empty() && self.queue.queued() < OUTGOING_MAX {
            self.queue.send(Outgoing::Frame(bytes));
            return Ok(());
        }
        if self.backlog_bytes + bytes.len() > OUTGOING_MAX {
            return Err(OutboxError::Overflow);
        }
        self.backlog_bytes += bytes.len();
        self.backlog.push_back(Pending::Frame(bytes));
        Ok(())
    }

    /// Queues envelopes to read from disk behind everything before them, and starts reading.
    ///
    /// # Errors
    /// See [`Self::pump`].
    pub(crate) fn reads(
        &mut self,
        room: RoomId,
        reads: &[StoredRead],
        store: &Store,
    ) -> Result<(), OutboxError> {
        self.backlog
            .extend(reads.iter().map(|read| Pending::Read(room, *read)));
        self.pump(store)
    }

    /// Moves the backlog into the queue while the queue is under [`OUTGOING_MAX`], reading
    /// envelopes as it goes.
    ///
    /// # Errors
    /// An envelope that cannot be read.
    pub(crate) fn pump(&mut self, store: &Store) -> Result<(), OutboxError> {
        while self.queue.queued() < OUTGOING_MAX {
            let Some(next) = self.backlog.pop_front() else {
                return Ok(());
            };
            let bytes = match next {
                Pending::Frame(bytes) => {
                    self.backlog_bytes -= bytes.len();
                    bytes
                }
                Pending::Read(room, read) => {
                    let envelope = store.read(room, read)?;
                    let (seq, kind) = match read {
                        StoredRead::Part { covers_seq, .. } => (covers_seq, RecordKind::Snapshot),
                        StoredRead::Record { seq, kind } => (seq, kind),
                    };
                    RelayFrame::Record {
                        seq,
                        kind,
                        envelope,
                    }
                    .encode()
                }
            };
            self.queue.send(Outgoing::Frame(bytes));
        }
        Ok(())
    }

    /// Closes the socket after what is queued; the backlog is dropped.
    pub(crate) fn close(self, overloaded: bool) {
        self.queue.send(if overloaded {
            Outgoing::Overloaded
        } else {
            Outgoing::Close
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A1 to A3: a reader that never drains is refused past the bound, and what it holds stays
    /// below the bound plus one message.
    #[test]
    fn a_reader_that_never_drains_overflows_at_the_bound() {
        let (queue, _never_read) = Queue::new();
        let mut outbox = Outbox::new(queue.clone());
        let frame = vec![0; 1024 * 1024];
        let mut sent = 0;
        while outbox.frame(frame.clone()).is_ok() {
            sent += 1;
            assert!(sent < 100, "never refused");
        }
        assert!(queue.queued() <= OUTGOING_MAX);
        assert!(outbox.backlog_bytes <= OUTGOING_MAX);
        assert_eq!(sent, 2 * OUTGOING_MAX / frame.len());
    }

    /// One message larger than the bound still goes out on an empty queue (a 64 MiB record).
    #[test]
    fn one_large_message_passes_an_empty_queue() {
        let (queue, mut rx) = Queue::new();
        let mut outbox = Outbox::new(queue.clone());
        outbox.frame(vec![1; OUTGOING_MAX + 1]).unwrap();
        outbox.frame(vec![2; 10]).unwrap();
        assert!(outbox.frame(vec![3; OUTGOING_MAX]).is_err());
        let Some(Outgoing::Frame(bytes)) = rx.try_recv().ok() else {
            panic!("the large frame is queued");
        };
        assert!(queue.sent(bytes.len()));
        assert!(
            rx.try_recv().is_err(),
            "the small frame waits in the backlog"
        );
    }

    /// Frames behind a backlog wait for it: order is kept.
    #[test]
    fn frames_keep_their_order_behind_the_backlog() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _) = Store::open(dir.path()).unwrap();
        let (queue, mut rx) = Queue::new();
        let mut outbox = Outbox::new(queue.clone());
        outbox.frame(vec![1; OUTGOING_MAX - 10]).unwrap();
        outbox.backlog.push_back(Pending::Frame(vec![2]));
        outbox.backlog_bytes += 1;
        outbox.frame(vec![3]).unwrap();
        let mut order = Vec::new();
        while let Ok(Outgoing::Frame(bytes)) = rx.try_recv() {
            queue.sent(bytes.len());
            order.push(bytes[0]);
            outbox.pump(&store).unwrap();
        }
        assert_eq!(order, vec![1, 2, 3]);
    }
}
