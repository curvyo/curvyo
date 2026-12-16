//! Plan task B4.3, criteria 33 a to d, 36 and 39: a backup record is linked to an account by the
//! `BackupLink` frame over real sockets and a real data directory; the record's bytes never
//! change, a wrong proof links nothing, the account lists ids and sizes only, a restart keeps the
//! links, the account's deletion deletes exactly its linked records and a damaged links file stops
//! the start.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::net::SocketAddr;
use std::path::PathBuf;

use curvyo_account_core::links_file::BackupRef;
use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_crypto_core::{BackupContent, BackupKeys, DocumentId};
use curvyo_sync_core::{
    BACKUPS_PER_ACCOUNT_MAX, BackupExchange, BackupOutcome, ClientFrame, RefusalReason, RelayFrame,
};
use curvyo_sync_server::{Config, Server};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use support::admin_cli::command;
use support::identity;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::{Provider, Who};
use support::raw_room::ticket;
use tokio_tungstenite::tungstenite::Message;

const ADMIN: &str = "[[admin]]\nprovider = \"test\"\nsubject = \"root-sub\"\n";
const MARKER: &str = "SECRET-LABEL-7731";

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn prf(n: u8) -> [u8; 32] {
    [n; 32]
}

fn id_hex(n: u8) -> String {
    BackupRef(BackupKeys::derive(&prf(n)).id().0).to_string()
}

fn content() -> BackupContent {
    BackupContent {
        identity: identity(4).to_entropy(),
        group_room: DocumentId([0x7c; 16]),
        server: "wss://zqx-server.example.org".to_owned(),
        label: MARKER.to_owned(),
    }
}

async fn cloud() -> (Provider, Cloud) {
    let provider = Provider::start().await;
    let settings = InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(now()),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(now()),
        )
        .unwrap();
    let cloud = Cloud::start_with(&[Entry::new("test", &provider)], ADMIN, settings).await;
    (provider, cloud)
}

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    assert_eq!(
        browser.signin("test").await.fragment(),
        "signin=ok&provider=test"
    );
    browser
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn open(addr: SocketAddr, first: Option<ClientFrame>) -> Socket {
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/"))
        .await
        .unwrap();
    if let Some(frame) = first {
        socket
            .send(Message::Binary(frame.encode().into()))
            .await
            .unwrap();
    }
    socket
}

async fn say(socket: &mut Socket, frame: &ClientFrame) {
    socket
        .send(Message::Binary(frame.encode().into()))
        .await
        .unwrap();
}

async fn hear(socket: &mut Socket) -> Option<RelayFrame> {
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message {
            return RelayFrame::decode(&bytes).ok();
        }
    }
    None
}

/// One exchange on its own socket, a ticket first when there is one.
async fn run(
    addr: SocketAddr,
    first: Option<ClientFrame>,
    mut exchange: BackupExchange,
) -> BackupOutcome {
    let mut socket = open(addr, first).await;
    say_raw(&mut socket, exchange.first_frame()).await;
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message
            && let Some(answer) = exchange.receive(&bytes)
        {
            socket.send(Message::Binary(answer.into())).await.unwrap();
        }
        if exchange.finished() {
            break;
        }
    }
    exchange.closed();
    exchange.take_outcome().unwrap()
}

async fn say_raw(socket: &mut Socket, bytes: Vec<u8>) {
    socket.send(Message::Binary(bytes.into())).await.unwrap();
}

async fn put(cloud: &Cloud, n: u8) {
    let write = BackupExchange::write(&prf(n), &content(), &[n; 24]).unwrap();
    assert_eq!(run(cloud.addr, None, write).await, BackupOutcome::Done);
}

async fn link(cloud: &Cloud, browser: &mut Browser, n: u8) -> BackupOutcome {
    let (frame, account) = ticket(browser).await;
    let writer = BackupKeys::derive(&prf(n)).writer().clone();
    run(
        cloud.addr,
        Some(frame),
        BackupExchange::link(writer, account),
    )
    .await
}

/// `Begin` on a ticketed connection, then a link signed by `sign` over the nonce it is given.
async fn raw_link(
    cloud: &Cloud,
    browser: &mut Browser,
    n: u8,
    sign: impl Fn(&[u8; 32], [u8; 16]) -> [u8; 64],
) -> Option<RelayFrame> {
    let (frame, account) = ticket(browser).await;
    let mut socket = open(cloud.addr, Some(frame)).await;
    say(
        &mut socket,
        &ClientFrame::BackupBegin {
            id: BackupKeys::derive(&prf(n)).id(),
        },
    )
    .await;
    let Some(RelayFrame::Challenge { nonce }) = hear(&mut socket).await else {
        panic!("no challenge");
    };
    say(
        &mut socket,
        &ClientFrame::BackupLink {
            signature: sign(&nonce, account),
        },
    )
    .await;
    hear(&mut socket).await
}

fn file_of(cloud: &Cloud, n: u8) -> PathBuf {
    cloud.data().join("backups").join(id_hex(n))
}

fn links_text(cloud: &Cloud) -> String {
    std::fs::read_to_string(cloud.data().join("accounts/links.json")).unwrap_or_default()
}

async fn listed(browser: &mut Browser) -> Value {
    let reply = browser.send("GET", "/api/account", &[], "").await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.json()["backups"].clone()
}

fn refused(frame: Option<&RelayFrame>, reason: RefusalReason) {
    assert_eq!(frame, Some(&RelayFrame::Refused { reason }));
}

/// 33a, 33c: a ticketed connection links a record the write key proves; the record's bytes are
/// the same before and after, the account lists its id and size, nothing is readable of it, and
/// the audit line names the account and the id only.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_linked_backup_is_listed_by_id_and_size_and_its_bytes_do_not_change() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    put(&cloud, 1).await;
    let before = std::fs::read(file_of(&cloud, 1)).unwrap();
    assert_eq!(listed(&mut ada).await, json!([]), "a put never links");

    assert_eq!(link(&cloud, &mut ada, 1).await, BackupOutcome::Done);
    assert_eq!(std::fs::read(file_of(&cloud, 1)).unwrap(), before);
    assert_eq!(
        listed(&mut ada).await,
        json!([{"id": id_hex(1), "bytes": before.len() - 33}])
    );
    let account = curvyo_account_core::AccountId(ticket(&mut ada).await.1).to_string();
    assert!(links_text(&cloud).contains(&format!(
        "{{ \"backup\": \"{}\", \"account\": \"{account}\" }}",
        id_hex(1)
    )));
    assert!(cloud.audit().contains(&format!(
        "event=backup-linked account={account} backup={}\n",
        id_hex(1)
    )));
    // Linking again writes nothing new: one audit line.
    assert_eq!(link(&cloud, &mut ada, 1).await, BackupOutcome::Done);
    assert_eq!(cloud.audit().matches("event=backup-linked").count(), 1);
    // The same record is still read without a login, and a put keeps the link.
    assert!(matches!(
        run(cloud.addr, None, BackupExchange::read(&prf(1))).await,
        BackupOutcome::Read(_)
    ));
    put(&cloud, 1).await;
    assert_eq!(listed(&mut ada).await.as_array().unwrap().len(), 1);
    // Nothing the record seals is in a file, the log or an answer (criterion 39).
    let everything = cloud.everything();
    for needle in [MARKER, "zqx-server", &"5a".repeat(4), &"01".repeat(32)] {
        assert!(
            !everything.contains(needle),
            "{needle} is in the data directory or the log"
        );
    }
}

/// 33a: no ticket, an unknown id, another record's key, a signature for another account and a
/// replay on another connection link nothing; reads tell nothing about a record that is not
/// linked.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_wrong_proof_links_nothing_and_a_link_of_another_account_moves_it() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    put(&cloud, 1).await;
    put(&cloud, 2).await;
    let key = |n: u8| BackupKeys::derive(&prf(n));

    // No login.
    let mut socket = open(cloud.addr, None).await;
    say(&mut socket, &ClientFrame::BackupBegin { id: key(1).id() }).await;
    let Some(RelayFrame::Challenge { nonce }) = hear(&mut socket).await else {
        panic!("no challenge");
    };
    say(
        &mut socket,
        &ClientFrame::BackupLink {
            signature: key(1).writer().sign_link(&[0; 16], &nonce),
        },
    )
    .await;
    refused(
        hear(&mut socket).await.as_ref(),
        RefusalReason::LoginRequired,
    );

    // A record that is not stored (the read of it answers alike).
    let unknown = link(&cloud, &mut ada, 9).await;
    assert_eq!(unknown, BackupOutcome::Refused(RefusalReason::Unknown));
    assert_eq!(
        run(cloud.addr, None, BackupExchange::read(&prf(9))).await,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );

    // Another record's key for record 1.
    let reply = raw_link(&cloud, &mut ada, 1, |nonce, account| {
        key(2).writer().sign_link(&account, nonce)
    })
    .await;
    refused(reply.as_ref(), RefusalReason::Forbidden);
    // A signature for another account (bob's) on ada's connection.
    let reply = raw_link(&cloud, &mut ada, 1, |nonce, _| {
        key(1).writer().sign_link(&[0xbb; 16], nonce)
    })
    .await;
    refused(reply.as_ref(), RefusalReason::Forbidden);
    // A replay: ada's connection signs with the nonce of another connection.
    let reply = raw_link(&cloud, &mut ada, 1, |_, account| {
        key(1).writer().sign_link(&account, &[0x33; 32])
    })
    .await;
    refused(reply.as_ref(), RefusalReason::Forbidden);
    assert_eq!(listed(&mut ada).await, json!([]));
    assert_eq!(listed(&mut bob).await, json!([]));
    assert!(links_text(&cloud).is_empty() || !links_text(&cloud).contains("backups"));

    // Ada links, then bob (who holds the write key) moves it; ada's list is empty again.
    assert_eq!(link(&cloud, &mut ada, 1).await, BackupOutcome::Done);
    assert_eq!(listed(&mut ada).await.as_array().unwrap().len(), 1);
    assert_eq!(link(&cloud, &mut bob, 1).await, BackupOutcome::Done);
    assert_eq!(listed(&mut ada).await, json!([]));
    assert_eq!(listed(&mut bob).await.as_array().unwrap().len(), 1);
    assert_eq!(cloud.audit().matches("event=backup-linked").count(), 2);

    // A delete drops the link with the record.
    assert_eq!(
        run(cloud.addr, None, BackupExchange::delete(&prf(1))).await,
        BackupOutcome::Done
    );
    assert_eq!(listed(&mut bob).await, json!([]));
    assert!(!links_text(&cloud).contains("backups"));
    assert!(file_of(&cloud, 2).exists());
}

/// Debt "a key backup write carries no ticket": a write on a ticketed connection works and does
/// not link by itself; one account links at most `BACKUPS_PER_ACCOUNT_MAX` records.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_ticketed_write_works_and_an_account_links_at_most_the_cap() {
    let (provider, cloud) = cloud().await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let (frame, _) = ticket(&mut ada).await;
    let write = BackupExchange::write(&prf(1), &content(), &[1; 24]).unwrap();
    assert_eq!(
        run(cloud.addr, Some(frame), write).await,
        BackupOutcome::Done
    );
    assert_eq!(listed(&mut ada).await, json!([]));
    for n in 2..=u8::try_from(BACKUPS_PER_ACCOUNT_MAX + 1).unwrap() {
        put(&cloud, n).await;
    }
    for n in 1..=u8::try_from(BACKUPS_PER_ACCOUNT_MAX).unwrap() {
        assert_eq!(link(&cloud, &mut ada, n).await, BackupOutcome::Done);
    }
    let over = u8::try_from(BACKUPS_PER_ACCOUNT_MAX + 1).unwrap();
    assert_eq!(
        link(&cloud, &mut ada, over).await,
        BackupOutcome::Refused(RefusalReason::TooLarge)
    );
}

/// 33d, 36: the admin's view lists the ids and sizes, the account's deletion deletes the linked
/// records and not an unlinked one, and the links file loses the entries.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn deleting_the_account_deletes_its_linked_backups_and_not_an_anonymous_one() {
    let (provider, cloud) = cloud().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    for n in 1..=4 {
        put(&cloud, n).await;
    }
    assert_eq!(link(&cloud, &mut ada, 1).await, BackupOutcome::Done);
    assert_eq!(link(&cloud, &mut ada, 2).await, BackupOutcome::Done);
    assert_eq!(link(&cloud, &mut bob, 3).await, BackupOutcome::Done);
    let accounts = root
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    let id_of = |name: &str| {
        accounts["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"] == name)
            .unwrap()["account"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let ada_id = id_of("ada");

    // The admin view and the operator's dry run: id and size, nothing else.
    let table = root
        .send(
            "GET",
            &format!("/api/admin/rooms?account={ada_id}"),
            &[],
            "",
        )
        .await
        .json();
    let ids: Vec<&str> = table["backups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap())
        .collect();
    let mut want = [&id_hex(1)[..8], &id_hex(2)[..8]];
    want.sort_unstable();
    assert_eq!(ids, want, "ascending by id");
    assert!(table["backups"][0]["bytes"].as_u64().unwrap() > 0);
    assert_eq!(table["backups"][0].as_object().unwrap().len(), 2);
    let (code, _, err) = command(&cloud.data(), &format!("delete-account {}", &ada_id[..8])).await;
    assert_eq!(code, 2, "{err}");
    assert!(
        err.contains(&format!("backup {}", &id_hex(1)[..8])),
        "{err}"
    );
    assert!(err.contains("and 2 backups"), "{err}");
    assert!(file_of(&cloud, 1).exists());

    let delete = json!({"account": ada_id, "action": "delete", "name": "ada"}).to_string();
    let reply = root.post("/api/admin/account", &delete).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert!(!file_of(&cloud, 1).exists() && !file_of(&cloud, 2).exists());
    assert!(file_of(&cloud, 3).exists(), "bob's record stays");
    assert!(
        file_of(&cloud, 4).exists(),
        "an unlinked record is not touched"
    );
    let text = links_text(&cloud);
    assert!(text.contains(&id_hex(3)));
    assert!(!text.contains(&id_hex(1)) && !text.contains(&id_hex(2)));
    assert_eq!(listed(&mut bob).await.as_array().unwrap().len(), 1);
    assert!(matches!(
        run(cloud.addr, None, BackupExchange::read(&prf(4))).await,
        BackupOutcome::Read(_)
    ));
    assert_eq!(
        run(cloud.addr, None, BackupExchange::read(&prf(1))).await,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );
}

/// 33d, crash-resume: an account `deleting` on disk with linked records (and a link whose file is
/// already gone) is finished by the next start; links of absent files are dropped at the start.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_restart_keeps_the_links_drops_absent_ones_and_finishes_an_interrupted_deletion() {
    let (provider, mut cloud) = cloud().await;
    let mut root = signin_as(&cloud, &provider, "root-sub", "root").await;
    let mut ada = signin_as(&cloud, &provider, "ada-sub", "ada").await;
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    for n in 1..=4 {
        put(&cloud, n).await;
    }
    for n in [1, 2] {
        assert_eq!(link(&cloud, &mut ada, n).await, BackupOutcome::Done);
    }
    for n in [3, 4] {
        assert_eq!(link(&cloud, &mut bob, n).await, BackupOutcome::Done);
    }
    let accounts = root
        .send("GET", "/api/admin/accounts", &[], "")
        .await
        .json();
    let ada_id = accounts["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "ada")
        .unwrap()["account"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = links_text(&cloud);
    cloud.stop().await;
    cloud.boot().await;
    assert_eq!(links_text(&cloud), before, "a restart changes nothing");
    let mut bob = signin_as(&cloud, &provider, "bob-sub", "bob").await;
    assert_eq!(listed(&mut bob).await.as_array().unwrap().len(), 2);
    cloud.stop().await;

    // A crash: ada's status is `deleting` on disk, one of her records is already gone from the
    // disk, bob's record 4 is gone as well (a link of an absent file).
    std::fs::remove_file(file_of(&cloud, 2)).unwrap();
    std::fs::remove_file(file_of(&cloud, 4)).unwrap();
    let path = cloud.data().join("accounts/accounts.json");
    let mut file = curvyo_account_core::decode(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file.accounts
        .get_mut(&curvyo_account_core::AccountId::parse(&ada_id).unwrap())
        .unwrap()
        .status = curvyo_account_core::AccountStatus::Deleting;
    std::fs::write(&path, curvyo_account_core::encode(&file)).unwrap();
    cloud.boot().await;
    let line = format!("account {ada_id}: deletion finished");
    for _ in 0..200 {
        if cloud.log_text().contains(&line) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(cloud.log_text().contains(&line), "{}", cloud.log_text());
    assert!(!file_of(&cloud, 1).exists());
    assert!(file_of(&cloud, 3).exists());
    let text = links_text(&cloud);
    assert!(text.contains(&id_hex(3)));
    for gone in [1, 2, 4] {
        assert!(!text.contains(&id_hex(gone)), "{text}");
    }
}

/// A damaged links file stops the start (as for the room links) instead of dropping a link.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_damaged_links_file_stops_the_start() {
    let data = tempfile::tempdir().unwrap();
    std::fs::create_dir(data.path().join("accounts")).unwrap();
    std::fs::write(
        data.path().join("accounts/links.json"),
        "{\"format\": 1, \"links\": [], \"backups\": [{\"backup\": \"zz\", \"account\": \"00\"}]}",
    )
    .unwrap();
    let config = Config::from_args_and_env(
        [
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--data".to_owned(),
            data.path().display().to_string(),
        ],
        |_| None,
    )
    .unwrap();
    let started = Server::start(
        &config,
        curvyo_sync_server::Log::new(support::Captured::default()),
    )
    .await;
    assert!(started.is_err());
}
