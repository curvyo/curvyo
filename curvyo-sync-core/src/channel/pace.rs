//! The receiver's pace of a connector channel (yccg-cloud adrs.md §d.2.3, criterion 88): a
//! bounded queue of data records handed on at most 50 frames per second with bursts of 200.

use std::collections::VecDeque;

use crate::Millis;

/// Frames handed on per second, refilled continuously (ADR m3wr decision 8).
pub const CHANNEL_FRAMES_PER_SECOND: u64 = 50;
/// Frames handed on at once after a quiet time.
pub const CHANNEL_FRAME_BURST: u64 = 200;
/// Data records held for a channel before it ends `rate`.
pub const CHANNEL_QUEUE_RECORDS: usize = 1_024;
/// Bytes of data records held for a channel before it ends `rate`.
pub const CHANNEL_QUEUE_BYTES: usize = 4 * 1024 * 1024;

/// A token bucket in thousandths of a frame, so that a refill of 50 per second is exact in
/// whole milliseconds.
#[derive(Debug, Clone)]
pub(crate) struct Bucket {
    milli: u64,
    at: Millis,
}

impl Bucket {
    /// A full bucket at `now`.
    pub(crate) fn full(now: Millis) -> Self {
        Self {
            milli: CHANNEL_FRAME_BURST * 1000,
            at: now,
        }
    }

    /// Adds what the time since the last refill earned; a clock that went back adds nothing.
    pub(crate) fn refill(&mut self, now: Millis) {
        let elapsed = now.since(self.at);
        if now > self.at {
            self.at = now;
        }
        self.milli = self
            .milli
            .saturating_add(elapsed.saturating_mul(CHANNEL_FRAMES_PER_SECOND))
            .min(CHANNEL_FRAME_BURST * 1000);
    }

    /// The time of the last refill.
    pub(crate) fn at(&self) -> Millis {
        self.at
    }

    /// Whether one whole frame may be handed on.
    pub(crate) fn has_one(&self) -> bool {
        self.milli >= 1000
    }

    /// Spends one frame.
    pub(crate) fn take_one(&mut self) {
        self.milli = self.milli.saturating_sub(1000);
    }

    /// The milliseconds until one frame is earned (0 when one is there).
    pub(crate) fn wait_ms(&self) -> u64 {
        (1000_u64.saturating_sub(self.milli)).div_ceil(CHANNEL_FRAMES_PER_SECOND)
    }
}

/// The data records received and not yet handed on, with their byte count.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    records: VecDeque<(bool, Vec<u8>)>,
    bytes: usize,
}

impl Queue {
    /// Appends a part; `false` when either bound would be passed (the channel ends `rate`).
    pub(crate) fn push(&mut self, last: bool, body: Vec<u8>) -> bool {
        if self.records.len() >= CHANNEL_QUEUE_RECORDS
            || self.bytes.saturating_add(body.len()) > CHANNEL_QUEUE_BYTES
        {
            return false;
        }
        self.bytes += body.len();
        self.records.push_back((last, body));
        true
    }

    /// The oldest part.
    pub(crate) fn pop(&mut self) -> Option<(bool, Vec<u8>)> {
        let part = self.records.pop_front()?;
        self.bytes -= part.1.len();
        Some(part)
    }

    /// Whether the oldest part ends a frame (`None` when empty).
    pub(crate) fn front_is_last(&self) -> Option<bool> {
        self.records.front().map(|(last, _)| *last)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bucket_gives_a_burst_then_fifty_a_second() {
        let mut bucket = Bucket::full(Millis(0));
        let mut handed = 0;
        while bucket.has_one() {
            bucket.take_one();
            handed += 1;
        }
        assert_eq!(handed, CHANNEL_FRAME_BURST);
        assert_eq!(bucket.wait_ms(), 20);
        bucket.refill(Millis(19));
        assert!(!bucket.has_one());
        bucket.refill(Millis(20));
        assert!(bucket.has_one());
        bucket.refill(Millis(1_000_000));
        assert_eq!(bucket.milli, CHANNEL_FRAME_BURST * 1000);
    }

    #[test]
    fn a_clock_that_goes_back_earns_nothing() {
        let mut bucket = Bucket::full(Millis(1000));
        for _ in 0..CHANNEL_FRAME_BURST {
            bucket.take_one();
        }
        bucket.refill(Millis(10));
        assert!(!bucket.has_one());
        bucket.refill(Millis(1020));
        assert!(bucket.has_one());
    }

    #[test]
    fn the_queue_holds_1024_records_or_4_mib() {
        let mut queue = Queue::default();
        for _ in 0..CHANNEL_QUEUE_RECORDS {
            assert!(queue.push(false, vec![0]));
        }
        assert!(!queue.push(true, vec![0]));
        let mut queue = Queue::default();
        for _ in 0..64 {
            assert!(queue.push(false, vec![0; 65_536]));
        }
        assert!(!queue.push(true, vec![0]));
        assert_eq!(queue.pop().map(|p| p.1.len()), Some(65_536));
        assert!(queue.push(true, vec![0]));
    }
}
