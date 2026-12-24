//! Plan tasks B2.1 to B2.4 (b2a), criteria 21, 29, 30, 34, 41, over real sockets and a real data
//! directory: a cloud that requires a login. A signed-in browser's ticket creates a room and links
//! it as the account's device group; a device that names the linked group is admitted with no
//! ticket, also after the grace, and creates rooms; an unlinked one is refused; disable closes
//! every connection of the account within a second; a restart keeps the links and the gate.

#![cfg(unix)]
// One scenario told in order, as the criteria read: one long test on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::time::{Duration, Instant};

use curvyo_account_core::links_file::{self, LinkKind as FileKind};
use curvyo_account_core::{AccountId, InstanceSettings, Login, Secret, UnixTime};
use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{BackupId, EpochKey, IdentityKeys, wrap_epoch_key};
use curvyo_sync_core::{
    ClientFrame, LinkKind, LinkOutcome, PROTOCOL_VERSION, RefusalReason, RelayFrame, RoomId,
    TicketBytes,
};
use curvyo_sync_server::room_hex;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use support::admin_cli::{command, json as admin_json};
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry as Provider_, JSON};
use support::oidc_provider::Provider;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"subject-1\"\n";
/// The account's device group room, its own rooms and a room that existed before login was
/// required.
const GROUP: RoomId = RoomId([0x61; 16]);
const OWN: RoomId = RoomId([0x62; 16]);
const OLD: RoomId = RoomId([0x63; 16]);
const NEW: RoomId = RoomId([0x64; 16]);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

fn genesis(admin: &IdentityKeys, room: RoomId) -> Vec<u8> {
    let me = admin.identity();
    Entry::sign(
        Vec::new(),
        admin,
        Payload::Genesis {
            document_id: room.document_id(),
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key(), 0, room.document_id(), &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
    .encode()
    .unwrap()
}

/// One raw connection: what it sends first (a ticket or a group), the handshake by hand.
struct Raw {
    socket: Socket,
    nonce: [u8; 32],
    early: Option<RelayFrame>,
}

impl Raw {
    async fn open(
        url: &str,
        first: Option<ClientFrame>,
        who: &IdentityKeys,
        room: RoomId,
        protocol: u16,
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
            protocol,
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

    /// A connection of `who` for `room` that creates it with its genesis.
    async fn create(
        url: &str,
        first: Option<ClientFrame>,
        who: &IdentityKeys,
        room: RoomId,
    ) -> Self {
        let mut raw = Self::open(url, first, who, room, PROTOCOL_VERSION).await;
        raw.send(&ClientFrame::Keyring {
            entry: genesis(who, room),
        })
        .await;
        raw
    }

    async fn send(&mut self, frame: &ClientFrame) {
        let _ = self
            .socket
            .send(Message::Binary(frame.encode().into()))
            .await;
    }

    async fn next(&mut self) -> Option<RelayFrame> {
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
    async fn until(&mut self, want: impl Fn(&RelayFrame) -> bool) -> Option<RelayFrame> {
        while let Some(frame) = self.next().await {
            if want(&frame) {
                return Some(frame);
            }
        }
        None
    }

    /// Whether the room is entered: a `Welcome` before anything refuses.
    async fn admitted(&mut self) -> bool {
        let first = self
            .until(|f| matches!(f, RelayFrame::Welcome { .. } | RelayFrame::Refused { .. }))
            .await;
        if !matches!(first, Some(RelayFrame::Welcome { .. })) {
            eprintln!("not admitted: {first:?}");
        }
        matches!(first, Some(RelayFrame::Welcome { .. }))
    }

    /// The reason the connection is refused with, `None` when it was admitted or closed silently.
    async fn refusal(&mut self) -> Option<RefusalReason> {
        match self
            .until(|f| matches!(f, RelayFrame::Welcome { .. } | RelayFrame::Refused { .. }))
            .await
        {
            Some(RelayFrame::Refused { reason }) => Some(reason),
            _ => None,
        }
    }

    /// `Link` of the room as `kind` for `account`, signed over this connection's nonce.
    async fn link(&mut self, who: &IdentityKeys, room: RoomId, account: [u8; 16], kind: LinkKind) {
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

    /// Whether a `Ping` is answered: the connection is open and the frames before it handled.
    async fn alive(&mut self) -> bool {
        self.send(&ClientFrame::Ping).await;
        self.until(|f| matches!(f, RelayFrame::Pong))
            .await
            .is_some()
    }
}

/// A ticket and its account for a signed-in browser.
async fn ticket(browser: &mut Browser) -> (ClientFrame, [u8; 16]) {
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

fn named(room: RoomId) -> ClientFrame {
    ClientFrame::DeviceGroup { room }
}

fn links(cloud: &Cloud) -> Vec<links_file::Link> {
    let text = std::fs::read_to_string(cloud.data().join("accounts/links.json")).unwrap();
    links_file::decode(&text).unwrap()
}

fn kind_of(cloud: &Cloud, room: RoomId) -> Option<FileKind> {
    links(cloud)
        .iter()
        .find(|l| l.room.0 == room.0)
        .map(|l| l.kind)
}

fn in_a_second(took: Duration) -> bool {
    took < Duration::from_secs(1)
}

/// The grace ended: the stored end moves to the past (what a long wait does).
fn end_the_grace(cloud: &Cloud) {
    let path = cloud.data().join("accounts/accounts.json");
    let mut file = curvyo_account_core::decode(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(file.settings.login, Login::Required);
    file.settings.grace_end = Some(UnixTime(1_000));
    std::fs::write(&path, curvyo_account_core::encode(&file)).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_cloud_that_requires_a_login_admits_by_ticket_and_by_linked_group_and_closes_on_disable()
{
    let provider = Provider::start().await;
    let settings = InstanceSettings {
        create_on_first_login: true,
        ..InstanceSettings::default()
    };
    let mut cloud = Cloud::start_with(&[Provider_::new("test", &provider)], ADMIN, settings).await;
    let data = cloud.data();
    let url = format!("ws://{}/", cloud.addr);
    let (maker, desktop, stranger) = (identity(1), identity(2), identity(3));

    // A room that exists before the login is required: unlinked, no account.
    let mut old = Raw::create(&url, None, &stranger, OLD).await;
    assert!(old.admitted().await);
    old.alive().await;
    drop(old);

    // The operator requires a login: the reply counts the room without an account.
    let reply = admin_json(
        &data,
        r#"{"command":"settings-set","key":"login","value":"required"}"#,
    )
    .await;
    assert_eq!(
        reply["rooms"],
        json!({"total": 1, "unlinked": 1, "unlinked_bytes": reply["rooms"]["unlinked_bytes"].clone()})
    );
    let (code, out, _) = command(&data, "settings set login required").await;
    assert_eq!(code, 0);
    assert!(
        out.starts_with(
            "Login is now required. 1 of 1 rooms have no account; they keep syncing until "
        ),
        "{out}"
    );
    assert!(
        out.contains(
            " (30 days), then they are refused until an account links them. Their data stays.\n"
        ),
        "{out}"
    );

    // The grace runs. Without an owner: an existing room still syncs and is told the grace's end;
    // a new room is `login-required`; a protocol 3 app is refused at once.
    let mut unowned = Raw::open(&url, None, &stranger, OLD, PROTOCOL_VERSION).await;
    assert!(unowned.admitted().await);
    assert!(matches!(
        unowned.until(|f| matches!(f, RelayFrame::Grace { .. })).await,
        Some(RelayFrame::Grace { end }) if end > 1_790_000_000
    ));
    let mut maker_without_login = Raw::create(&url, None, &stranger, NEW).await;
    assert_eq!(
        maker_without_login.refusal().await,
        Some(RefusalReason::LoginRequired)
    );
    let mut old_app = Raw::open(&url, None, &stranger, OLD, 3).await;
    assert_eq!(old_app.refusal().await, Some(RefusalReason::Protocol));

    // A signed-in browser: its ticket creates the account's device group and links it.
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let (first, account) = ticket(&mut browser).await;
    let mut group = Raw::create(&url, Some(first.clone()), &maker, GROUP).await;
    assert!(
        group.admitted().await,
        "an owned genesis is admitted in the grace"
    );
    group.link(&maker, GROUP, account, LinkKind::Group).await;
    assert!(matches!(
        group
            .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::Done
        })
    ));
    assert_eq!(kind_of(&cloud, GROUP), Some(FileKind::Group));
    let usage = browser.send("GET", "/api/account", &[], "").await.json();
    assert_eq!(usage["linked_group"], json!(room_hex(GROUP)));
    assert_eq!(usage["rooms"], 1);
    let audit = cloud.audit();
    assert!(
        audit.contains(&format!(
            "event=room-linked account={} room={} kind=room",
            hex(account),
            room_hex(GROUP)
        )),
        "{audit}"
    );
    assert!(
        audit.contains(&format!(
            "event=room-linked account={} room={} kind=group",
            hex(account),
            room_hex(GROUP)
        )),
        "{audit}"
    );

    // The same ticket twice, a made-up one and a used one are `login-required`.
    let mut again = Raw::open(&url, Some(first), &maker, GROUP, PROTOCOL_VERSION).await;
    assert_eq!(again.refusal().await, Some(RefusalReason::LoginRequired));
    let made_up = ClientFrame::Ticket {
        ticket: TicketBytes([9; 32]),
    };
    let mut forged = Raw::open(&url, Some(made_up), &maker, GROUP, PROTOCOL_VERSION).await;
    assert_eq!(forged.refusal().await, Some(RefusalReason::LoginRequired));

    // The browser links a room a desktop created earlier, by a second ticket.
    let (second, _) = ticket(&mut browser).await;
    let mut old_owned = Raw::open(&url, Some(second), &stranger, OLD, PROTOCOL_VERSION).await;
    assert!(old_owned.admitted().await);
    old_owned
        .link(&stranger, OLD, account, LinkKind::Room)
        .await;
    assert!(matches!(
        old_owned
            .until(|f| matches!(f, RelayFrame::LinkDone { .. }))
            .await,
        Some(RelayFrame::LinkDone {
            outcome: LinkOutcome::Done
        })
    ));
    assert_eq!(kind_of(&cloud, OLD), Some(FileKind::Room));

    // A desktop that names the linked group is admitted with no ticket, and creates a room that
    // is linked to the account; an identity the group does not list is no owner.
    let mut by_group = Raw::open(&url, Some(named(GROUP)), &maker, GROUP, PROTOCOL_VERSION).await;
    assert!(by_group.admitted().await);
    let mut creates = Raw::create(&url, Some(named(GROUP)), &maker, OWN).await;
    assert!(
        creates.admitted().await,
        "a device of a linked group creates rooms"
    );
    assert!(creates.alive().await);
    assert_eq!(kind_of(&cloud, OWN), Some(FileKind::Room));
    let mut not_listed = Raw::create(&url, Some(named(GROUP)), &desktop, NEW).await;
    assert_eq!(
        not_listed.refusal().await,
        Some(RefusalReason::LoginRequired)
    );

    // The browser's connection and the desktop's close within a second of a disable; the account's
    // other rooms are refused `account-disabled`; a ticket asked before it is dead after.
    let (pending, _) = ticket(&mut browser).await;
    let started = Instant::now();
    let reply = admin_json(
        &data,
        &format!(
            r#"{{"command":"account-disable","account":"{}"}}"#,
            hex(account)
        ),
    )
    .await;
    assert_eq!(reply["changed"], true);
    let rooms: Vec<&str> = reply["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["room"].as_str().unwrap())
        .collect();
    assert_eq!(
        rooms.len(),
        3,
        "the group, its room and the old room: {reply}"
    );
    for raw in [&mut group, &mut by_group, &mut creates, &mut old_owned] {
        assert_eq!(
            raw.until(|f| matches!(f, RelayFrame::Refused { .. })).await,
            Some(RelayFrame::Refused {
                reason: RefusalReason::AccountDisabled
            })
        );
    }
    assert!(in_a_second(started.elapsed()), "{:?}", started.elapsed());
    // The room the stranger's unowned connection sits in is linked to the account now: refused too.
    assert_eq!(
        unowned
            .until(|f| matches!(f, RelayFrame::Refused { .. }))
            .await,
        Some(RelayFrame::Refused {
            reason: RefusalReason::AccountDisabled
        })
    );
    let mut after = Raw::open(&url, Some(named(GROUP)), &maker, GROUP, PROTOCOL_VERSION).await;
    assert_eq!(after.refusal().await, Some(RefusalReason::AccountDisabled));
    let mut room_of_disabled = Raw::open(&url, None, &stranger, OLD, PROTOCOL_VERSION).await;
    assert_eq!(
        room_of_disabled.refusal().await,
        Some(RefusalReason::AccountDisabled)
    );

    // Enable opens it again at once; the ticket asked before the disable stays dead.
    let reply = admin_json(
        &data,
        &format!(
            r#"{{"command":"account-enable","account":"{}"}}"#,
            hex(account)
        ),
    )
    .await;
    assert_eq!(reply["changed"], true);
    assert_eq!(
        browser.me().await["signed_in"],
        false,
        "its sessions do not come back"
    );
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    let mut reopened = Raw::open(&url, Some(named(GROUP)), &maker, GROUP, PROTOCOL_VERSION).await;
    assert!(reopened.admitted().await);
    let mut dead = Raw::open(&url, Some(pending), &maker, GROUP, PROTOCOL_VERSION).await;
    assert_eq!(dead.refusal().await, Some(RefusalReason::LoginRequired));

    // The grace ends and the server restarts: the links and the gate are as they were.
    drop(reopened);
    cloud.stop().await;
    end_the_grace(&cloud);
    cloud.boot().await;
    let url = format!("ws://{}/", cloud.addr);
    browser.addr = cloud.addr;
    assert_eq!(kind_of(&cloud, GROUP), Some(FileKind::Group));
    assert_eq!(kind_of(&cloud, OWN), Some(FileKind::Room));
    let mut by_group = Raw::open(&url, Some(named(GROUP)), &maker, GROUP, PROTOCOL_VERSION).await;
    assert!(
        by_group.admitted().await,
        "a linked group's device syncs after the grace"
    );
    assert!(
        tokio::time::timeout(
            Duration::from_millis(300),
            by_group.until(|f| matches!(f, RelayFrame::Grace { .. }))
        )
        .await
        .is_err(),
        "an owned connection never hears of a grace"
    );
    let mut creates = Raw::create(&url, Some(named(GROUP)), &maker, NEW).await;
    assert!(creates.admitted().await, "and creates a room");
    assert_eq!(kind_of(&cloud, NEW), Some(FileKind::Room));
    let mut unlinked = Raw::open(&url, None, &stranger, OLD, PROTOCOL_VERSION).await;
    assert_eq!(
        unlinked.refusal().await,
        Some(RefusalReason::LoginRequired),
        "no owner, no sync"
    );
    // The signed-in browser's session survives the restart; its ticket is a member's rescue.
    let (third, _) = ticket(&mut browser).await;
    let mut rescued = Raw::open(&url, Some(third), &stranger, OLD, PROTOCOL_VERSION).await;
    assert!(rescued.admitted().await);
    let (code, out, _) = command(&cloud.data(), "settings").await;
    assert_eq!(code, 0);
    assert!(
        out.contains("Login: required (rooms without an account are refused since 1970-01-01)"),
        "{out}"
    );

    // A backup write needs an owner after the grace (the connection is closed without a frame);
    // a read is free.
    let mut write = Raw::raw_first(
        &url,
        ClientFrame::BackupBegin {
            id: BackupId([5; 16]),
        },
    )
    .await;
    assert!(write.next().await.is_none(), "closed without a frame");
    let (ticketed, _) = ticket(&mut browser).await;
    let mut owned_write = Raw::raw_first(&url, ticketed).await;
    owned_write
        .send(&ClientFrame::BackupBegin {
            id: BackupId([5; 16]),
        })
        .await;
    assert!(matches!(
        owned_write.next().await,
        Some(RelayFrame::Challenge { .. })
    ));
    let mut read = Raw::raw_first(
        &url,
        ClientFrame::BackupGet {
            id: BackupId([6; 16]),
        },
    )
    .await;
    assert_eq!(
        read.next().await,
        Some(RelayFrame::Refused {
            reason: RefusalReason::Unknown
        })
    );

    // Nothing of a ticket or a cookie is on disk or in the log.
    let all = cloud.everything();
    for value in browser.jar.values() {
        assert!(!all.contains(value.as_str()));
    }
    let _ = (JSON, Value::Null);
}

fn hex(bytes: [u8; 16]) -> String {
    AccountId(bytes).to_string()
}

impl Raw {
    /// A connection whose first frame is `first` and that has not said `Hello` (pairing and
    /// backup connections).
    async fn raw_first(url: &str, first: ClientFrame) -> Self {
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut raw = Self {
            socket,
            nonce: [0; 32],
            early: None,
        };
        raw.send(&first).await;
        raw
    }
}
