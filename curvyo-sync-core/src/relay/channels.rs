//! The relay's connector channels (protocol 6, yccg-cloud adrs.md §d.2.1): which channel number
//! of one connection is which number of another, and the limits per connection.
//!
//! The relay routes Noise bytes it cannot read and forgets them: nothing of a channel is stored,
//! logged or counted per room. A channel number is local to its connection; the relay translates
//! it and never shows one side's number to the other.

use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::MemberId;

use super::RelayOutput;
use crate::frame::{CHANNEL_BODY_MAX, ChannelReason, ConnectionId, RelayFrame};
use crate::time::Millis;

/// Open channels per connection, as opener or target.
pub const CHANNELS_PER_CONNECTION: usize = 16;
/// `ChannelOpen` frames per connection in any 60 s.
pub const CHANNEL_OPENS_PER_MINUTE: usize = 30;
/// Channel messages per connection per second, refilled continuously.
pub const CHANNEL_MESSAGES_PER_SECOND: u64 = 400;
/// Channel messages per connection at once after a quiet time.
pub const CHANNEL_MESSAGE_BURST: u64 = 2_000;

/// The window of [`CHANNEL_OPENS_PER_MINUTE`].
const OPEN_WINDOW_MS: u64 = 60_000;

/// One side of an open channel: the other connection and its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Far {
    connection: ConnectionId,
    channel: u32,
}

/// What the relay keeps of one connection's channels.
#[derive(Debug)]
struct PerConnection {
    /// The last number the relay gave this connection as a target.
    counter: u32,
    /// The times of its `ChannelOpen`s in the last minute.
    opens: VecDeque<Millis>,
    /// Message tokens in thousandths and the time of the last refill.
    tokens_milli: u64,
    at: Millis,
}

impl PerConnection {
    fn new(now: Millis) -> Self {
        Self {
            counter: 0,
            opens: VecDeque::new(),
            tokens_milli: CHANNEL_MESSAGE_BURST * 1000,
            at: now,
        }
    }

    /// Spends one message token at `now`; `false` past the rate.
    fn take_message(&mut self, now: Millis) -> bool {
        let elapsed = now.since(self.at);
        if now > self.at {
            self.at = now;
        }
        self.tokens_milli = self
            .tokens_milli
            .saturating_add(elapsed.saturating_mul(CHANNEL_MESSAGES_PER_SECOND))
            .min(CHANNEL_MESSAGE_BURST * 1000);
        if self.tokens_milli < 1000 {
            return false;
        }
        self.tokens_milli -= 1000;
        true
    }

    /// Counts one `ChannelOpen` at `now`; `false` past the minute's limit.
    fn take_open(&mut self, now: Millis) -> bool {
        while self
            .opens
            .front()
            .is_some_and(|at| now.since(*at) >= OPEN_WINDOW_MS)
        {
            self.opens.pop_front();
        }
        if self.opens.len() >= CHANNEL_OPENS_PER_MINUTE {
            return false;
        }
        self.opens.push_back(now);
        true
    }
}

/// A `ChannelOpen` as the relay resolved it.
pub(super) struct Open {
    pub(super) from: ConnectionId,
    pub(super) from_member: MemberId,
    pub(super) channel: u32,
    /// The target's newest admitted protocol 6 connection in the same room, `None` when it has
    /// none or is not a member (one answer for both).
    pub(super) target: Option<ConnectionId>,
    pub(super) handshake: Vec<u8>,
}

/// Every open channel of the relay.
#[derive(Debug, Default)]
pub(super) struct Channels {
    ends: BTreeMap<(ConnectionId, u32), Far>,
    connections: BTreeMap<ConnectionId, PerConnection>,
}

fn ended(connection: ConnectionId, channel: u32, reason: ChannelReason) -> RelayOutput {
    RelayOutput::Send {
        connection,
        frame: RelayFrame::ChannelEnded { channel, reason },
    }
}

impl Channels {
    /// How many channels are open (each counted once).
    pub(super) fn open_count(&self) -> usize {
        self.ends.len() / 2
    }

    fn count_of(&self, connection: ConnectionId) -> usize {
        self.ends
            .range((connection, 0)..=(connection, u32::MAX))
            .count()
    }

    fn per(&mut self, connection: ConnectionId, now: Millis) -> &mut PerConnection {
        self.connections
            .entry(connection)
            .or_insert_with(|| PerConnection::new(now))
    }

    /// Ends one channel at both sides: `here` hears `near_reason`, the far side `far_reason`.
    fn end_both(
        &mut self,
        here: ConnectionId,
        channel: u32,
        near_reason: Option<ChannelReason>,
        far_reason: ChannelReason,
        out: &mut Vec<RelayOutput>,
    ) {
        if let Some(far) = self.ends.remove(&(here, channel)) {
            self.ends.remove(&(far.connection, far.channel));
            out.push(ended(far.connection, far.channel, far_reason));
        }
        if let Some(reason) = near_reason {
            out.push(ended(here, channel, reason));
        }
    }

    /// A `ChannelOpen`: limits first, then the opener's number, then the target.
    pub(super) fn open(&mut self, open: Open, now: Millis, out: &mut Vec<RelayOutput>) {
        let Open {
            from,
            from_member,
            channel,
            target,
            handshake,
        } = open;
        if !self.per(from, now).take_open(now) {
            out.push(ended(from, channel, ChannelReason::Rate));
            return;
        }
        if self.ends.contains_key(&(from, channel)) {
            // The number is now ambiguous: the channel that held it ends too.
            self.end_both(
                from,
                channel,
                Some(ChannelReason::Protocol),
                ChannelReason::Gone,
                out,
            );
            return;
        }
        if handshake.len() > CHANNEL_BODY_MAX {
            out.push(ended(from, channel, ChannelReason::TooLarge));
            return;
        }
        let Some(target) = target.filter(|t| *t != from) else {
            out.push(ended(from, channel, ChannelReason::Offline));
            return;
        };
        if self.count_of(from) >= CHANNELS_PER_CONNECTION
            || self.count_of(target) >= CHANNELS_PER_CONNECTION
        {
            out.push(ended(from, channel, ChannelReason::Limit));
            return;
        }
        let Some(far_number) = self.next_number(target, now) else {
            out.push(ended(from, channel, ChannelReason::Limit));
            return;
        };
        self.ends.insert(
            (from, channel),
            Far {
                connection: target,
                channel: far_number,
            },
        );
        self.ends.insert(
            (target, far_number),
            Far {
                connection: from,
                channel,
            },
        );
        out.push(RelayOutput::Send {
            connection: target,
            frame: RelayFrame::ChannelIncoming {
                channel: far_number,
                from: from_member,
                handshake,
            },
        });
    }

    /// The next number of `connection`'s counter from 1, skipping any it holds open (a number it
    /// chose itself as an opener); never one given before while it lives.
    fn next_number(&mut self, connection: ConnectionId, now: Millis) -> Option<u32> {
        loop {
            let per = self.per(connection, now);
            per.counter = per.counter.checked_add(1)?;
            let number = per.counter;
            if !self.ends.contains_key(&(connection, number)) {
                return Some(number);
            }
        }
    }

    /// A `ChannelMsg`: forwarded as `ChannelData` under the far number.
    pub(super) fn message(
        &mut self,
        from: ConnectionId,
        channel: u32,
        bytes: Vec<u8>,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) {
        let Some(far) = self.ends.get(&(from, channel)).copied() else {
            out.push(ended(from, channel, ChannelReason::Protocol));
            return;
        };
        if bytes.len() > CHANNEL_BODY_MAX {
            self.end_both(
                from,
                channel,
                Some(ChannelReason::TooLarge),
                ChannelReason::TooLarge,
                out,
            );
            return;
        }
        if !self.per(from, now).take_message(now) {
            self.end_both(
                from,
                channel,
                Some(ChannelReason::Rate),
                ChannelReason::Rate,
                out,
            );
            return;
        }
        out.push(RelayOutput::Send {
            connection: far.connection,
            frame: RelayFrame::ChannelData {
                channel: far.channel,
                bytes,
            },
        });
    }

    /// A `ChannelClose`: the other side hears `closed`, whatever the reason.
    pub(super) fn close(&mut self, from: ConnectionId, channel: u32, out: &mut Vec<RelayOutput>) {
        if self.ends.contains_key(&(from, channel)) {
            self.end_both(from, channel, None, ChannelReason::Closed, out);
        } else {
            out.push(ended(from, channel, ChannelReason::Protocol));
        }
    }

    /// The server's outbox to `connection` could not take a message of `channel`: that channel
    /// ends `rate` at both sides (the connection itself stays).
    pub(super) fn overflow(
        &mut self,
        connection: ConnectionId,
        channel: u32,
        out: &mut Vec<RelayOutput>,
    ) {
        if self.ends.contains_key(&(connection, channel)) {
            self.end_both(
                connection,
                channel,
                Some(ChannelReason::Rate),
                ChannelReason::Rate,
                out,
            );
        }
    }

    /// `connection` ended: each of its channels ends and the other side hears `gone`.
    pub(super) fn connection_ended(
        &mut self,
        connection: ConnectionId,
        out: &mut Vec<RelayOutput>,
    ) {
        let numbers: Vec<u32> = self
            .ends
            .range((connection, 0)..=(connection, u32::MAX))
            .map(|((_, n), _)| *n)
            .collect();
        for number in numbers {
            self.end_both(connection, number, None, ChannelReason::Gone, out);
        }
        self.connections.remove(&connection);
    }
}
