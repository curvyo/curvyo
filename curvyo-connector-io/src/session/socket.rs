//! What a session reads its frames from and writes them to: a LAN client's TLS WebSocket or a
//! channel through the cloud, whose Noise state the cloud link holds (`specs/yccg-cloud` adrs.md
//! §d.2.5: two variants, no trait).

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};

use curvyo_connector_core::MachineId;
use rustls::{ServerConnection, StreamOwned};
use tungstenite::WebSocket;

use super::POLL;
use crate::poll_stream::PollStream;

/// A LAN client's WebSocket over TLS.
pub(super) type TlsSocket = WebSocket<StreamOwned<ServerConnection, PollStream>>;

/// The two queues between a channel's session and the cloud link: whole frames in, whole frames
/// out.
pub(crate) struct ChannelPipe {
    /// Frames from the app, in order.
    pub incoming: Receiver<String>,
    /// Frames for the app.
    pub outgoing: SyncSender<String>,
}

/// One session's transport, and the machine its frames name (ADR r7rs).
pub(crate) struct Socket {
    transport: Transport,
    /// The machine whose events this session sends.
    pub(super) machine: Option<MachineId>,
    /// The machine of the request being answered, which its `Error` names.
    pub(super) request: Option<MachineId>,
}

/// The two ways a session reaches its client.
enum Transport {
    /// A LAN client.
    Tls(Box<TlsSocket>),
    /// A channel through the cloud.
    Channel(ChannelPipe),
}

fn closed() -> tungstenite::Error {
    tungstenite::Error::ConnectionClosed
}

impl Socket {
    fn over(transport: Transport) -> Self {
        Self {
            transport,
            machine: None,
            request: None,
        }
    }

    /// A LAN client.
    pub(super) fn tls(socket: TlsSocket) -> Self {
        Self::over(Transport::Tls(Box::new(socket)))
    }

    /// A channel through the cloud.
    pub(super) fn channel(pipe: ChannelPipe) -> Self {
        Self::over(Transport::Channel(pipe))
    }

    /// The next frame; an idle read is `Io(WouldBlock)` after the poll time, as on a socket with
    /// a read timeout.
    pub(super) fn read(&mut self) -> Result<tungstenite::Message, tungstenite::Error> {
        match &mut self.transport {
            Transport::Tls(socket) => socket.read(),
            Transport::Channel(pipe) => match pipe.incoming.recv_timeout(POLL) {
                Ok(text) => Ok(tungstenite::Message::text(text)),
                Err(RecvTimeoutError::Timeout) => Err(tungstenite::Error::Io(
                    std::io::ErrorKind::WouldBlock.into(),
                )),
                Err(RecvTimeoutError::Disconnected) => Err(closed()),
            },
        }
    }

    /// Sends one frame; a channel takes text frames only.
    pub(super) fn send(&mut self, message: tungstenite::Message) -> Result<(), tungstenite::Error> {
        match &mut self.transport {
            Transport::Tls(socket) => socket.send(message),
            Transport::Channel(pipe) => match message {
                tungstenite::Message::Text(text) => pipe
                    .outgoing
                    .send(text.as_str().to_owned())
                    .map_err(|_| closed()),
                _ => Ok(()),
            },
        }
    }

    /// Closes the WebSocket; a channel closes when its session drops the pipe.
    pub(super) fn close(&mut self) -> Result<(), tungstenite::Error> {
        match &mut self.transport {
            Transport::Tls(socket) => socket.close(None),
            Transport::Channel(_) => Ok(()),
        }
    }

    /// Writes what the WebSocket buffered.
    pub(super) fn flush(&mut self) -> Result<(), tungstenite::Error> {
        match &mut self.transport {
            Transport::Tls(socket) => socket.flush(),
            Transport::Channel(_) => Ok(()),
        }
    }
}
