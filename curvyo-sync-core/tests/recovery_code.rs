//! The recovery code's pure parts (`specs/yccg-cloud` criteria 31a and 33a, ADR zway decisions 4
//! and 5): the `BackupLink` frame's bytes and the client's link and delete exchanges, Make refused
//! in a frozen group, and the restore's plans on single keyrings.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::PathBuf;

use curvyo_crypto_core::keyring::{Entry, Keyring, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{
    DocumentId, EpochKey, IdentityKeys, RecoveryCode, verify_backup_link, wrap_epoch_key,
};
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, ClientFrame, DeviceAction, FrameError, PROTOCOL_TAGS,
    RecoveryCodeError, RefusalReason, RelayFrame, Target, WorkspaceInput, may_make_recovery_code,
    recovery_code_admission, recovery_code_removals, restore_plans,
};
use support::{device, member};

const COUNTING: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const ACCOUNT: [u8; 16] = [0xac; 16];
const NONCE: [u8; 32] = [0x4e; 32];

/// `BackupLink` (tag `0x15`, `signature [64]`), here signed by the counting code's record write
/// key over `ACCOUNT` and `NONCE`; golden in `frames_v4_backup_link.bin` (length `u32` then the
/// message); regenerate with `CURVYO_UPDATE_GOLDEN=1`. A frame of protocol 4, kept by 5.
#[test]
fn backup_link_frame_matches_its_golden_bytes() {
    assert_eq!(PROTOCOL_TAGS, 5);
    let keys = RecoveryCode::from_entropy(COUNTING).keys();
    let writer = keys.backup().writer();
    let signature = writer.sign_link(&ACCOUNT, &NONCE);
    let frame = ClientFrame::BackupLink { signature };
    let mut expected = vec![0x15];
    expected.extend_from_slice(&signature);
    assert_eq!(frame.encode(), expected, "tag 0x15, signature [64]");
    assert_eq!(ClientFrame::decode(&expected).unwrap(), frame);
    assert_eq!(
        verify_backup_link(
            &writer.write_key(),
            &ACCOUNT,
            writer.id(),
            &NONCE,
            &signature
        ),
        Ok(())
    );
    let mut bytes = u32::try_from(expected.len())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    bytes.extend_from_slice(&expected);
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v4_backup_link.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v4_backup_link.bin differs"
    );
    for bad in [vec![0x15], vec![0x15; 64], vec![0x15; 66]] {
        assert_eq!(ClientFrame::decode(&bad), Err(FrameError::Malformed));
    }
}

/// The client's link: `BackupBegin{id}`, then on the relay's challenge a `BackupLink` whose
/// signature names the account, the id and that challenge; `BackupDone` ends it, a refusal is
/// reported as it came.
#[test]
fn the_client_links_with_the_write_key_alone() {
    let keys = RecoveryCode::from_entropy(COUNTING).keys();
    let writer = keys.backup().writer().clone();
    let mut link = BackupExchange::link(writer.clone(), ACCOUNT);
    assert_eq!(
        ClientFrame::decode(&link.first_frame()).unwrap(),
        ClientFrame::BackupBegin { id: writer.id() }
    );
    let answer = link
        .receive(&RelayFrame::Challenge { nonce: NONCE }.encode())
        .unwrap();
    let ClientFrame::BackupLink { signature } = ClientFrame::decode(&answer).unwrap() else {
        panic!("a link answers the challenge");
    };
    assert!(
        verify_backup_link(
            &writer.write_key(),
            &ACCOUNT,
            writer.id(),
            &NONCE,
            &signature
        )
        .is_ok()
    );
    assert_eq!(link.receive(&RelayFrame::BackupDone.encode()), None);
    assert_eq!(link.take_outcome(), Some(BackupOutcome::Done));

    let mut refused = BackupExchange::link(writer.clone(), ACCOUNT);
    refused.receive(&RelayFrame::Challenge { nonce: NONCE }.encode());
    refused.receive(
        &RelayFrame::Refused {
            reason: RefusalReason::LoginRequired,
        }
        .encode(),
    );
    assert_eq!(
        refused.take_outcome(),
        Some(BackupOutcome::Refused(RefusalReason::LoginRequired))
    );

    let mut delete = BackupExchange::delete_with(writer);
    let answer = delete
        .receive(&RelayFrame::Challenge { nonce: NONCE }.encode())
        .unwrap();
    assert!(matches!(
        ClientFrame::decode(&answer),
        Ok(ClientFrame::BackupDelete { .. })
    ));
}

const DOC: DocumentId = DocumentId([0x6e; 16]);
const WS: DocumentId = DocumentId([0x77; 16]);

fn wraps(document: DocumentId, key: &EpochKey, to: &[&IdentityKeys]) -> Vec<RecipientWrap> {
    to.iter()
        .enumerate()
        .map(|(i, d)| RecipientWrap {
            member: d.identity().member,
            wrap: wrap_epoch_key(
                key,
                0,
                document,
                &d.identity(),
                [u8::try_from(i).unwrap() + 1; 32],
            )
            .unwrap(),
        })
        .collect()
}

/// A genesis of `document` with `admins`, epoch 0 wrapped to each.
fn genesis(document: DocumentId, admins: &[&IdentityKeys]) -> Entry {
    let key = EpochKey::from_bytes([0x40; 32]);
    Entry::sign(
        Vec::new(),
        admins[0],
        Payload::Genesis {
            document_id: document,
            admins: admins.iter().map(|a| a.identity()).collect(),
            epoch0_wraps: wraps(document, &key, admins),
        },
    )
    .unwrap()
}

fn remove(parent: &Entry, author: &IdentityKeys, who: &IdentityKeys) -> Entry {
    Entry::sign(
        vec![parent.try_hash().unwrap()],
        author,
        Payload::RemoveMember {
            member: who.identity().member,
        },
    )
    .unwrap()
}

/// ADR 0040 decision 8: the only two devices removed each other at once, so the group is
/// frozen; Make and New are refused there, while a group that is not frozen allows them.
#[test]
fn make_is_refused_in_a_frozen_group() {
    let (a, b) = (device(1), device(2));
    let first = genesis(DOC, &[&a, &b]);
    let healthy = Keyring::replay(std::slice::from_ref(&first)).unwrap();
    assert_eq!(may_make_recovery_code(&healthy, member(1)), Ok(()));
    let frozen = Keyring::replay(&[
        first.clone(),
        remove(&first, &a, &b),
        remove(&first, &b, &a),
    ])
    .unwrap();
    assert!(frozen.admin_set_restored());
    assert_eq!(
        may_make_recovery_code(&frozen, member(1)),
        Err(RecoveryCodeError::Frozen)
    );
    assert_eq!(
        may_make_recovery_code(&healthy, member(9)),
        Err(RecoveryCodeError::NotAdmin)
    );
}

/// The restore's plans: only the add of the new device, nothing in a room where the recovery
/// identity is no member (counted as waiting), nothing once the device is a member there.
#[test]
fn restore_plans_add_only_the_new_device_and_are_idempotent() {
    let (a, n) = (device(1), device(9));
    let code = RecoveryCode::from_entropy([3; 16]);
    let keys = code.keys();
    let r = keys.identity();
    let group = Keyring::replay(&[genesis(DOC, &[&a, r, &n])]).unwrap();
    let with_r = Keyring::replay(&[genesis(WS, &[&a, r])]).unwrap();
    let without_r = Keyring::replay(&[genesis(DocumentId([0x78; 16]), &[&a])]).unwrap();
    let done = Keyring::replay(&[genesis(DocumentId([0x79; 16]), &[&a, r, &n])]).unwrap();
    let inputs = [
        WorkspaceInput {
            on: true,
            keyring: &with_r,
            machine: false,
        },
        WorkspaceInput {
            on: true,
            keyring: &without_r,
            machine: false,
        },
        WorkspaceInput {
            on: true,
            keyring: &done,
            machine: false,
        },
    ];
    let plans = restore_plans(&group, &inputs, r.identity().member, member(9));
    assert_eq!(plans.plans.len(), 1);
    assert_eq!(plans.plans[0].target, Target::Workspace(WS));
    assert_eq!(
        plans.plans[0].actions,
        vec![DeviceAction::Add {
            identity: n.identity(),
            role: Role::Admin,
        }]
    );
    assert_eq!(plans.waiting, vec![DocumentId([0x78; 16])]);
    // A removed or absent recovery identity plans nothing.
    let stranger = device(77);
    let plans = restore_plans(&group, &inputs, stranger.identity().member, member(9));
    assert_eq!(plans.plans, Vec::new());
    // Make: the admission once, none when the code's identity is a member.
    assert!(recovery_code_admission(&group, r.identity()).is_none());
    let before = Keyring::replay(&[genesis(DOC, &[&a])]).unwrap();
    assert_eq!(
        recovery_code_admission(&before, r.identity()),
        Some(DeviceAction::Add {
            identity: r.identity(),
            role: Role::Admin,
        })
    );
    // New: only members present when the form opened, still members, not the new one.
    assert_eq!(
        recovery_code_removals(
            &group,
            &[r.identity().member, member(42), r.identity().member],
            None
        ),
        vec![r.identity().member]
    );
    assert_eq!(
        recovery_code_removals(&group, &[r.identity().member], Some(r.identity().member)),
        Vec::new()
    );
}
