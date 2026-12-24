//! The codec of the protocol 6 channel frames, both directions (yccg-cloud adrs.md §d.2.1).

use curvyo_crypto_core::MemberId;

use super::codec::{Reader, tag};
use super::{ChannelReason, ClientFrame, FrameError, RelayFrame};

/// The longest `Owner` name in bytes.
pub const OWNER_NAME_MAX: usize = 255;

fn reason(reader: &mut Reader<'_>) -> Result<ChannelReason, FrameError> {
    ChannelReason::from_byte(reader.u8()?).ok_or(FrameError::Malformed)
}

impl ClientFrame {
    /// `ChannelOpen`, `ChannelMsg`, `ChannelClose`, `Serving`.
    pub(in crate::frame) fn encode_channel(&self, out: &mut Vec<u8>) {
        match self {
            Self::ChannelOpen {
                channel,
                target,
                handshake,
            } => {
                out.push(tag::CHANNEL_OPEN);
                out.extend_from_slice(&channel.to_le_bytes());
                out.extend_from_slice(&target.0);
                out.extend_from_slice(handshake);
            }
            Self::ChannelMsg { channel, bytes } => {
                out.push(tag::CHANNEL_MSG);
                out.extend_from_slice(&channel.to_le_bytes());
                out.extend_from_slice(bytes);
            }
            Self::ChannelClose { channel, reason } => {
                out.push(tag::CHANNEL_CLOSE);
                out.extend_from_slice(&channel.to_le_bytes());
                out.push(reason.to_byte());
            }
            Self::Serving => out.push(tag::SERVING),
            _ => {}
        }
    }

    /// The body of a channel frame after its tag `t`. A body over
    /// [`CHANNEL_BODY_MAX`](super::CHANNEL_BODY_MAX) reads: the relay ends that channel
    /// `too-large`, not the connection.
    pub(in crate::frame) fn decode_channel(
        t: u8,
        reader: &mut Reader<'_>,
    ) -> Result<Self, FrameError> {
        Ok(match t {
            tag::CHANNEL_OPEN => Self::ChannelOpen {
                channel: reader.u32()?,
                target: MemberId(reader.array()?),
                handshake: reader.rest_nonempty()?,
            },
            tag::CHANNEL_MSG => Self::ChannelMsg {
                channel: reader.u32()?,
                bytes: reader.rest_nonempty()?,
            },
            tag::CHANNEL_CLOSE => Self::ChannelClose {
                channel: reader.u32()?,
                reason: reason(reader)?,
            },
            tag::SERVING => Self::Serving,
            _ => return Err(FrameError::Malformed),
        })
    }
}

impl RelayFrame {
    /// `ChannelIncoming`, `ChannelData`, `ChannelEnded`, `Owner`.
    pub(in crate::frame) fn encode_channel(&self, out: &mut Vec<u8>) {
        match self {
            Self::ChannelIncoming {
                channel,
                from,
                handshake,
            } => {
                out.push(tag::CHANNEL_INCOMING);
                out.extend_from_slice(&channel.to_le_bytes());
                out.extend_from_slice(&from.0);
                out.extend_from_slice(handshake);
            }
            Self::ChannelData { channel, bytes } => {
                out.push(tag::CHANNEL_DATA);
                out.extend_from_slice(&channel.to_le_bytes());
                out.extend_from_slice(bytes);
            }
            Self::ChannelEnded { channel, reason } => {
                out.push(tag::CHANNEL_ENDED);
                out.extend_from_slice(&channel.to_le_bytes());
                out.push(reason.to_byte());
            }
            Self::Owner { name } => {
                out.push(tag::OWNER);
                out.extend_from_slice(name.as_bytes());
            }
            _ => {}
        }
    }

    /// The body of a channel frame after its tag `t`.
    pub(in crate::frame) fn decode_channel(
        t: u8,
        reader: &mut Reader<'_>,
    ) -> Result<Self, FrameError> {
        Ok(match t {
            tag::CHANNEL_INCOMING => Self::ChannelIncoming {
                channel: reader.u32()?,
                from: MemberId(reader.array()?),
                handshake: reader.rest_nonempty()?,
            },
            tag::CHANNEL_DATA => Self::ChannelData {
                channel: reader.u32()?,
                bytes: reader.rest_nonempty()?,
            },
            tag::CHANNEL_ENDED => Self::ChannelEnded {
                channel: reader.u32()?,
                reason: reason(reader)?,
            },
            tag::OWNER => {
                let bytes = reader.rest();
                if bytes.len() > OWNER_NAME_MAX {
                    return Err(FrameError::Malformed);
                }
                Self::Owner {
                    name: String::from_utf8(bytes).map_err(|_| FrameError::Malformed)?,
                }
            }
            _ => return Err(FrameError::Malformed),
        })
    }
}
