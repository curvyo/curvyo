//! Raw relay connections by hand, for the cases that need to say exactly what the first frame is:
//! a ticket, a named device group, and what a room's genesis lists (several admins make a room
//! two accounts' devices share).

#![allow(dead_code)]

use std::time::Duration;

use curvyo_account_core::{AccountId, Secret};
use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EpochKey, IdentityKeys, wrap_epoch_key};
use curvyo_sync_core::{
    ClientFrame, LinkKind, PROTOCOL_VERSION, RefusalReason, RelayFrame, RoomId, TicketBytes,
};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::oidc_cloud::Browser;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

/// The genesis of `room`: every identity of `admins` is an admin and holds epoch 0.
pub fn genesis(admins: &[&IdentityKeys], room: RoomId) -> Vec<u8> {
    let identities: Vec<_> = admins.iter().map(|k| k.identity()).collect();
    let wraps = identities
        .iter()
        .map(|me| RecipientWrap {
            member: me.member,
            wrap: wrap_epoch_key(&key(), 0, room.document_id(), me, [7; 32]).unwrap(),
        })
        .collect();
    Entry::sign(
        Vec::new(),
        admins[0],
        Payload::Genesis {
            document_id: room.document_id(),
            admins: identities,
            epoch0_wraps: wraps,
        },
    )
    .unwrap()
    .encode()
    .unwrap()
}

/// One raw connection.
pub struct Raw {
    socket: Socket,
    nonce: [u8; 32],
    early: Option<RelayFrame>,
}

impl Raw {
    /// Connects, sends `first` (a ticket or a named group) and the `Hello` of `who` for `room`,
    /// and answers the challenge.
    pub async fn open(
        url: &str,
        first: Option<ClientFrame>,
        who: &IdentityKeys,
        room: RoomId,
    ) -> Self {
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut raw = Self {
            socket,
            nonce: [0; 32],
            early: None,
        };
        if let Some(first) = first {
            raw.send(&first).await;
        }
        raw.send(&ClientFrame::Hello {
            protocol: PROTOCOL_VERSION,
            room,
            since_seq: 0,
            identity: who.identity().member,
        })
        .await;
        match raw.next().await {
            Some(RelayFrame::Challenge { nonce }) => {
                raw.nonce = nonce;
                let mut message = b"curvyo-relay-v1".to_vec();
                message.extend_from_slice(&room.0);
                message.extend_from_slice(&nonce);
                raw.send(&ClientFrame::Proof {
                    signature: who.sign(&message),
                })
                .await;
            }
            other => raw.early = other,
        }
        raw
    }

    /// As [`Raw::open`], and creates the room with a genesis that lists `who` and `others`.
    pub async fn create(
        url: &str,
        first: Option<ClientFrame>,
        who: &IdentityKeys,
        others: &[&IdentityKeys],
        room: RoomId,
    ) -> Self {
        let mut raw = Self::open(url, first, who, room).await;
        let mut admins = vec![who];
        admins.extend(others);
        raw.send(&ClientFrame::Keyring {
            entry: genesis(&admins, room),
        })
        .await;
        raw
    }

    pub async fn send(&mut self, frame: &ClientFrame) {
        let _ = self
            .socket
            .send(Message::Binary(frame.encode().into()))
            .await;
    }

    /// The next frame; `None` when the connection closed.
    pub async fn next(&mut self) -> Option<RelayFrame> {
        if let Some(frame) = self.early.take() {
            return Some(frame);
        }
        loop {
            let message = tokio::time::timeout(Duration::from_secs(10), self.socket.next())
                .await
                .expect("a frame within 10 s")?;
            match message {
                Ok(Message::Binary(bytes)) => return Some(RelayFrame::decode(&bytes).unwrap()),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    /// Frames until `want` holds; `None` when the connection closed first.
    pub async fn until(&mut self, want: impl Fn(&RelayFrame) -> bool) -> Option<RelayFrame> {
        while let Some(frame) = self.next().await {
            if want(&frame) {
                return Some(frame);
            }
        }
        None
    }

    /// Whether the room is entered: a `Welcome` before anything refuses.
    pub async fn admitted(&mut self) -> bool {
        matches!(
            self.until(|f| matches!(f, RelayFrame::Welcome { .. } | RelayFrame::Refused { .. }))
                .await,
            Some(RelayFrame::Welcome { .. })
        )
    }

    /// The reason the connection is refused with; `None` when it was admitted or closed silently.
    pub async fn refusal(&mut self) -> Option<RefusalReason> {
        match self
            .until(|f| matches!(f, RelayFrame::Welcome { .. } | RelayFrame::Refused { .. }))
            .await
        {
            Some(RelayFrame::Refused { reason }) => Some(reason),
            _ => None,
        }
    }

    /// What ends this connection: the reason of a `Refused` that arrives, `None` for a plain close.
    pub async fn ends_with(&mut self) -> Option<RefusalReason> {
        match self
            .until(|f| matches!(f, RelayFrame::Refused { .. }))
            .await
        {
            Some(RelayFrame::Refused { reason }) => Some(reason),
            _ => None,
        }
    }

    /// `Link` of `room` as `kind` for `account`, signed over this connection's nonce.
    pub async fn link(
        &mut self,
        who: &IdentityKeys,
        room: RoomId,
        account: [u8; 16],
        kind: LinkKind,
    ) {
        let mut message = b"curvyo-link-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&account);
        message.push(match kind {
            LinkKind::Group => 1,
            LinkKind::Room => 2,
            LinkKind::Machine => 3,
        });
        message.extend_from_slice(&self.nonce);
        let signature = who.sign(&message);
        self.send(&ClientFrame::Link { kind, signature }).await;
    }

    /// `DeleteRoom` of `room`, signed over this connection's nonce.
    pub async fn delete(&mut self, who: &IdentityKeys, room: RoomId) {
        let mut message = b"curvyo-delete-room-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&self.nonce);
        let signature = who.sign(&message);
        self.send(&ClientFrame::DeleteRoom { signature }).await;
    }

    /// Whether a `Ping` is answered: the connection is open and the frames before it handled.
    pub async fn alive(&mut self) -> bool {
        self.send(&ClientFrame::Ping).await;
        self.until(|f| matches!(f, RelayFrame::Pong))
            .await
            .is_some()
    }
}

/// A ticket frame and its account for a signed-in browser.
pub async fn ticket(browser: &mut Browser) -> (ClientFrame, [u8; 16]) {
    let reply = browser.post("/api/ticket", "{}").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let body = reply.json();
    let ticket = Secret::from_text(body["ticket"].as_str().unwrap())
        .unwrap()
        .0;
    let account = AccountId::parse(body["account"].as_str().unwrap())
        .unwrap()
        .0;
    (
        ClientFrame::Ticket {
            ticket: TicketBytes(ticket),
        },
        account,
    )
}
