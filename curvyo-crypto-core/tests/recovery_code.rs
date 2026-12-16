//! The recovery code v1 (ADR zway decision 4, note 2026-12-15; `specs/yccg-cloud` criterion 31):
//! the binding vectors computed independently of this code (text and HKDF outputs), the public
//! keys they give (`recovery_code_v1.json`), the golden recovery record and the named constants
//! of the audit.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::fmt::Write as _;

use chacha20poly1305::aead::{AeadInOut, KeyInit};
use chacha20poly1305::{Key, Tag, XChaCha20Poly1305, XNonce};
use curvyo_crypto_core::recovery_code::{
    INFO_ID, INFO_IDENTITY, INFO_WRAP, INFO_WRITE, RECOVERY_CODE_BYTES, RECOVERY_CODE_CHARS,
    RECOVERY_CODE_CONTEXT, RECOVERY_CODE_GROUPS,
};
use curvyo_crypto_core::{
    BACKUP_RECORD_VERSION, BackupId, BackupWriteKey, CryptoError, DocumentId, RECOVERY_CODE_LABEL,
    RecoveryCode, backup_prf_input,
};
use support::{golden, hex};

/// One binding vector: the code bytes, its text and the HKDF outputs (identity, wrap, id,
/// write), as the architect's pass computed them with Python's `hmac` and `hashlib`.
struct Vector {
    bytes: [u8; 16],
    text: &'static str,
    identity: &'static str,
    wrap: &'static str,
    id: &'static str,
    write: &'static str,
}

const COUNTING: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const GROUP: DocumentId = DocumentId([0x6e; 16]);
const SERVER: &str = "wss://sync.example.org";

const VECTORS: [Vector; 2] = [
    Vector {
        bytes: COUNTING,
        text: "00041061050R3GG28A1C60T3GF",
        identity: "0df46d9eaf1a95e26c63e4c820ce66f184afef31b00b0898e3721706005bd24eb2ec82bc8aa7279eb51dce999bfa120723abc21d4eb8ae7fe2c41bde7730a842",
        wrap: "c2c62c190b37ef6c72380868a5a6d7c0f1e3247438751eb3b6dea354009d5827",
        id: "571eb8a1a7b6da3d2bdc697b67980891",
        write: "e3b8cf6bfb6f9a2819d02735ae9a1a841fb6ab9cf9f629afba5d276f29cc6b76adc0fb81e51a365933877214f948979303717e26478e5300146fa83db94f4b12",
    },
    Vector {
        bytes: [0; 16],
        text: "00000000000000000000000000",
        identity: "468bb46be52672507286254dfd14bcf9d3c2b81c4d22a46766b2e17071ebe672718523f9537b115a1d8db1e936ab675ccbe1dd2d43476d5a33ebb5a9754a08c1",
        wrap: "e0fe5f6bc4e18c2ff0c0ca320d8db908d76b3a736b563cfb64cd1b3d8a72ccfc",
        id: "19a93eeb89009c134a36e3a92a2a253e",
        write: "2c6322fbe1f3cc9d8df42a21d4e35d75cd61cdb529de956cc40decec803f3d536af794e1879f60012b1913d03fb0a9b0194145bdf1287cd17e77ac23b0a350d0",
    },
];

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// Opens a recovery record with a raw wrap key, as backup record v1 is specified (version ‖
/// nonce ‖ XChaCha20-Poly1305, AD `"curvyo-backup-v1"` ‖ version ‖ id), without the crate's code.
fn open_raw(wrap: &[u8; 32], id: &[u8], record: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; 24] = record.get(1..25)?.try_into().ok()?;
    let sealed = record.get(25..)?;
    let (body, tag) = sealed.split_at(sealed.len().checked_sub(16)?);
    let mut data = b"curvyo-backup-v1".to_vec();
    data.push(BACKUP_RECORD_VERSION);
    data.extend_from_slice(id);
    let mut buffer = body.to_vec();
    XChaCha20Poly1305::new(&Key::from(*wrap))
        .decrypt_inout_detached(
            &XNonce::from(nonce),
            &data,
            buffer.as_mut_slice().into(),
            &Tag::try_from(tag).ok()?,
        )
        .ok()?;
    Some(buffer)
}

/// The audit's names hold the values ADR zway fixes.
#[test]
fn the_named_constants_are_the_adr_values() {
    assert_eq!(RECOVERY_CODE_CONTEXT, b"curvyo-recovery-v1");
    assert_eq!(RECOVERY_CODE_BYTES, 16);
    assert_eq!(RECOVERY_CODE_CHARS, 26);
    assert_eq!(RECOVERY_CODE_GROUPS, [5, 5, 5, 5, 6]);
    assert_eq!(
        RECOVERY_CODE_GROUPS.iter().sum::<usize>(),
        RECOVERY_CODE_CHARS
    );
    assert_eq!(INFO_IDENTITY, b"identity");
    assert_eq!(INFO_WRAP, b"wrap");
    assert_eq!(INFO_ID, b"id");
    assert_eq!(INFO_WRITE, b"write");
    assert_eq!(RECOVERY_CODE_LABEL, "Recovery code");
    assert_ne!(RECOVERY_CODE_CONTEXT, b"curvyo-backup-v1");
}

/// The binding vectors: the text and every HKDF output. The wrap key is checked through the record
/// it seals, opened with the vector's key outside the crate's code.
#[test]
fn the_binding_vectors_hold() {
    for vector in &VECTORS {
        let code = RecoveryCode::from_entropy(vector.bytes);
        assert_eq!(code.text().as_str(), vector.text);
        assert!(RecoveryCode::parse(vector.text).unwrap().ct_eq(&code));
        let keys = code.keys();
        assert_eq!(
            to_hex(keys.identity().to_entropy().as_slice()),
            vector.identity
        );
        assert_eq!(to_hex(&keys.backup().id().0), vector.id);
        assert_eq!(
            to_hex(keys.backup().writer().entropy().as_slice()),
            vector.write
        );
        let write: [u8; 64] = hex(vector.write).try_into().unwrap();
        let id = BackupId(hex(vector.id).try_into().unwrap());
        assert_eq!(
            BackupWriteKey::from_parts(id, &write).write_key(),
            keys.backup().write_key()
        );
        let record = keys.seal_record(GROUP, SERVER, &[0; 24]).unwrap();
        let wrap: [u8; 32] = hex(vector.wrap).try_into().unwrap();
        let plain = open_raw(&wrap, &id.0, &record).expect("the vector's wrap key opens it");
        assert_eq!(to_hex(&plain[..64]), vector.identity);
    }
    assert_eq!(
        RecoveryCode::from_entropy([0xff; 16]).text().as_str(),
        "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"
    );
}

/// `recovery_code_v1.json`: every vector with its HKDF outputs and the public keys they give (the
/// recovery member id and agreement key, the record's write key); regenerate with
/// `CURVYO_UPDATE_GOLDEN=1`.
#[test]
fn golden_recovery_code_vectors() {
    let mut json = String::from("{\n  \"context\": \"curvyo-recovery-v1\",\n  \"vectors\": [\n");
    for (index, vector) in VECTORS.iter().enumerate() {
        let code = RecoveryCode::from_entropy(vector.bytes);
        let keys = code.keys();
        let identity = keys.identity().identity();
        let fields = [
            ("bytes", to_hex(code.bytes())),
            ("text", code.text().to_string()),
            ("grouped", code.grouped().to_string()),
            ("identity", vector.identity.to_owned()),
            ("wrap", vector.wrap.to_owned()),
            ("id", vector.id.to_owned()),
            ("write", vector.write.to_owned()),
            ("member", to_hex(&identity.member.0)),
            ("agreement", to_hex(&identity.agreement)),
            ("write_key", to_hex(&keys.backup().write_key().0)),
        ];
        json.push_str("    {\n");
        for (at, (name, value)) in fields.iter().enumerate() {
            let comma = if at + 1 < fields.len() { "," } else { "" };
            let _ = writeln!(json, "      \"{name}\": \"{value}\"{comma}");
        }
        json.push_str(if index + 1 < VECTORS.len() {
            "    },\n"
        } else {
            "    }\n"
        });
    }
    json.push_str("  ]\n}\n");
    golden("recovery_code_v1.json", json.as_bytes());
}

/// The golden recovery record: backup record v1 (format unchanged) sealed by the counting code's
/// keys with nonce `00 × 24`; it opens with that code only and holds its identity.
#[test]
fn golden_recovery_record_is_stable() {
    let keys = RecoveryCode::from_entropy(COUNTING).keys();
    let record = keys.seal_record(GROUP, SERVER, &[0; 24]).unwrap();
    golden("recovery_record_v1.bin", &record);
    assert_eq!(record[0], BACKUP_RECORD_VERSION);
    let content = keys.open_record(&record).unwrap();
    assert_eq!(content.group_room, GROUP);
    assert_eq!(content.server, SERVER);
    assert_eq!(content.label, RECOVERY_CODE_LABEL);
    let other = RecoveryCode::from_entropy([0; 16]).keys();
    assert_eq!(other.open_record(&record), Err(CryptoError::Unauthentic));
}

/// A code and a passkey never meet: the code's 16 bytes, zero-padded, as a PRF output, and the
/// passkey's PRF input as a code give other ids.
#[test]
fn a_code_never_derives_a_passkey_id() {
    let code = RecoveryCode::from_entropy(COUNTING);
    let mut padded = [0; 32];
    padded[..16].copy_from_slice(code.bytes());
    let passkey = curvyo_crypto_core::BackupKeys::derive(&padded);
    assert_ne!(passkey.id(), code.keys().backup().id());
    let prf = backup_prf_input();
    let as_code = RecoveryCode::from_entropy(prf[..16].try_into().unwrap());
    assert_ne!(
        as_code.keys().backup().id(),
        curvyo_crypto_core::BackupKeys::derive(&prf).id()
    );
}

/// The record holds none of the code's secrets in the clear.
#[test]
fn the_record_holds_no_secret_in_the_clear() {
    let code = RecoveryCode::from_entropy(COUNTING);
    let keys = code.keys();
    let record = keys.seal_record(GROUP, SERVER, &[0; 24]).unwrap();
    let identity = keys.identity().to_entropy();
    let write = keys.backup().writer().entropy();
    let wrap = hex(VECTORS[0].wrap);
    for needle in [
        &code.bytes()[..],
        code.text().as_bytes(),
        &identity[..32],
        &identity[32..],
        &write[..32],
        &wrap[..],
        RECOVERY_CODE_LABEL.as_bytes(),
        b"sync.example.org",
        &GROUP.0[..],
    ] {
        assert!(!record.windows(needle.len()).any(|w| w == needle));
    }
}
