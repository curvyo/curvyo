//! The codec of the frames a client sends to the relay.

use curvyo_crypto_core::{BackupId, MemberId};

use super::codec::{Reader, count, flag, slot, tag, tagged_kind, tagged_kind_from};
use super::{
    BLOB_GET_MAX, ClientFrame, FETCH_TAGS_MAX, FrameError, LinkKind, PairCloseReason, RecordKind,
    RoomId, StreamTag, TicketBytes,
};

impl ClientFrame {
    /// The message bytes.
    #[must_use]
    #[allow(clippy::too_many_lines)] // one arm per frame: a split would hide the wire layout
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Hello {
                protocol,
                room,
                since_seq,
                identity,
            } => {
                out.push(tag::HELLO);
                out.extend_from_slice(&protocol.to_le_bytes());
                out.extend_from_slice(&room.0);
                out.extend_from_slice(&since_seq.to_le_bytes());
                out.extend_from_slice(&identity.0);
            }
            Self::Proof { signature } => {
                out.push(tag::PROOF);
                out.extend_from_slice(signature);
            }
            Self::Keyring { entry } => {
                out.push(tag::KEYRING);
                out.extend_from_slice(entry);
            }
            Self::Push {
                client_id,
                kind,
                envelope,
            } => {
                out.push(tag::PUSH);
                out.extend_from_slice(&client_id.to_le_bytes());
                out.push(kind.tag());
                out.extend_from_slice(envelope);
            }
            Self::Snapshot {
                covers_seq,
                envelope,
            } => {
                out.push(tag::SNAPSHOT);
                out.extend_from_slice(&covers_seq.to_le_bytes());
                out.extend_from_slice(envelope);
            }
            Self::Awareness { envelope } => {
                out.push(tag::AWARENESS);
                out.extend_from_slice(envelope);
            }
            Self::Ping => out.push(tag::PING),
            Self::SnapshotPart {
                covers_seq,
                index,
                last,
                envelope,
            } => {
                out.push(tag::SNAPSHOT_PART);
                out.extend_from_slice(&covers_seq.to_le_bytes());
                out.extend_from_slice(&index.to_le_bytes());
                out.push(u8::from(*last));
                out.extend_from_slice(envelope);
            }
            Self::PairOpen => out.push(tag::PAIR_OPEN),
            Self::PairJoin { slot } => {
                out.push(tag::PAIR_JOIN);
                out.extend_from_slice(&slot.to_le_bytes());
            }
            Self::PairMsg { bytes } => {
                out.push(tag::PAIR_MSG);
                out.extend_from_slice(bytes);
            }
            Self::PairClose { reason } => {
                out.push(tag::PAIR_CLOSE);
                out.push(reason.tag());
            }
            Self::BackupGet { id } => {
                out.push(tag::BACKUP_GET);
                out.extend_from_slice(&id.0);
            }
            Self::BackupBegin { id } => {
                out.push(tag::BACKUP_BEGIN);
                out.extend_from_slice(&id.0);
            }
            Self::BackupPut {
                write_key,
                signature,
                record,
            } => {
                out.push(tag::BACKUP_PUT);
                out.extend_from_slice(&write_key.0);
                out.extend_from_slice(signature);
                out.extend_from_slice(record);
            }
            Self::BackupDelete { signature } => {
                out.push(tag::BACKUP_DELETE);
                out.extend_from_slice(signature);
            }
            Self::DeleteRoom { signature } => {
                out.push(tag::DELETE_ROOM);
                out.extend_from_slice(signature);
            }
            Self::Ticket { ticket } => {
                out.push(tag::TICKET);
                out.extend_from_slice(&ticket.0);
            }
            Self::DeviceGroup { room } => {
                out.push(tag::DEVICE_GROUP);
                out.extend_from_slice(&room.0);
            }
            Self::Link { kind, signature } => {
                out.push(tag::LINK);
                out.push(kind.tag());
                out.extend_from_slice(signature);
            }
            Self::BackupLink { signature } => {
                out.push(tag::BACKUP_LINK);
                out.extend_from_slice(signature);
            }
            Self::TaggedPush { .. }
            | Self::TaggedSnapshotPart { .. }
            | Self::Fetch { .. }
            | Self::BlobPut { .. }
            | Self::BlobGet { .. } => self.encode_tagged(&mut out),
            Self::ChannelOpen { .. }
            | Self::ChannelMsg { .. }
            | Self::ChannelClose { .. }
            | Self::Serving => self.encode_channel(&mut out),
        }
        out
    }

    /// The frames of protocol 5 (ADR 17n3 note 2026-12-22).
    fn encode_tagged(&self, out: &mut Vec<u8>) {
        match self {
            Self::TaggedPush {
                client_id,
                kind,
                tag: stream,
                envelope,
            } => {
                out.push(tag::TAGGED_PUSH);
                out.extend_from_slice(&client_id.to_le_bytes());
                out.push(tagged_kind(*kind));
                out.extend_from_slice(stream);
                out.extend_from_slice(envelope);
            }
            Self::TaggedSnapshotPart {
                tag: stream,
                covers_seq,
                index,
                last,
                envelope,
            } => {
                out.push(tag::TAGGED_SNAPSHOT_PART);
                out.extend_from_slice(stream);
                out.extend_from_slice(&covers_seq.to_le_bytes());
                out.extend_from_slice(&index.to_le_bytes());
                out.push(u8::from(*last));
                out.extend_from_slice(envelope);
            }
            Self::Fetch { streams } => {
                out.push(tag::FETCH);
                out.extend_from_slice(&wire_count(streams.len()).to_le_bytes());
                for (stream, since_seq) in streams {
                    out.extend_from_slice(stream);
                    out.extend_from_slice(&since_seq.to_le_bytes());
                }
            }
            Self::BlobPut {
                client_id,
                tag: stream,
                envelope,
            } => {
                out.push(tag::BLOB_PUT);
                out.extend_from_slice(&client_id.to_le_bytes());
                out.extend_from_slice(stream);
                out.extend_from_slice(envelope);
            }
            Self::BlobGet { tags } => {
                out.push(tag::BLOB_GET);
                out.extend_from_slice(&wire_count(tags.len()).to_le_bytes());
                for stream in tags {
                    out.extend_from_slice(stream);
                }
            }
            _ => {}
        }
    }

    /// Reads one message.
    ///
    /// # Errors
    /// `TooLarge` over [`super::MAX_MESSAGE_LEN`]; `Malformed` otherwise (a `Push` of kind snapshot
    /// among them).
    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        let mut reader = Reader::new(bytes)?;
        let frame = match reader.u8()? {
            tag::HELLO => Self::Hello {
                protocol: reader.u16()?,
                room: RoomId(reader.array()?),
                since_seq: reader.u64()?,
                identity: MemberId(reader.array()?),
            },
            tag::PROOF => Self::Proof {
                signature: reader.array()?,
            },
            tag::KEYRING => Self::Keyring {
                entry: reader.rest_nonempty()?,
            },
            tag::PUSH => {
                let client_id = reader.u64()?;
                let kind = RecordKind::from_tag(reader.u8()?)?;
                if kind == RecordKind::Snapshot {
                    return Err(FrameError::Malformed);
                }
                Self::Push {
                    client_id,
                    kind,
                    envelope: reader.rest_nonempty()?,
                }
            }
            tag::SNAPSHOT => Self::Snapshot {
                covers_seq: reader.u64()?,
                envelope: reader.rest_nonempty()?,
            },
            tag::AWARENESS => Self::Awareness {
                envelope: reader.rest_nonempty()?,
            },
            tag::PING => Self::Ping,
            tag::SNAPSHOT_PART => Self::SnapshotPart {
                covers_seq: reader.u64()?,
                index: reader.u32()?,
                last: match reader.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(FrameError::Malformed),
                },
                envelope: reader.rest_nonempty()?,
            },
            tag::PAIR_OPEN => Self::PairOpen,
            tag::PAIR_JOIN => Self::PairJoin {
                slot: slot(reader.u16()?)?,
            },
            tag::PAIR_MSG => Self::PairMsg {
                bytes: reader.rest_nonempty()?,
            },
            tag::PAIR_CLOSE => Self::PairClose {
                reason: PairCloseReason::from_tag(reader.u8()?)?,
            },
            tag::BACKUP_GET => Self::BackupGet {
                id: BackupId(reader.array()?),
            },
            tag::BACKUP_BEGIN => Self::BackupBegin {
                id: BackupId(reader.array()?),
            },
            tag::BACKUP_PUT => Self::BackupPut {
                write_key: MemberId(reader.array()?),
                signature: reader.array()?,
                record: reader.rest_nonempty()?,
            },
            tag::BACKUP_DELETE => Self::BackupDelete {
                signature: reader.array()?,
            },
            tag::DELETE_ROOM => Self::DeleteRoom {
                signature: reader.array()?,
            },
            tag::TICKET => Self::Ticket {
                ticket: TicketBytes(reader.array()?),
            },
            tag::DEVICE_GROUP => Self::DeviceGroup {
                room: RoomId(reader.array()?),
            },
            tag::LINK => Self::Link {
                kind: LinkKind::from_tag(reader.u8()?)?,
                signature: reader.array()?,
            },
            tag::BACKUP_LINK => Self::BackupLink {
                signature: reader.array()?,
            },
            t @ (tag::TAGGED_PUSH
            | tag::TAGGED_SNAPSHOT_PART
            | tag::FETCH
            | tag::BLOB_PUT
            | tag::BLOB_GET) => Self::decode_tagged(t, &mut reader)?,
            t @ (tag::CHANNEL_OPEN | tag::CHANNEL_MSG | tag::CHANNEL_CLOSE | tag::SERVING) => {
                Self::decode_channel(t, &mut reader)?
            }
            _ => return Err(FrameError::Malformed),
        };
        reader.finish()?;
        Ok(frame)
    }

    /// Reads the body of a frame of protocol 5 after its tag `t`.
    fn decode_tagged(t: u8, reader: &mut Reader<'_>) -> Result<Self, FrameError> {
        Ok(match t {
            tag::TAGGED_PUSH => {
                let client_id = reader.u64()?;
                let kind = tagged_kind_from(reader.u8()?)?;
                let stream: StreamTag = reader.array()?;
                // The zero tag is the untagged part, which `Push` carries.
                if kind == RecordKind::Snapshot || stream == StreamTag::default() {
                    return Err(FrameError::Malformed);
                }
                Self::TaggedPush {
                    client_id,
                    kind,
                    tag: stream,
                    envelope: reader.rest_nonempty()?,
                }
            }
            tag::TAGGED_SNAPSHOT_PART => Self::TaggedSnapshotPart {
                tag: reader.array()?,
                covers_seq: reader.u64()?,
                index: reader.u32()?,
                last: flag(reader.u8()?)?,
                envelope: reader.rest_nonempty()?,
            },
            tag::FETCH => {
                let n = count(reader.u16()?, FETCH_TAGS_MAX)?;
                let mut streams = Vec::with_capacity(n);
                for _ in 0..n {
                    streams.push((reader.array()?, reader.u64()?));
                }
                Self::Fetch { streams }
            }
            tag::BLOB_PUT => Self::BlobPut {
                client_id: reader.u64()?,
                tag: reader.array()?,
                envelope: reader.rest_nonempty()?,
            },
            tag::BLOB_GET => {
                let n = count(reader.u16()?, BLOB_GET_MAX)?;
                let mut tags = Vec::with_capacity(n);
                for _ in 0..n {
                    tags.push(reader.array()?);
                }
                Self::BlobGet { tags }
            }
            _ => return Err(FrameError::Malformed),
        })
    }
}

/// A list's length as its `count u16` field; the senders keep it within the frame's maximum.
fn wire_count(len: usize) -> u16 {
    u16::try_from(len).unwrap_or(u16::MAX)
}
