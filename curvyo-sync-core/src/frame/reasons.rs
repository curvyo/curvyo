//! The reasons and outcomes relay frames carry (ADR 0031 decisions 5, 6a, ADR 17n3 decision 6).

/// Why the relay refused a connection or a frame (ADR 0031 decisions 5 and 6a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalReason {
    /// The invite was already claimed.
    Used,
    /// The invite is past its expiry by the relay's clock.
    Expired,
    /// The identity is not a current member and offered no valid genesis or claim.
    NotAMember,
    /// A message is over [`MAX_MESSAGE_LEN`](super::MAX_MESSAGE_LEN).
    TooLarge,
    /// A frame was malformed or out of order.
    Protocol,
    /// The identity was removed from the room's keyring.
    Removed,
    /// No pairing slot has that number (protocol 3).
    Unknown,
    /// The pairing code was locked after too many tries (protocol 3).
    Locked,
    /// The pairing slot already has a joiner, or the relay holds its most slots (protocol 3).
    Busy,
    /// A backup write's signature or write key does not check out (protocol 3).
    Forbidden,
    /// The source address is over its share of unauthenticated connections or was refused after
    /// too many failed proofs (protocol 4; sent before the `Hello`, so an older client reads a
    /// malformed frame and closes).
    Rate,
    /// The room was deleted from the server (protocol 4, ADR 17n3 decision 7): sent to every
    /// connection of the room when it is deleted, and to a `Hello` for its id once the `Proof`
    /// verifies. Terminal: the room is not created again.
    Deleted,
    /// The cloud requires a login and this connection has none: no valid ticket (a ticket the
    /// relay does not know, used or expired ends the connection too), or past the grace no
    /// account (protocol 4; criteria 29 and 42). Terminal; local work goes on.
    LoginRequired,
    /// The account this connection acts for, or owns the room it asked for, is disabled or was
    /// deleted (protocol 4; criterion 34). Terminal; local work goes on.
    AccountDisabled,
}

/// What an admin's `Link` asks for (protocol 4, ADR zway note 2026-12-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// The room is the account's device group: at most one room per account.
    Group,
    /// The room is one the account's storage pays for.
    Room,
    /// The room is a connector's machine room the account owns (protocol 6, yccg-cloud adrs.md
    /// §d.2.1): its proven members are admitted acting for the owner.
    Machine,
}

/// How the relay answered a `Link`; none ends the session (a refusal would, and a bookkeeping
/// "no" must not stop a room from syncing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkOutcome {
    /// The room is linked to the account (also: it was already).
    Done,
    /// The room is linked to another account.
    LinkedRoom,
    /// The account already links another device group room.
    LinkedAccount,
    /// The server could not store the link; nothing changed.
    Store,
}

/// Why the relay did not store a pushed record (protocol 4, ADR 17n3 decision 6). The record is
/// not stored and not relayed; the client sends it again later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NackReason {
    /// The room is over its record rate.
    Rate,
    /// The server cannot store: its disk is read-only or full.
    Store,
    /// The room is at its quota (or the instance at its total), so the record or snapshot was
    /// not stored (criterion 11). `client_id` 0 is a snapshot, which is not a push.
    Full,
    /// Protocol 5: the room is tagged and the push came untagged; it was not stored, and the
    /// client sends it again under its stream's tag (a device that did not know the room was
    /// tagged, plan C2.2 stage 3). Never sent to a connection of protocol 1 to 4.
    Tagged,
}

/// Why a pairing ended, sent by either side and forwarded by the relay (ADR 0040 decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PairCloseReason {
    /// The joiner's confirmation did not check out: a wrong code (opener only).
    Wrong,
    /// The maker cancelled.
    Cancelled,
    /// The opener locked the code after too many wrong tries (opener only).
    Locked,
    /// The pairing finished (opener only).
    Done,
    /// The other side's connection ended (relay only).
    Gone,
}

/// Why a connector channel ended (protocol 6, yccg-cloud adrs.md §d.2.1): one byte, the same
/// enum in `ChannelClose` (client to relay) and `ChannelEnded` (relay to client).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelReason {
    /// The other end closed it (a `ChannelClose` of any reason reaches the other side so).
    Closed,
    /// The target is not a member of the room or has no admitted connection: one answer for both.
    Offline,
    /// The other end's connection ended.
    Gone,
    /// The channel is over its message rate, or the other side's outbox is full.
    Rate,
    /// The connection holds its most channels or opened too many this minute.
    Limit,
    /// A channel body is over 65,535 bytes.
    TooLarge,
    /// A frame for a number that is not open, a number already open, or a failed channel.
    Protocol,
}

impl ChannelReason {
    /// The wire byte.
    #[must_use]
    pub fn to_byte(self) -> u8 {
        match self {
            Self::Closed => 0,
            Self::Offline => 1,
            Self::Gone => 2,
            Self::Rate => 3,
            Self::Limit => 4,
            Self::TooLarge => 5,
            Self::Protocol => 6,
        }
    }

    /// The reason of a wire byte; `None` for an unknown one.
    #[must_use]
    pub fn from_byte(byte: u8) -> Option<Self> {
        Some(match byte {
            0 => Self::Closed,
            1 => Self::Offline,
            2 => Self::Gone,
            3 => Self::Rate,
            4 => Self::Limit,
            5 => Self::TooLarge,
            6 => Self::Protocol,
            _ => return None,
        })
    }
}
