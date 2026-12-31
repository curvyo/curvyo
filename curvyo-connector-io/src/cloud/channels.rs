//! The channel table of the cloud link (`specs/yccg-cloud` adrs.md §d.2.5): one session thread
//! per authenticated channel behind a [`ChannelPipe`], the frames handed on in order at the
//! session's pace, and Stop and Pause straight to the connector (criterion 88); any other priority
//! record ends the channel.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Message, Peer, Role, admit, resolve_machine};
use curvyo_crypto_core::Identity;
use curvyo_crypto_core::keyring::Role as KeyringRole;

use crate::connector::Connector;
use crate::frames::{self, Frame, Named};
use crate::session::named_by;
use crate::session::{ChannelPipe, CloudPeer, serve_channel};

/// Frames queued for one channel's session before the link holds them back.
const SESSION_QUEUE: usize = 16;
/// Frames the link holds back for one session that does not keep up: past this the channel ends
/// (the channel layer's pace of 50 a second keeps an honest app far below it).
pub const SESSION_BACKLOG: usize = 1_024;

struct Open {
    to_session: SyncSender<String>,
    from_session: Receiver<String>,
    backlog: VecDeque<String>,
    cloud: CloudPeer,
    thread: Option<JoinHandle<()>>,
}

/// The sessions of one connection to the machine room.
pub(super) struct Channels {
    connector: Arc<Connector>,
    shutdown: Arc<AtomicBool>,
    open: BTreeMap<u32, Open>,
}

/// The connector role of a machine room role: an admin is an owner (ADR 0070 decision 2).
fn connector_role(role: KeyringRole) -> Role {
    match role {
        KeyringRole::Admin => Role::Owner,
        KeyringRole::Member => Role::Member,
    }
}

impl Channels {
    pub(super) fn new(connector: Arc<Connector>, shutdown: Arc<AtomicBool>) -> Self {
        Self {
            connector,
            shutdown,
            open: BTreeMap::new(),
        }
    }

    /// A channel is authenticated: its session starts on its own thread.
    pub(super) fn open(&mut self, channel: u32, identity: Identity, role: KeyringRole) {
        let (to_session, incoming) = sync_channel(SESSION_QUEUE);
        let (outgoing, from_session) = sync_channel(SESSION_QUEUE);
        let fingerprint = identity.fingerprint();
        let cloud = CloudPeer {
            member: crate::hex::encode(&identity.member.0),
            group: fingerprint.split(' ').next().unwrap_or_default().to_owned(),
            role: connector_role(role),
            named: Arc::new(Mutex::new(None)),
        };
        let pipe = ChannelPipe { incoming, outgoing };
        let (connector, shutdown, peer) = (
            Arc::clone(&self.connector),
            Arc::clone(&self.shutdown),
            cloud.clone(),
        );
        let thread = std::thread::Builder::new()
            .name(format!("cloud-channel-{channel}"))
            .spawn(move || serve_channel(pipe, peer, connector, &shutdown))
            .ok();
        self.open.insert(
            channel,
            Open {
                to_session,
                from_session,
                backlog: VecDeque::new(),
                cloud,
                thread,
            },
        );
    }

    /// A frame for `channel`'s session; `false` when the session fell too far behind.
    pub(super) fn frame(&mut self, channel: u32, text: String) -> bool {
        let Some(open) = self.open.get_mut(&channel) else {
            return true;
        };
        open.backlog.push_back(text);
        Self::hand_on(open);
        open.backlog.len() <= SESSION_BACKLOG
    }

    fn hand_on(open: &mut Open) {
        while let Some(text) = open.backlog.pop_front() {
            match open.to_session.try_send(text) {
                Ok(()) => {}
                Err(TrySendError::Full(text)) => {
                    open.backlog.push_front(text);
                    return;
                }
                Err(TrySendError::Disconnected(_)) => {
                    open.backlog.clear();
                    return;
                }
            }
        }
    }

    /// A priority frame: `Stop` or `Pause` goes to the connector at once, before every frame the
    /// session has not read (criterion 88), and the direct answers for the app come back;
    /// anything else is `None`: the channel ends `protocol` (adrs.md §d.2.3, security document
    /// E11). The job is never touched by it.
    pub(super) fn priority(&mut self, channel: u32, text: &str) -> Option<Vec<String>> {
        let Some(open) = self.open.get(&channel) else {
            return Some(Vec::new());
        };
        let Ok(Named {
            machine: named,
            frame: Frame::Core(message @ (Message::Stop | Message::Pause)),
        }) = frames::decode_named(text)
        else {
            return None;
        };
        let peer = open.cloud.peer();
        let now = Instant::now();
        // The machine its session would mean: a Stop never reaches another one.
        let machine = resolve_machine(named, &self.connector.machine_ids(Some(&peer)));
        let admitted = admit(self.connector.access_mode(now), Some(peer.role), &message);
        let hub = admitted
            .and(machine)
            .and_then(|id| self.connector.hub(id).ok_or(ErrorCode::UnknownMachine));
        let answers = match hub {
            Err(code) => vec![curvyo_connector_core::refusal(code)],
            Ok(hub) => hub.handle_message(message, &peer, now),
        };
        let request = named.or(machine.ok());
        Some(
            answers
                .into_iter()
                .filter_map(|m| {
                    let id = named_by(&m, machine.ok(), request);
                    frames::encode_named(&Frame::Core(m), id).ok()
                })
                .collect(),
        )
    }

    /// The channel ended at the relay or the connector: its session ends as a LAN socket's.
    pub(super) fn ended(&mut self, channel: u32) {
        if let Some(open) = self.open.remove(&channel) {
            // Both queues go first, so a session blocked on a full queue ends too.
            drop(open.to_session);
            drop(open.from_session);
            if let Some(thread) = open.thread {
                let _ = thread.join();
            }
        }
    }

    /// Frames the sessions wrote, in order per channel, and the channels whose session ended.
    pub(super) fn outgoing(&mut self) -> (Vec<(u32, String)>, Vec<u32>) {
        let mut frames = Vec::new();
        let mut gone = Vec::new();
        for (channel, open) in &mut self.open {
            Self::hand_on(open);
            loop {
                match open.from_session.try_recv() {
                    Ok(text) => frames.push((*channel, text)),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        gone.push(*channel);
                        break;
                    }
                }
            }
        }
        for channel in &gone {
            self.ended(*channel);
        }
        (frames, gone)
    }

    /// The link is lost: every session ends.
    pub(super) fn end_all(&mut self) {
        let channels: Vec<u32> = self.open.keys().copied().collect();
        for channel in channels {
            self.ended(channel);
        }
    }
}

impl CloudPeer {
    /// The peer as its session named it, or by its fingerprint before its `Hello`.
    fn peer(&self) -> Peer {
        self.named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| Peer::cloud(self.name(None), self.role, self.member.clone()))
    }
}
