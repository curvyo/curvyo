//! Acceptance tests of the yccg epic's sub-slice b4a (restore my devices, recovery code):
//! `specs/yccg-cloud/specification.md` criteria 31 a to d, 33 a to d, and the regressions 34 and
//! 39 as they touch backups and the recovery member. Written from the specification, the wire
//! (`docs/security/cloud-cryptography-and-data.md` E6, E1, P1, 5.5; `docs/guides/sync-server.md`
//! "The recovery code and restoring your devices") and the public items of the crates, before
//! the production code was read (`docs/playbooks/tester.md`). Real server binary, real sockets,
//! the test provider.
//!
//! The leak search of 31 d(ii) tries every 32-byte window of every file of the data directory as
//! an XChaCha20-Poly1305 key (the record's layout of E6, the room envelopes' of E1). The positive
//! controls use the real keys: the record's wrap key from the code by an independent HKDF
//! (`ring`), and the room's epoch keys from the device that wrote the room.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value
)]

mod support;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use curvyo_account_core::{InstanceSettings, Login, SettingKey, SettingValue, UnixTime};
use curvyo_crypto_core::keyring::Role;
use curvyo_crypto_core::{
    BackupContent, BackupId, BackupWriteKey, DocumentId, EnvelopeHeader, RecoveryCode,
};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, ClientFrame, RecoveryCodeRestore, RefusalReason, RelayFrame,
    RoomId,
};
use curvyo_sync_server::room_hex;
use futures_util::{SinkExt, StreamExt};
use ring::{aead, hkdf};
use serde_json::json;
use support::oidc_cloud::{Browser, Cloud, Entry};
use support::oidc_provider::{Provider, Who};
use support::raw_room::{Raw, ticket};
use support::{Device, identity, run_until};
use tokio_tungstenite::tungstenite::Message;

const SERVER: &str = "https://cloud.test";
const WS_NONCE_RECORD: [u8; 24] = [9; 24];

// ---------------------------------------------------------------------------------------------
// Helpers: the cloud, the sign-in, the group
// ---------------------------------------------------------------------------------------------

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Login optional, accounts created on the first provider login.
fn settings() -> InstanceSettings {
    InstanceSettings::default()
        .set(
            SettingKey::Login,
            SettingValue::Login(Login::Optional),
            UnixTime(now_secs()),
        )
        .unwrap()
        .set(
            SettingKey::CreateOnFirstLogin,
            SettingValue::Flag(true),
            UnixTime(now_secs()),
        )
        .unwrap()
}

async fn cloud_on(provider: &Provider) -> Cloud {
    Cloud::start_with(&[Entry::new("test", provider)], "", settings()).await
}

async fn signin_as(cloud: &Cloud, provider: &Provider, sub: &str, name: &str) -> Browser {
    provider.script(|s| s.who = Who::new(sub, name));
    let mut browser = cloud.browser();
    let reply = browser.signin("test").await;
    assert_eq!(
        reply.fragment(),
        "signin=ok&provider=test",
        "{}",
        reply.body
    );
    browser
}

fn ws_url(cloud: &Cloud) -> String {
    format!("ws://{}/", cloud.addr)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The group's room (a fixed id for the test).
fn group_room() -> RoomId {
    RoomId([0x71; 16])
}

/// A device of the group (`identity(1)`) that shares `room` and has written one change to it.
async fn shared_group(url: &str, room: RoomId) -> Device {
    let mut device = Device::share(1, url, room, Document::new(101));
    assert!(
        run_until(&mut [&mut device], Duration::from_secs(10), |d| d[0]
            .is_online())
        .await
        .is_some(),
        "the group device never came online"
    );
    device.edit(|doc| {
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(1.0, 2.0),
            width: Length::from_mm(5.0),
            height: Length::from_mm(5.0),
        });
    });
    let _ = run_until(&mut [&mut device], Duration::from_millis(800), |_| false).await;
    device
}

/// The group device makes `code`'s identity a group admin (what "Make a recovery code" does).
async fn admit_recovery(device: &mut Device, code: &RecoveryCode) {
    let who = code.keys().identity().identity();
    let member = who.member;
    device.session.add_member(who, Role::Admin).unwrap();
    assert!(
        run_until(&mut [device], Duration::from_secs(10), |d| {
            d[0].session
                .keyring()
                .and_then(|k| k.role(&member))
                .is_some()
        })
        .await
        .is_some(),
        "the recovery identity was never admitted"
    );
}

// ---------------------------------------------------------------------------------------------
// Helpers: the code, its record, the relay
// ---------------------------------------------------------------------------------------------

/// A recovery code from `n` (distinct for distinct `n`, never all zero).
fn code(n: u8) -> RecoveryCode {
    let mut entropy = [n; 16];
    entropy[0] = n.wrapping_mul(31).wrapping_add(7);
    entropy[15] = n.wrapping_mul(13).wrapping_add(3);
    RecoveryCode::from_entropy(entropy)
}

/// The write key of `code`'s record (the id and write entropy the code derives).
fn writer_of(code: &RecoveryCode) -> BackupWriteKey {
    let keys = code.keys();
    let backup = keys.backup();
    BackupWriteKey::from_parts(backup.id(), &backup.writer().entropy())
}

/// The record `code` seals for `room` (the sealed bytes a put stores).
fn record_of(code: &RecoveryCode, room: RoomId) -> Vec<u8> {
    code.keys()
        .seal_record(DocumentId(room.0), SERVER, &WS_NONCE_RECORD)
        .unwrap()
}

/// One backup exchange over its own socket.
async fn exchange(url: &str, mut ex: BackupExchange) -> BackupOutcome {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    socket
        .send(Message::Binary(ex.first_frame().into()))
        .await
        .unwrap();
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message
            && let Some(answer) = ex.receive(&bytes)
        {
            socket.send(Message::Binary(answer.into())).await.unwrap();
        }
        if ex.finished() {
            break;
        }
    }
    ex.closed();
    ex.take_outcome().unwrap()
}

/// One exchange on a socket that first sends `before` (a ticket), then the exchange's frames.
async fn exchange_after(url: &str, before: &[u8], mut ex: BackupExchange) -> BackupOutcome {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    socket
        .send(Message::Binary(before.to_vec().into()))
        .await
        .unwrap();
    socket
        .send(Message::Binary(ex.first_frame().into()))
        .await
        .unwrap();
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message
            && let Some(answer) = ex.receive(&bytes)
        {
            socket.send(Message::Binary(answer.into())).await.unwrap();
        }
        if ex.finished() {
            break;
        }
    }
    ex.closed();
    ex.take_outcome().unwrap()
}

/// The first frame the relay sends back after `frame` (the raw bytes, nothing decoded).
async fn first_answer(url: &str, frame: Vec<u8>) -> Vec<u8> {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    socket.send(Message::Binary(frame.into())).await.unwrap();
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message {
            return bytes.to_vec();
        }
    }
    panic!("the relay gave no answer");
}

fn refused_unknown(answer: &[u8]) -> bool {
    matches!(
        RelayFrame::decode(answer),
        Ok(RelayFrame::Refused {
            reason: RefusalReason::Unknown
        })
    )
}

async fn put(url: &str, code: &RecoveryCode, room: RoomId) {
    let outcome = exchange(
        url,
        BackupExchange::put_sealed(writer_of(code), record_of(code, room)),
    )
    .await;
    assert_eq!(outcome, BackupOutcome::Done);
}

async fn read_code(url: &str, code: &RecoveryCode) -> BackupOutcome {
    exchange(url, BackupExchange::read_keys(code.keys().into_backup())).await
}

/// Every regular file under `dir` with its bytes (the socket `admin.sock` is skipped).
fn all_files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(d).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.is_file() && path.file_name().is_some_and(|n| n != "admin.sock") {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path, bytes));
            }
        }
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

// ---------------------------------------------------------------------------------------------
// Helpers: the independent key derivation and the AEAD of the record and of the envelopes
// ---------------------------------------------------------------------------------------------

struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

/// HKDF-SHA-256 with the recovery code's salt (`docs/security` P1), written from the document.
fn recovery_hkdf(ikm: &[u8], info: &[u8], len: usize) -> Vec<u8> {
    let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, b"curvyo-recovery-v1");
    let prk = salt.extract(ikm);
    let info = [info];
    let okm = prk.expand(&info, Len(len)).unwrap();
    let mut out = vec![0_u8; len];
    okm.fill(&mut out).unwrap();
    out
}

/// `HChaCha20` (the subkey step of `XChaCha20`), over one 16-byte input.
fn hchacha20(key: &[u8; 32], input: &[u8; 16]) -> [u8; 32] {
    fn quarter(state: &mut [u32; 16], ia: usize, ib: usize, ic: usize, id: usize) {
        state[ia] = state[ia].wrapping_add(state[ib]);
        state[id] = (state[id] ^ state[ia]).rotate_left(16);
        state[ic] = state[ic].wrapping_add(state[id]);
        state[ib] = (state[ib] ^ state[ic]).rotate_left(12);
        state[ia] = state[ia].wrapping_add(state[ib]);
        state[id] = (state[id] ^ state[ia]).rotate_left(8);
        state[ic] = state[ic].wrapping_add(state[id]);
        state[ib] = (state[ib] ^ state[ic]).rotate_left(7);
    }
    let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap());
    let mut state = [0_u32; 16];
    state[0] = 0x6170_7865;
    state[1] = 0x3320_646e;
    state[2] = 0x7962_2d32;
    state[3] = 0x6b20_6574;
    for i in 0..8 {
        state[4 + i] = word(&key[4 * i..4 * i + 4]);
    }
    for i in 0..4 {
        state[12 + i] = word(&input[4 * i..4 * i + 4]);
    }
    for _ in 0..10 {
        quarter(&mut state, 0, 4, 8, 12);
        quarter(&mut state, 1, 5, 9, 13);
        quarter(&mut state, 2, 6, 10, 14);
        quarter(&mut state, 3, 7, 11, 15);
        quarter(&mut state, 0, 5, 10, 15);
        quarter(&mut state, 1, 6, 11, 12);
        quarter(&mut state, 2, 7, 8, 13);
        quarter(&mut state, 3, 4, 9, 14);
    }
    let mut out = [0_u8; 32];
    for i in 0..4 {
        out[4 * i..4 * i + 4].copy_from_slice(&state[i].to_le_bytes());
        out[16 + 4 * i..16 + 4 * i + 4].copy_from_slice(&state[12 + i].to_le_bytes());
    }
    out
}

/// Whether `key` opens `sealed` (ciphertext and tag) as XChaCha20-Poly1305 with `aad`.
fn xchacha_opens(key: &[u8; 32], nonce: &[u8; 24], aad: &[u8], sealed: &[u8]) -> bool {
    let mut sub_nonce16 = [0_u8; 16];
    sub_nonce16.copy_from_slice(&nonce[..16]);
    let subkey = hchacha20(key, &sub_nonce16);
    let mut nonce12 = [0_u8; 12];
    nonce12[4..].copy_from_slice(&nonce[16..]);
    let Ok(unbound) = aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &subkey) else {
        return false;
    };
    let opener = aead::LessSafeKey::new(unbound);
    let mut buf = sealed.to_vec();
    opener
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce12),
            aead::Aad::from(aad),
            &mut buf,
        )
        .is_ok()
}

/// The layout of a backup record (E6) inside `backups/<id>`: version, nonce, ciphertext and tag,
/// with the associated data `"curvyo-backup-v1" ‖ 0x01 ‖ id`.
struct RecordLayout {
    nonce: [u8; 24],
    sealed: Vec<u8>,
    aad: Vec<u8>,
}

fn record_layout(stored: &[u8], id: BackupId) -> RecordLayout {
    // File: version u8 ‖ write key [32] ‖ record. Record: version u8 ‖ nonce [24] ‖ C1.
    let record = &stored[33..];
    assert_eq!(record[0], 1, "the record version");
    let mut nonce = [0_u8; 24];
    nonce.copy_from_slice(&record[1..25]);
    let mut aad = b"curvyo-backup-v1".to_vec();
    aad.push(0x01);
    aad.extend_from_slice(&id.0);
    RecordLayout {
        nonce,
        sealed: record[25..].to_vec(),
        aad,
    }
}

/// The 32-byte windows of `files` that open the record of `layout`, and how many were tried.
fn windows_opening_record(files: &[(PathBuf, Vec<u8>)], layout: &RecordLayout) -> (usize, usize) {
    let mut tried = 0;
    let mut opened = 0;
    for (_, bytes) in files {
        if bytes.len() < 32 {
            continue;
        }
        for start in 0..=bytes.len() - 32 {
            tried += 1;
            let key: [u8; 32] = bytes[start..start + 32].try_into().unwrap();
            if xchacha_opens(&key, &layout.nonce, &layout.aad, &layout.sealed) {
                opened += 1;
            }
        }
    }
    (tried, opened)
}

/// The envelopes of a room's `log` (`seq u64 ‖ kind u8 ‖ length u32 ‖ envelope`, little endian)
/// and of its `snapshot` (`"CVYSNAP2" ‖ covers u64 ‖ count u32 ‖ (length u32 ‖ envelope)*`).
fn room_envelopes(room_dir: &Path) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    if let Ok(log) = std::fs::read(room_dir.join("log")) {
        let mut at = 0;
        while at + 13 <= log.len() {
            let len = u32::from_le_bytes(log[at + 9..at + 13].try_into().unwrap()) as usize;
            let start = at + 13;
            assert!(start + len <= log.len(), "a log record overruns the file");
            out.push(log[start..start + len].to_vec());
            at = start + len;
        }
    }
    if let Ok(snapshot) = std::fs::read(room_dir.join("snapshot"))
        && snapshot.len() >= 20
        && &snapshot[..8] == b"CVYSNAP2"
    {
        let count = u32::from_le_bytes(snapshot[16..20].try_into().unwrap());
        let mut at = 20;
        for _ in 0..count {
            let len = u32::from_le_bytes(snapshot[at..at + 4].try_into().unwrap()) as usize;
            out.push(snapshot[at + 4..at + 4 + len].to_vec());
            at += 4 + len;
        }
    }
    out
}

/// The XChaCha20-Poly1305 parts of an envelope (E1): key under the epoch key, nonce after the
/// 39-byte header, associated data the header, and the ciphertext with its tag (96 bytes of
/// signer and signature cut off when the header says signed).
fn envelope_parts(envelope: &[u8]) -> ([u8; 24], Vec<u8>, Vec<u8>, bool) {
    let header = EnvelopeHeader::parse(envelope).unwrap();
    let mut nonce = [0_u8; 24];
    nonce.copy_from_slice(&envelope[39..63]);
    let mut body = envelope[63..].to_vec();
    if header.signed {
        body.truncate(body.len() - 96);
    }
    (nonce, envelope[..39].to_vec(), body, header.signed)
}

// ---------------------------------------------------------------------------------------------
// 31 d: the server's data directory, the session and the audit log, without the code
// ---------------------------------------------------------------------------------------------

/// Criterion 31 d (i) to (iv): a group that made a code and holds content, the whole data
/// directory, the user's session and the audit log, without the code.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c31d_the_data_directory_session_and_audit_hold_no_code_or_key_and_nothing_opens() {
    let provider = Provider::start().await;
    let cloud = cloud_on(&provider).await;
    let url = ws_url(&cloud);
    let room = group_room();
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut group = shared_group(&url, room).await;
    let real = code(0x42);
    admit_recovery(&mut group, &real).await;
    put(&url, &real, room).await;
    let _ = run_until(&mut [&mut group], Duration::from_millis(500), |_| false).await;

    // What the attacker has: the directory, the session and the audit log, but no code.
    let files = all_files(&cloud.data());
    assert!(
        files.len() >= 5,
        "the data directory holds the group's files"
    );
    let audit = std::fs::read(cloud.data().join("accounts/audit.log")).unwrap();
    let log = cloud.log.bytes();
    let session_values: Vec<String> = ada.jar.values().cloned().collect();
    assert!(!session_values.is_empty(), "the user has a session cookie");

    // (i) No code text, no code bytes, no key derived from the code, no device private key.
    let identity_entropy = real.keys().identity().to_entropy().to_vec();
    let write_entropy = real.keys().backup().writer().entropy().to_vec();
    let wrap = recovery_hkdf(real.bytes(), b"wrap", 32);
    let device_entropy = identity(1).to_entropy().to_vec();
    let mut needles: Vec<(String, Vec<u8>)> = vec![
        ("code bytes".into(), real.bytes().to_vec()),
        ("code text".into(), real.text().as_bytes().to_vec()),
        ("grouped code".into(), real.grouped().as_bytes().to_vec()),
        ("code hex".into(), hex(real.bytes()).into_bytes()),
        ("recovery identity entropy".into(), identity_entropy.clone()),
        (
            "recovery identity seed half".into(),
            identity_entropy[..32].to_vec(),
        ),
        (
            "recovery identity secret half".into(),
            identity_entropy[32..].to_vec(),
        ),
        ("record write entropy".into(), write_entropy.clone()),
        (
            "record write seed half".into(),
            write_entropy[..32].to_vec(),
        ),
        ("record wrap key".into(), wrap.clone()),
        ("device private entropy".into(), device_entropy.clone()),
        (
            "device private seed half".into(),
            device_entropy[..32].to_vec(),
        ),
        (
            "device private secret half".into(),
            device_entropy[32..].to_vec(),
        ),
    ];
    for value in &session_values {
        needles.push(("session cookie value".into(), value.as_bytes().to_vec()));
    }
    for (label, needle) in &needles {
        for (path, bytes) in &files {
            assert!(
                !contains(bytes, needle),
                "{label} found in {}",
                path.display()
            );
        }
        assert!(
            !contains(&log, needle),
            "{label} found in the server's output"
        );
        assert!(!contains(&audit, needle), "{label} found in the audit log");
    }

    // (ii) No window of any file opens the stored record; the real derived key does.
    let id = real.keys().backup().id();
    let backup_file = cloud.data().join("backups").join(hex(&id.0));
    let stored = std::fs::read(&backup_file).unwrap();
    assert_eq!(
        id.0.to_vec(),
        recovery_hkdf(real.bytes(), b"id", 16),
        "the independent derivation of the record id agrees with the library"
    );
    let layout = record_layout(&stored, id);
    assert!(
        xchacha_opens(
            &wrap.clone().try_into().unwrap(),
            &layout.nonce,
            &layout.aad,
            &layout.sealed
        ),
        "positive control: the real derived key opens the stored record"
    );
    assert!(real.keys().open_record(&stored[33..]).is_ok());
    let (tried, opened) = windows_opening_record(&files, &layout);
    assert!(
        tried > 1000,
        "the scan covered the directory ({tried} windows)"
    );
    assert_eq!(opened, 0, "a window of the data directory opens the record");

    // (ii, cont.) No window opens a sealed room entry; the real epoch keys do.
    let room_dir = cloud.data().join(room_hex(room));
    let envelopes = room_envelopes(&room_dir);
    assert_ne!(envelopes.len(), 0, "the group's content is stored");
    let epoch_keys = group.session.epoch_keys();
    assert_ne!(epoch_keys.len(), 0);
    for envelope in &envelopes {
        let (nonce, aad, body, _) = envelope_parts(envelope);
        let real_opens = epoch_keys
            .iter()
            .any(|(_, key)| xchacha_opens(key.as_bytes(), &nonce, &aad, &body));
        assert!(
            real_opens,
            "positive control: a real epoch key opens an envelope"
        );
        let mut opened = 0;
        for (_, bytes) in &files {
            if bytes.len() < 32 {
                continue;
            }
            for start in 0..=bytes.len() - 32 {
                let key: [u8; 32] = bytes[start..start + 32].try_into().unwrap();
                if xchacha_opens(&key, &nonce, &aad, &body) {
                    opened += 1;
                }
            }
        }
        assert_eq!(
            opened, 0,
            "a window of the data directory opens a room entry"
        );
    }

    // (iii) The session alone: the record's id is public and reads need no login, so the relay
    // hands the sealed bytes to anyone; no key the session gives opens them.
    let answer = first_answer(&url, ClientFrame::BackupGet { id }.encode()).await;
    match RelayFrame::decode(&answer) {
        Ok(RelayFrame::BackupRecord { record }) => {
            assert_eq!(
                record,
                stored[33..],
                "the relay serves the sealed record as stored"
            );
        }
        other => panic!("a read of the record by id answers {other:?}"),
    }
    for value in &session_values {
        if let Ok(bytes) = url_decode(value)
            && let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice())
        {
            assert!(
                !xchacha_opens(&key, &layout.nonce, &layout.aad, &layout.sealed),
                "the session value opens the record"
            );
        }
    }
    let session_list = ada.send("GET", "/api/account", &[], "").await;
    assert_eq!(session_list.status, 200, "{}", session_list.body);
    assert!(
        !session_list.body.contains(&hex(&id.0)),
        "an unlinked record is not listed under the account"
    );

    // A missing id and a wrong code get the same bytes (criterion 31 d (iii)).
    let missing = ClientFrame::BackupGet {
        id: BackupId([0x99; 16]),
    }
    .encode();
    let wrong_code = code(0x43);
    let wrong = BackupExchange::read_keys(wrong_code.keys().into_backup()).first_frame();
    let missing_answer = first_answer(&url, missing).await;
    let wrong_answer = first_answer(&url, wrong).await;
    assert_eq!(
        missing_answer, wrong_answer,
        "a missing id and a wrong code answer alike"
    );
    assert!(refused_unknown(&missing_answer));

    // (iv) 100 wrong codes open nothing, and the real code still restores.
    for n in 150..250_u8 {
        let outcome = read_code(&url, &code(n)).await;
        assert_eq!(
            outcome,
            BackupOutcome::Refused(RefusalReason::Unknown),
            "code {n}"
        );
    }
    let outcome = read_code(&url, &real).await;
    let BackupOutcome::Read(content) = outcome else {
        panic!("the real code does not open its record after 100 wrong codes: {outcome:?}");
    };
    assert_eq!(content.group_room, DocumentId(room.0));
    assert_eq!(content.label, "Recovery code");
    assert_eq!(content.identity.as_slice(), identity_entropy.as_slice());

    // The real code restores on a fresh device: the record names the group, and the group has
    // admitted the recovery identity the code derives.
    let mut restore = RecoveryCodeRestore::new(code(0x42), identity(9).identity(), SERVER, None);
    let read = restore.read_exchange();
    assert_eq!(read.first_frame(), ClientFrame::BackupGet { id }.encode());
    let fetched = exchange(&url, BackupExchange::read_keys(real.keys().into_backup())).await;
    let record = restore.record_read(fetched).unwrap();
    assert_eq!(record.group_room, DocumentId(room.0));
    let mut admitted = Raw::open(&url, None, restore.recovery_identity(), room).await;
    assert!(
        admitted.admitted().await,
        "the recovery identity is a member of the group"
    );
    let _ = restore.finish();
}

fn url_decode(text: &str) -> Result<Vec<u8>, base64::DecodeError> {
    use base64::Engine as _;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(text)
}

fn sha256(bytes: &[u8]) -> Vec<u8> {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .to_vec()
}

async fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    done()
}

// ---------------------------------------------------------------------------------------------
// 31 a: Make, New and Remove
// ---------------------------------------------------------------------------------------------

/// Criterion 31 a: "New recovery code" and "Remove" end the old code at once; the old code answers
/// exactly like a wrong one and a restore with it adds no member; the old recovery member is not
/// re-admitted; the new code works until it is removed.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c31a_new_and_remove_end_the_old_code_which_answers_like_a_wrong_one_and_adds_no_member() {
    let provider = Provider::start().await;
    let cloud = cloud_on(&provider).await;
    let url = ws_url(&cloud);
    let room = RoomId([0x72; 16]);
    let mut group = shared_group(&url, room).await;
    let room_dir = cloud.data().join(room_hex(room));

    let old = code(0x51);
    admit_recovery(&mut group, &old).await;
    put(&url, &old, room).await;

    // "New recovery code": the new record and member first, then the old record and member.
    let new = code(0x52);
    admit_recovery(&mut group, &new).await;
    put(&url, &new, room).await;
    assert_eq!(
        exchange(&url, BackupExchange::delete_with(writer_of(&old))).await,
        BackupOutcome::Done
    );
    let old_member = old.keys().identity().identity().member;
    group.session.remove(old_member).unwrap();
    assert!(
        run_until(&mut [&mut group], Duration::from_secs(10), |d| {
            d[0].session
                .keyring()
                .and_then(|k| k.role(&old_member))
                .is_none()
        })
        .await
        .is_some(),
        "the old recovery member is still in the group"
    );

    // The old code now answers exactly like a wrong one, and a restore with it adds no member.
    let keyring_before = std::fs::read(room_dir.join("keyring.log")).unwrap();
    let old_outcome = read_code(&url, &old).await;
    assert_eq!(old_outcome, BackupOutcome::Refused(RefusalReason::Unknown));
    let mut restore = RecoveryCodeRestore::new(code(0x51), identity(9).identity(), SERVER, None);
    assert!(
        restore.record_read(old_outcome).is_err(),
        "an old code opens a restore"
    );
    let old_frame = BackupExchange::read_keys(old.keys().into_backup()).first_frame();
    let wrong_frame = BackupExchange::read_keys(code(0x53).keys().into_backup()).first_frame();
    assert_eq!(
        first_answer(&url, old_frame).await,
        first_answer(&url, wrong_frame).await,
        "the old code and a wrong code answer with the same bytes"
    );
    // The removed recovery identity is not re-admitted by its own connection.
    let old_keys = old.keys();
    let mut raw = Raw::open(&url, None, old_keys.identity(), room).await;
    assert!(
        !raw.admitted().await,
        "a removed recovery member is admitted again"
    );
    drop(raw);
    assert_eq!(
        std::fs::read(room_dir.join("keyring.log")).unwrap(),
        keyring_before,
        "the group's keyring changed by an old code"
    );

    // The new code works; "Remove" ends it without a new code.
    let read_new = read_code(&url, &new).await;
    assert!(matches!(read_new, BackupOutcome::Read(_)), "{read_new:?}");
    assert_eq!(
        exchange(&url, BackupExchange::delete_with(writer_of(&new))).await,
        BackupOutcome::Done
    );
    assert_eq!(
        read_code(&url, &new).await,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );
}

// ---------------------------------------------------------------------------------------------
// 33: linking keeps the bytes, lists ids only, and the account's deletion removes linked records
// ---------------------------------------------------------------------------------------------

/// Criterion 33 a to d and 36 (backups part): a linked record keeps its bytes (hash before and
/// after), the account lists ids and sizes only, the record opens from the anonymous id and under
/// the account, a wrong proof links nothing, an unlinked record is untouched by the account's
/// deletion, and the audit log names the link without any key material.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c33_linking_keeps_the_bytes_lists_ids_only_and_deleting_the_account_removes_linked_records()
 {
    let provider = Provider::start().await;
    let cloud = cloud_on(&provider).await;
    let url = ws_url(&cloud);
    let room = RoomId([0x73; 16]);
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut group = shared_group(&url, room).await;
    let linked = code(0x61);
    admit_recovery(&mut group, &linked).await;
    put(&url, &linked, room).await;

    // A passkey record that is never linked.
    let prf = [0x5a_u8; 32];
    let passkey_content = BackupContent {
        identity: identity(4).to_entropy(),
        group_room: DocumentId(room.0),
        server: SERVER.to_owned(),
        label: "ZQX-PC-7731".to_owned(),
    };
    let write = BackupExchange::write(&prf, &passkey_content, &[3; 24]).unwrap();
    assert_eq!(exchange(&url, write).await, BackupOutcome::Done);
    let passkey_id = curvyo_crypto_core::BackupKeys::derive(&prf).id();

    // (a) Linking: the record's bytes stay as they are, under the anonymous id.
    let backups = cloud.data().join("backups");
    let linked_file = backups.join(hex(&linked.keys().backup().id().0));
    let before = std::fs::read(&linked_file).unwrap();
    let before_hash = sha256(&before);
    let (ticket_frame, account) = ticket(&mut ada).await;
    let outcome = exchange_after(
        &url,
        &ticket_frame.encode(),
        BackupExchange::link(writer_of(&linked), account),
    )
    .await;
    assert_eq!(
        outcome,
        BackupOutcome::Done,
        "the link with the record's own proof"
    );
    let after = std::fs::read(&linked_file).unwrap();
    assert_eq!(sha256(&after), before_hash, "linking rewrote the record");
    assert_eq!(after, before);

    // (c) The account lists the linked record's id and size, and no name.
    let listed = ada.send("GET", "/api/account", &[], "").await;
    assert_eq!(listed.status, 200, "{}", listed.body);
    let body = listed.body.clone();
    assert!(
        body.contains(&hex(&linked.keys().backup().id().0)),
        "the linked id is listed"
    );
    assert!(
        body.contains(&record_of(&linked, room).len().to_string())
            || body.contains(&before.len().to_string()),
        "the size is listed: {body}"
    );
    assert!(
        !body.contains(&hex(&passkey_id.0)),
        "an unlinked record is listed"
    );
    assert!(
        !body.contains("Recovery code") && !body.contains("ZQX-PC-7731"),
        "a name is listed"
    );

    // (b) The same record opens from the anonymous id and under the account.
    let anonymous = read_code(&url, &linked).await;
    assert!(matches!(anonymous, BackupOutcome::Read(_)), "{anonymous:?}");
    let (ticket_again, _) = ticket(&mut ada).await;
    let under = exchange_after(
        &url,
        &ticket_again.encode(),
        BackupExchange::read_keys(linked.keys().into_backup()),
    )
    .await;
    let BackupOutcome::Read(content) = under else {
        panic!("the record does not open under the account: {under:?}");
    };
    assert_eq!(content.label, "Recovery code");

    // (a) Link refusals: a wrong proof and a record that does not exist link nothing.
    let (ticket_wrong, _) = ticket(&mut ada).await;
    let wrong_proof = BackupWriteKey::from_parts(
        linked.keys().backup().id(),
        &writer_of(&code(0x62)).entropy(),
    );
    let refused = exchange_after(
        &url,
        &ticket_wrong.encode(),
        BackupExchange::link(wrong_proof, account),
    )
    .await;
    assert_ne!(
        refused,
        BackupOutcome::Done,
        "a wrong proof linked a record"
    );
    let (ticket_missing, _) = ticket(&mut ada).await;
    let missing = BackupWriteKey::from_parts(BackupId([0x77; 16]), &identity(5).to_entropy());
    let refused = exchange_after(
        &url,
        &ticket_missing.encode(),
        BackupExchange::link(missing, account),
    )
    .await;
    assert_ne!(refused, BackupOutcome::Done, "a missing record was linked");
    let relisted = ada.send("GET", "/api/account", &[], "").await.body;
    assert!(
        !relisted.contains(&hex(&passkey_id.0)),
        "a refused link listed a record"
    );

    // The audit log names the link and holds no key material.
    let audit = std::fs::read(cloud.data().join("accounts/audit.log")).unwrap();
    assert!(
        String::from_utf8_lossy(&audit).contains("backup-linked"),
        "the link is not in the audit log"
    );
    assert!(!contains(&audit, linked.text().as_bytes()));
    assert!(!contains(&audit, linked.bytes()));
    assert!(!contains(
        &audit,
        &linked.keys().identity().to_entropy()[..32]
    ));

    // (d) Deleting the account removes the linked record and leaves the unlinked one.
    provider.script(|s| s.who = Who::new("subject-1", "ada"));
    let start = ada
        .post("/api/account/delete", &json!({ "name": "ada" }).to_string())
        .await;
    assert_eq!(start.status, 200, "{}", start.body);
    let target = Browser::authorize(&start).await;
    let fragment = ada.callback(&target).await.fragment();
    assert_eq!(fragment, "delete=deleted&provider=test");
    assert!(
        wait_until(Duration::from_secs(60), || !linked_file.exists()).await,
        "the linked record survived the account's deletion"
    );
    assert_eq!(
        read_code(&url, &linked).await,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );
    assert_eq!(
        exchange(&url, BackupExchange::read(&prf)).await,
        BackupOutcome::Read(passkey_content),
        "the unlinked record was touched by the deletion"
    );
    assert!(backups.join(hex(&passkey_id.0)).exists());
}

// ---------------------------------------------------------------------------------------------
// 34: a removed device is not re-admitted, also when it signs in as the owner
// ---------------------------------------------------------------------------------------------

/// Criterion 34 (device half): a device removed from the group is refused by the room even on a
/// connection that presents its owner's ticket.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c34_a_removed_device_is_not_readmitted_even_with_the_owners_ticket() {
    let provider = Provider::start().await;
    let cloud = cloud_on(&provider).await;
    let url = ws_url(&cloud);
    let room = RoomId([0x74; 16]);
    let mut ada = signin_as(&cloud, &provider, "subject-1", "ada").await;
    let mut group = shared_group(&url, room).await;

    let gone = identity(2);
    group
        .session
        .add_member(gone.identity(), Role::Admin)
        .unwrap();
    let member = gone.identity().member;
    assert!(
        run_until(&mut [&mut group], Duration::from_secs(10), |d| {
            d[0].session
                .keyring()
                .and_then(|k| k.role(&member))
                .is_some()
        })
        .await
        .is_some()
    );
    group.session.remove(member).unwrap();
    assert!(
        run_until(&mut [&mut group], Duration::from_secs(10), |d| {
            d[0].session
                .keyring()
                .and_then(|k| k.role(&member))
                .is_none()
        })
        .await
        .is_some()
    );

    let (ticket_frame, _) = ticket(&mut ada).await;
    let mut raw = Raw::open(&url, Some(ticket_frame), &gone, room).await;
    assert!(
        !raw.admitted().await,
        "a removed device was admitted with the owner's ticket"
    );
}

// ---------------------------------------------------------------------------------------------
// 31 b and c and 42 on the server: the recovery member's restore ends in a new device
// ---------------------------------------------------------------------------------------------

/// Criterion 31 c (server part): a restore with the code reads the record and then is refused by
/// the room when it is not a member; the recovery member is admitted only while its code stands.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c31c_a_code_restore_is_only_as_good_as_the_recovery_member() {
    let provider = Provider::start().await;
    let cloud = cloud_on(&provider).await;
    let url = ws_url(&cloud);
    let room = RoomId([0x75; 16]);
    let group = shared_group(&url, room).await;
    let never = code(0x81);
    // A record that the group never admitted: the read works, the room refuses the identity.
    put(&url, &never, room).await;
    assert!(matches!(
        read_code(&url, &never).await,
        BackupOutcome::Read(_)
    ));
    let mut raw = Raw::open(&url, None, never.keys().identity(), room).await;
    assert!(
        !raw.admitted().await,
        "a code whose identity is no member was admitted"
    );
    drop(group);
}
