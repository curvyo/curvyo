//! The codec of the frames the relay sends to a client.

use curvyo_crypto_core::MemberId;

use super::codec::{Reader, flag, slot, tag, tagged_kind, tagged_kind_from};
use super::{
    ConnectionId, FrameError, LinkOutcome, NackReason, PairCloseReason, RecordKind, RefusalReason,
    RelayFrame,
};

impl RelayFrame {
    /// The message bytes.
    #[must_use]
    #[allow(clippy::too_many_lines)] // one arm per frame: a split would hide the wire layout
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Challenge { nonce } => {
                out.push(tag::CHALLENGE);
                out.extend_from_slice(nonce);
            }
            Self::Welcome {
                head_seq,
                snapshot_seq,
                connection,
            } => {
                out.push(tag::WELCOME);
                out.extend_from_slice(&head_seq.to_le_bytes());
                out.extend_from_slice(&snapshot_seq.to_le_bytes());
                out.extend_from_slice(&connection.0.to_le_bytes());
            }
            Self::Keyring { entry } => {
                out.push(tag::RELAY_KEYRING);
                out.extend_from_slice(entry);
            }
            Self::Record {
                seq,
                kind,
                envelope,
            } => {
                out.push(tag::RECORD);
                out.extend_from_slice(&seq.to_le_bytes());
                out.push(kind.tag());
                out.extend_from_slice(envelope);
            }
            Self::Ack { client_id, seq } => {
                out.push(tag::ACK);
                out.extend_from_slice(&client_id.to_le_bytes());
                out.extend_from_slice(&seq.to_le_bytes());
            }
            Self::Peer {
                connection,
                identity,
            } => {
                out.push(tag::PEER);
                out.extend_from_slice(&connection.0.to_le_bytes());
                match identity {
                    Some(member) => {
                        out.push(1);
                        out.extend_from_slice(&member.0);
                    }
                    None => out.push(0),
                }
            }
            Self::Awareness {
                connection,
                envelope,
            } => {
                out.push(tag::RELAY_AWARENESS);
                out.extend_from_slice(&connection.0.to_le_bytes());
                out.extend_from_slice(envelope);
            }
            Self::Refused { reason } => {
                out.push(tag::REFUSED);
                out.push(reason.tag());
            }
            Self::Pong => out.push(tag::PONG),
            Self::PairSlot { slot, expires_in_s } => {
                out.push(tag::PAIR_SLOT);
                out.extend_from_slice(&slot.to_le_bytes());
                out.extend_from_slice(&expires_in_s.to_le_bytes());
            }
            Self::PairJoined { sid } => {
                out.push(tag::PAIR_JOINED);
                out.extend_from_slice(sid);
            }
            Self::PairMsg { bytes } => {
                out.push(tag::RELAY_PAIR_MSG);
                out.extend_from_slice(bytes);
            }
            Self::PairClose { reason } => {
                out.push(tag::RELAY_PAIR_CLOSE);
                out.push(reason.tag());
            }
            Self::BackupRecord { record } => {
                out.push(tag::BACKUP_RECORD);
                out.extend_from_slice(record);
            }
            Self::BackupDone => out.push(tag::BACKUP_DONE),
            Self::Nack { client_id, reason } => {
                out.push(tag::NACK);
                out.extend_from_slice(&client_id.to_le_bytes());
                out.push(reason.tag());
            }
            Self::Usage { used, quota } => {
                out.push(tag::USAGE);
                out.extend_from_slice(&used.to_le_bytes());
                out.extend_from_slice(&quota.to_le_bytes());
            }
            Self::LinkDone { outcome } => {
                out.push(tag::LINK_DONE);
                out.push(outcome.tag());
            }
            Self::Grace { end } => {
                out.push(tag::GRACE);
                out.extend_from_slice(&end.to_le_bytes());
            }
            Self::TaggedRecord {
                tag: stream,
                seq,
                kind,
                envelope,
            } => {
                out.push(tag::TAGGED_RECORD);
                out.extend_from_slice(stream);
                out.extend_from_slice(&seq.to_le_bytes());
                out.push(tagged_kind(*kind));
                out.extend_from_slice(envelope);
            }
            Self::Blob {
                tag: stream,
                envelope,
            } => {
                out.push(tag::BLOB);
                out.extend_from_slice(stream);
                out.push(u8::from(envelope.is_some()));
                if let Some(envelope) = envelope {
                    out.extend_from_slice(envelope);
                }
            }
            Self::BlobStored { client_id } => {
                out.push(tag::BLOB_STORED);
                out.extend_from_slice(&client_id.to_le_bytes());
            }
            Self::ChannelIncoming { .. }
            | Self::ChannelData { .. }
            | Self::ChannelEnded { .. }
            | Self::Owner { .. } => self.encode_channel(&mut out),
        }
        out
    }

    /// Reads one message.
    ///
    /// # Errors
    /// `TooLarge` over [`super::MAX_MESSAGE_LEN`]; `Malformed` otherwise.
    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        let mut reader = Reader::new(bytes)?;
        let frame = match reader.u8()? {
            tag::CHALLENGE => Self::Challenge {
                nonce: reader.array()?,
            },
            tag::WELCOME => Self::Welcome {
                head_seq: reader.u64()?,
                snapshot_seq: reader.u64()?,
                connection: ConnectionId(reader.u64()?),
            },
            tag::RELAY_KEYRING => Self::Keyring {
                entry: reader.rest_nonempty()?,
            },
            tag::RECORD => Self::Record {
                seq: reader.u64()?,
                kind: RecordKind::from_tag(reader.u8()?)?,
                envelope: reader.rest_nonempty()?,
            },
            tag::ACK => Self::Ack {
                client_id: reader.u64()?,
                seq: reader.u64()?,
            },
            tag::PEER => {
                let connection = ConnectionId(reader.u64()?);
                let identity = match reader.u8()? {
                    0 => None,
                    1 => Some(MemberId(reader.array()?)),
                    _ => return Err(FrameError::Malformed),
                };
                Self::Peer {
                    connection,
                    identity,
                }
            }
            tag::RELAY_AWARENESS => Self::Awareness {
                connection: ConnectionId(reader.u64()?),
                envelope: reader.rest_nonempty()?,
            },
            tag::REFUSED => Self::Refused {
                reason: RefusalReason::from_tag(reader.u8()?)?,
            },
            tag::PONG => Self::Pong,
            tag::PAIR_SLOT => Self::PairSlot {
                slot: slot(reader.u16()?)?,
                expires_in_s: reader.u32()?,
            },
            tag::PAIR_JOINED => Self::PairJoined {
                sid: reader.array()?,
            },
            tag::RELAY_PAIR_MSG => Self::PairMsg {
                bytes: reader.rest_nonempty()?,
            },
            tag::RELAY_PAIR_CLOSE => Self::PairClose {
                reason: PairCloseReason::from_tag(reader.u8()?)?,
            },
            tag::BACKUP_RECORD => Self::BackupRecord {
                record: reader.rest_nonempty()?,
            },
            tag::BACKUP_DONE => Self::BackupDone,
            tag::NACK => Self::Nack {
                client_id: reader.u64()?,
                reason: NackReason::from_tag(reader.u8()?)?,
            },
            tag::USAGE => Self::Usage {
                used: reader.u64()?,
                quota: reader.u64()?,
            },
            tag::LINK_DONE => Self::LinkDone {
                outcome: LinkOutcome::from_tag(reader.u8()?)?,
            },
            tag::GRACE => Self::Grace { end: reader.u64()? },
            tag::TAGGED_RECORD => Self::TaggedRecord {
                tag: reader.array()?,
                seq: reader.u64()?,
                kind: tagged_kind_from(reader.u8()?)?,
                envelope: reader.rest_nonempty()?,
            },
            tag::BLOB => {
                let stream = reader.array()?;
                let envelope = if flag(reader.u8()?)? {
                    Some(reader.rest_nonempty()?)
                } else {
                    None
                };
                Self::Blob {
                    tag: stream,
                    envelope,
                }
            }
            tag::BLOB_STORED => Self::BlobStored {
                client_id: reader.u64()?,
            },
            t @ (tag::CHANNEL_INCOMING | tag::CHANNEL_DATA | tag::CHANNEL_ENDED | tag::OWNER) => {
                Self::decode_channel(t, &mut reader)?
            }
            _ => return Err(FrameError::Malformed),
        };
        reader.finish()?;
        Ok(frame)
    }
}
