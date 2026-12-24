//! What both directions of the frame codec share: tag bytes, reason tags and a field reader.

use super::{
    FrameError, LinkKind, LinkOutcome, MAX_MESSAGE_LEN, NackReason, PairCloseReason, RecordKind,
    RefusalReason,
};

/// The number of pairing slots, `2^15`: a slot is below it.
const SLOT_COUNT: u16 = 1 << 15;

pub(in crate::frame) mod tag {
    pub(in crate::frame) const HELLO: u8 = 0x01;
    pub(in crate::frame) const PROOF: u8 = 0x02;
    pub(in crate::frame) const KEYRING: u8 = 0x03;
    pub(in crate::frame) const PUSH: u8 = 0x04;
    pub(in crate::frame) const SNAPSHOT: u8 = 0x05;
    pub(in crate::frame) const AWARENESS: u8 = 0x06;
    pub(in crate::frame) const PING: u8 = 0x07;
    pub(in crate::frame) const SNAPSHOT_PART: u8 = 0x08;
    pub(in crate::frame) const PAIR_OPEN: u8 = 0x09;
    pub(in crate::frame) const PAIR_JOIN: u8 = 0x0a;
    pub(in crate::frame) const PAIR_MSG: u8 = 0x0b;
    pub(in crate::frame) const PAIR_CLOSE: u8 = 0x0c;
    pub(in crate::frame) const BACKUP_GET: u8 = 0x0d;
    pub(in crate::frame) const BACKUP_BEGIN: u8 = 0x0e;
    pub(in crate::frame) const BACKUP_PUT: u8 = 0x0f;
    pub(in crate::frame) const BACKUP_DELETE: u8 = 0x10;
    pub(in crate::frame) const DELETE_ROOM: u8 = 0x11;
    pub(in crate::frame) const TICKET: u8 = 0x12;
    pub(in crate::frame) const LINK: u8 = 0x13;
    pub(in crate::frame) const DEVICE_GROUP: u8 = 0x14;
    pub(in crate::frame) const BACKUP_LINK: u8 = 0x15;
    pub(in crate::frame) const TAGGED_PUSH: u8 = 0x16;
    pub(in crate::frame) const TAGGED_SNAPSHOT_PART: u8 = 0x17;
    pub(in crate::frame) const FETCH: u8 = 0x18;
    pub(in crate::frame) const BLOB_PUT: u8 = 0x19;
    pub(in crate::frame) const BLOB_GET: u8 = 0x1a;
    pub(in crate::frame) const CHANNEL_OPEN: u8 = 0x1b;
    pub(in crate::frame) const CHANNEL_MSG: u8 = 0x1c;
    pub(in crate::frame) const CHANNEL_CLOSE: u8 = 0x1d;
    pub(in crate::frame) const SERVING: u8 = 0x1e;
    pub(in crate::frame) const CHALLENGE: u8 = 0x81;
    pub(in crate::frame) const WELCOME: u8 = 0x82;
    pub(in crate::frame) const RELAY_KEYRING: u8 = 0x83;
    pub(in crate::frame) const RECORD: u8 = 0x84;
    pub(in crate::frame) const ACK: u8 = 0x85;
    pub(in crate::frame) const PEER: u8 = 0x86;
    pub(in crate::frame) const RELAY_AWARENESS: u8 = 0x87;
    pub(in crate::frame) const REFUSED: u8 = 0x88;
    pub(in crate::frame) const PONG: u8 = 0x89;
    pub(in crate::frame) const PAIR_SLOT: u8 = 0x8a;
    pub(in crate::frame) const PAIR_JOINED: u8 = 0x8b;
    pub(in crate::frame) const RELAY_PAIR_MSG: u8 = 0x8c;
    pub(in crate::frame) const RELAY_PAIR_CLOSE: u8 = 0x8d;
    pub(in crate::frame) const BACKUP_RECORD: u8 = 0x8e;
    pub(in crate::frame) const BACKUP_DONE: u8 = 0x8f;
    pub(in crate::frame) const NACK: u8 = 0x90;
    pub(in crate::frame) const USAGE: u8 = 0x91;
    pub(in crate::frame) const LINK_DONE: u8 = 0x92;
    pub(in crate::frame) const GRACE: u8 = 0x93;
    pub(in crate::frame) const TAGGED_RECORD: u8 = 0x94;
    pub(in crate::frame) const BLOB: u8 = 0x95;
    pub(in crate::frame) const BLOB_STORED: u8 = 0x96;
    pub(in crate::frame) const CHANNEL_INCOMING: u8 = 0x97;
    pub(in crate::frame) const CHANNEL_DATA: u8 = 0x98;
    pub(in crate::frame) const CHANNEL_ENDED: u8 = 0x99;
    pub(in crate::frame) const OWNER: u8 = 0x9a;
}

impl RecordKind {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Update => 1,
            Self::Asset => 2,
            Self::Snapshot => 3,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Update),
            2 => Ok(Self::Asset),
            3 => Ok(Self::Snapshot),
            _ => Err(FrameError::Malformed),
        }
    }
}

/// The kind byte of the tagged frames (protocol 5): 0 update, 1 asset, 2 snapshot, as the
/// server's `log` kinds count; the older frames keep their own numbering.
pub(in crate::frame) fn tagged_kind(kind: RecordKind) -> u8 {
    match kind {
        RecordKind::Update => 0,
        RecordKind::Asset => 1,
        RecordKind::Snapshot => 2,
    }
}

/// A tagged frame's kind byte.
pub(in crate::frame) fn tagged_kind_from(byte: u8) -> Result<RecordKind, FrameError> {
    match byte {
        0 => Ok(RecordKind::Update),
        1 => Ok(RecordKind::Asset),
        2 => Ok(RecordKind::Snapshot),
        _ => Err(FrameError::Malformed),
    }
}

/// A flag byte: 0 or 1.
pub(in crate::frame) fn flag(byte: u8) -> Result<bool, FrameError> {
    match byte {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(FrameError::Malformed),
    }
}

/// A `count u16` field read from the wire, within `1..=max`.
pub(in crate::frame) fn count(value: u16, max: usize) -> Result<usize, FrameError> {
    let value = usize::from(value);
    if (1..=max).contains(&value) {
        Ok(value)
    } else {
        Err(FrameError::Malformed)
    }
}

impl RefusalReason {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Used => 1,
            Self::Expired => 2,
            Self::NotAMember => 3,
            Self::TooLarge => 4,
            Self::Protocol => 5,
            Self::Removed => 6,
            Self::Unknown => 7,
            Self::Locked => 8,
            Self::Busy => 9,
            Self::Forbidden => 10,
            Self::Rate => 11,
            Self::Deleted => 12,
            Self::LoginRequired => 13,
            Self::AccountDisabled => 14,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Used),
            2 => Ok(Self::Expired),
            3 => Ok(Self::NotAMember),
            4 => Ok(Self::TooLarge),
            5 => Ok(Self::Protocol),
            6 => Ok(Self::Removed),
            7 => Ok(Self::Unknown),
            8 => Ok(Self::Locked),
            9 => Ok(Self::Busy),
            10 => Ok(Self::Forbidden),
            11 => Ok(Self::Rate),
            12 => Ok(Self::Deleted),
            13 => Ok(Self::LoginRequired),
            14 => Ok(Self::AccountDisabled),
            _ => Err(FrameError::Malformed),
        }
    }
}

impl LinkKind {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Group => 1,
            Self::Room => 2,
            Self::Machine => 3,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Group),
            2 => Ok(Self::Room),
            3 => Ok(Self::Machine),
            _ => Err(FrameError::Malformed),
        }
    }

    /// The byte a `Link` signature covers: the wire tag.
    pub(crate) fn signed_byte(self) -> u8 {
        self.tag()
    }
}

impl LinkOutcome {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Done => 1,
            Self::LinkedRoom => 2,
            Self::LinkedAccount => 3,
            Self::Store => 4,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Done),
            2 => Ok(Self::LinkedRoom),
            3 => Ok(Self::LinkedAccount),
            4 => Ok(Self::Store),
            _ => Err(FrameError::Malformed),
        }
    }
}

impl NackReason {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Rate => 1,
            Self::Store => 2,
            Self::Full => 3,
            Self::Tagged => 4,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Rate),
            2 => Ok(Self::Store),
            3 => Ok(Self::Full),
            4 => Ok(Self::Tagged),
            _ => Err(FrameError::Malformed),
        }
    }
}

impl PairCloseReason {
    pub(in crate::frame) fn tag(self) -> u8 {
        match self {
            Self::Wrong => 1,
            Self::Cancelled => 2,
            Self::Locked => 3,
            Self::Done => 4,
            Self::Gone => 5,
        }
    }

    pub(in crate::frame) fn from_tag(tag: u8) -> Result<Self, FrameError> {
        match tag {
            1 => Ok(Self::Wrong),
            2 => Ok(Self::Cancelled),
            3 => Ok(Self::Locked),
            4 => Ok(Self::Done),
            5 => Ok(Self::Gone),
            _ => Err(FrameError::Malformed),
        }
    }
}

/// A slot number read from the wire: below 2^15.
pub(in crate::frame) fn slot(value: u16) -> Result<u16, FrameError> {
    if value < SLOT_COUNT {
        Ok(value)
    } else {
        Err(FrameError::Malformed)
    }
}

/// Reads fixed-width little-endian fields; every read past the end is `Malformed`.
pub(in crate::frame) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(in crate::frame) fn new(bytes: &'a [u8]) -> Result<Self, FrameError> {
        if bytes.len() > MAX_MESSAGE_LEN {
            return Err(FrameError::TooLarge);
        }
        Ok(Self { bytes })
    }

    pub(in crate::frame) fn array<const N: usize>(&mut self) -> Result<[u8; N], FrameError> {
        let (head, tail) = self
            .bytes
            .split_first_chunk::<N>()
            .ok_or(FrameError::Malformed)?;
        self.bytes = tail;
        Ok(*head)
    }

    pub(in crate::frame) fn u8(&mut self) -> Result<u8, FrameError> {
        Ok(self.array::<1>()?[0])
    }

    pub(in crate::frame) fn u16(&mut self) -> Result<u16, FrameError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(in crate::frame) fn u32(&mut self) -> Result<u32, FrameError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(in crate::frame) fn u64(&mut self) -> Result<u64, FrameError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    /// The trailing bytes field; an empty one is malformed (no frame carries empty bytes).
    pub(in crate::frame) fn rest_nonempty(&mut self) -> Result<Vec<u8>, FrameError> {
        if self.bytes.is_empty() {
            return Err(FrameError::Malformed);
        }
        let rest = self.bytes.to_vec();
        self.bytes = &[];
        Ok(rest)
    }

    /// The trailing bytes field, empty or not.
    pub(in crate::frame) fn rest(&mut self) -> Vec<u8> {
        let rest = self.bytes.to_vec();
        self.bytes = &[];
        rest
    }

    pub(in crate::frame) fn finish(self) -> Result<(), FrameError> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(FrameError::Malformed)
        }
    }
}
