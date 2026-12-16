//! Acceptance tests of the yccg epic's sub-slice b4a, the client's pure restore steps
//! (`specs/yccg-cloud/specification.md` criterion 31 b, and the read's refusals of 31 a):
//! what a restore accepts from the relay's answer and what it refuses, without any I/O. Written
//! from the specification and the public items of `curvyo_sync_core::recovery_code`, before the
//! implementation was read (`docs/playbooks/tester.md`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_crypto_core::{BackupContent, DocumentId, RecoveryCode};
use curvyo_sync_core::{
    BackupOutcome, RecoveryCodeError, RecoveryCodeRestore, RefusalReason, RoomId,
};

const ORIGIN: &str = "https://cloud.test";

fn code(n: u8) -> RecoveryCode {
    RecoveryCode::from_entropy([n; 16])
}

fn device() -> curvyo_crypto_core::Identity {
    curvyo_crypto_core::IdentityKeys::from_entropy(&[7; 64]).identity()
}

/// The record a put of `code` for `room` stores, read back as its content.
fn content_of(code: &RecoveryCode, room: RoomId, server: &str) -> BackupContent {
    let record = code
        .keys()
        .seal_record(DocumentId(room.0), server, &[4; 24])
        .unwrap();
    code.keys().open_record(&record).unwrap()
}

/// 31 a: a read with no record is the same refusal as a wrong code, which is what the words
/// "this code does not work" stand for; a record of another code is also no record for this one.
#[test]
fn c31a_an_unknown_or_foreign_record_is_no_backup_for_the_code() {
    let mut restore = RecoveryCodeRestore::new(code(1), device(), ORIGIN, None);
    assert!(matches!(
        restore.record_read(BackupOutcome::Refused(RefusalReason::Unknown)),
        Err(RecoveryCodeError::NoBackupForCode)
    ));

    let other = content_of(&code(2), RoomId([3; 16]), ORIGIN);
    let mut restore = RecoveryCodeRestore::new(code(1), device(), ORIGIN, None);
    assert!(matches!(
        restore.record_read(BackupOutcome::Read(other)),
        Err(RecoveryCodeError::NoBackupForCode)
    ));
}

/// 31 b: a restore reads only a record of this code on this server, of a group this browser may
/// join; a record of another server names that server; a paired browser joins its own group only.
#[test]
fn c31b_a_restore_accepts_only_this_codes_record_on_this_server_for_its_group() {
    let room = RoomId([9; 16]);
    let good = content_of(&code(1), room, ORIGIN);
    let mut restore = RecoveryCodeRestore::new(code(1), device(), ORIGIN, None);
    let record = restore
        .record_read(BackupOutcome::Read(good.clone()))
        .unwrap();
    assert_eq!(record.group_room, DocumentId(room.0));

    let elsewhere = content_of(&code(1), room, "https://other.example");
    let mut restore = RecoveryCodeRestore::new(code(1), device(), ORIGIN, None);
    assert!(matches!(
        restore.record_read(BackupOutcome::Read(elsewhere)),
        Err(RecoveryCodeError::OtherServer(_))
    ));

    let mut restore =
        RecoveryCodeRestore::new(code(1), device(), ORIGIN, Some(DocumentId([8; 16])));
    assert!(matches!(
        restore.record_read(BackupOutcome::Read(good.clone())),
        Err(RecoveryCodeError::AlreadyPaired)
    ));

    let mut restore = RecoveryCodeRestore::new(code(1), device(), ORIGIN, None);
    assert!(matches!(
        restore.record_read(BackupOutcome::Damaged),
        Err(RecoveryCodeError::Damaged)
    ));
    assert!(matches!(
        restore.record_read(BackupOutcome::Failed),
        Err(RecoveryCodeError::Failed)
    ));
}
