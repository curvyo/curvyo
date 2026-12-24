//! The relay's handling of the protocol 6 channel frames of an admitted connection (yccg-cloud
//! adrs.md §d.2.1): the frames reach [`Channels`](super::channels::Channels) with the target
//! resolved in the room, and `Serving` marks the room in memory.

use curvyo_crypto_core::MemberId;

use super::channels::Open;
use super::{Relay, RelayOutput, Stage};
use crate::frame::{ClientFrame, ConnectionId, PROTOCOL_MACHINE, RefusalReason, RoomId};
use crate::time::Millis;

impl Relay {
    /// The verdict on a channel frame, `None` for any other frame. A connection below protocol
    /// 6 that sends one is refused `protocol`, as one below 5 that sends a tagged frame.
    pub(super) fn channel_frame(
        &mut self,
        room: RoomId,
        frame: &mut ClientFrame,
        connection: ConnectionId,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) -> Option<Result<Option<Stage>, RefusalReason>> {
        let is_channel = matches!(
            frame,
            ClientFrame::ChannelOpen { .. }
                | ClientFrame::ChannelMsg { .. }
                | ClientFrame::ChannelClose { .. }
                | ClientFrame::Serving
        );
        if !is_channel {
            return None;
        }
        if self.protocol_of(connection) < PROTOCOL_MACHINE {
            return Some(Err(RefusalReason::Protocol));
        }
        match frame {
            ClientFrame::Serving => {
                // Once per connection: a second one is malformed.
                if self.serving.insert(connection, now).is_some() {
                    return Some(Err(RefusalReason::Protocol));
                }
                self.access.serving_rooms.insert(room);
            }
            ClientFrame::ChannelOpen {
                channel,
                target,
                handshake,
            } => {
                let Some(from_member) = self.rooms.get(&room).and_then(|l| l.member_of(connection))
                else {
                    return Some(Err(RefusalReason::Protocol));
                };
                let open = Open {
                    from: connection,
                    from_member,
                    channel: *channel,
                    target: self.channel_target(room, target),
                    handshake: std::mem::take(handshake),
                };
                self.channels.open(open, now, out);
            }
            ClientFrame::ChannelMsg { channel, bytes } => {
                self.channels
                    .message(connection, *channel, std::mem::take(bytes), now, out);
            }
            ClientFrame::ChannelClose { channel, .. } => {
                self.channels.close(connection, *channel, out);
            }
            _ => {}
        }
        Some(Ok(None))
    }

    /// The newest admitted protocol 6 connection of `member` in `room`.
    fn channel_target(&self, room: RoomId, member: &MemberId) -> Option<ConnectionId> {
        let log = self.rooms.get(&room)?;
        log.online
            .iter()
            .filter(|(c, m)| *m == member && self.protocol_of(**c) >= PROTOCOL_MACHINE)
            .map(|(c, _)| *c)
            .max()
    }

    /// Ends the channels of connections the relay forgot, telling the other sides `gone`.
    pub(super) fn flush_channels(&mut self, out: &mut Vec<RelayOutput>) {
        for connection in std::mem::take(&mut self.channel_gone) {
            self.channels.connection_ended(connection, out);
        }
    }

    /// The server could not queue a `ChannelData` for `connection` on `channel` (its outbox is
    /// full): that channel ends `rate` at both sides, the connection stays.
    pub fn channel_overflow(&mut self, connection: ConnectionId, channel: u32) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        self.channels.overflow(connection, channel, &mut out);
        out
    }

    /// How many connector channels are open (the gauge `curvyo_connections{kind="channel"}`).
    #[must_use]
    pub fn open_channels(&self) -> usize {
        self.channels.open_count()
    }
}
