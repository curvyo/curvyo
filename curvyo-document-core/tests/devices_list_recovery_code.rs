//! The recovery member's devices-list entry (ADR zway decision 4, note 2026-12-15;
//! `specs/yccg-cloud` criterion 31a): optional fields `recovery`, `made`, `used`, `used_for`,
//! `backup_id`, `backup_write` in `format_version` 1; readers that predate them ignore them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use curvyo_document_core::{
    DEVICES_LIST_FORMAT_VERSION, DeviceEntry, DevicesList, RecoveryCodeEntry,
};
use loro::{LoroDoc, LoroValue, ValueOrContainer};

const A: [u8; 32] = [0xa1; 32];
const B: [u8; 32] = [0xb2; 32];
const R: [u8; 32] = [0x5e; 32];
const R2: [u8; 32] = [0x5f; 32];
const W1: [u8; 16] = [0x11; 16];

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn fields() -> RecoveryCodeEntry {
    RecoveryCodeEntry {
        made: Some(1_765_800_000),
        used: None,
        used_for: None,
        backup_id: Some([0x57; 16]),
        backup_write: Some([0xe3; 64]),
    }
}

fn sync(a: &DevicesList, b: &DevicesList) {
    let to_b = a.export_updates(&b.version()).unwrap();
    let to_a = b.export_updates(&a.version()).unwrap();
    b.import_updates(&to_b).unwrap();
    a.import_updates(&to_a).unwrap();
}

/// The read rule of a build before b4 (`devices_list.rs` at 2df853d30): a device is a map with
/// a string `label` and an optional `browser`; every other key is ignored.
fn devices_before_b4(bytes: &[u8]) -> Vec<([u8; 32], String, bool)> {
    let doc = LoroDoc::new();
    doc.import(bytes).unwrap();
    let version = doc.get_map("group").get("format_version");
    assert!(
        matches!(version, Some(ValueOrContainer::Value(LoroValue::I64(v))) if v <= 1),
        "an old build reads the format"
    );
    let mut out = Vec::new();
    doc.get_map("devices").for_each(|key, value| {
        let ValueOrContainer::Value(LoroValue::Map(fields)) = value else {
            return;
        };
        let Some(LoroValue::String(label)) = fields.get("label") else {
            return;
        };
        let browser = matches!(fields.get("browser"), Some(LoroValue::Bool(true)));
        let member: Vec<u8> = (0..32)
            .map(|i| u8::from_str_radix(&key[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        out.push((member.try_into().unwrap(), label.to_string(), browser));
    });
    out.sort();
    out
}

/// A recovery member is listed with its fields, reaches another replica, is told apart from the
/// devices, and a restore's mark keeps the other fields.
#[test]
fn a_recovery_member_round_trips_and_a_restore_marks_it() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.set_label(A, "Workshop").unwrap();
    a.set_recovery_code(R, "Recovery code", fields()).unwrap();
    sync(&a, &b);
    let listed = b.device(&R).unwrap();
    assert_eq!(listed.label, "Recovery code");
    assert!(!listed.browser);
    assert_eq!(listed.recovery_code, Some(fields()));
    assert_eq!(b.recovery_codes(), vec![listed]);
    assert_eq!(b.device(&A).unwrap().recovery_code, None);

    b.set_label(B, "Firefox on Linux").unwrap();
    b.mark_browser(B).unwrap();
    b.mark_recovery_code_used(R, 1_765_900_000, B).unwrap();
    b.mark_recovery_code_used(A, 1, B).unwrap();
    sync(&a, &b);
    let mut used = fields();
    used.used = Some(1_765_900_000);
    used.used_for = Some(B);
    assert_eq!(a.device(&R).unwrap().recovery_code, Some(used.clone()));
    assert_eq!(
        a.device(&A).unwrap().recovery_code,
        None,
        "a device is no code"
    );
    // A rename (no UI offers one) and a browser mark keep the fields.
    a.set_label(R, "Code").unwrap();
    a.mark_browser(R).unwrap();
    assert_eq!(a.device(&R).unwrap().recovery_code, Some(used));
    // Two codes side by side (two devices pressed New at once) are two rows; removal drops one.
    a.set_recovery_code(R2, "Recovery code", RecoveryCodeEntry::default())
        .unwrap();
    assert_eq!(a.recovery_codes().len(), 2);
    a.remove_device(&R).unwrap();
    assert_eq!(
        a.recovery_codes()
            .iter()
            .map(|d| d.member)
            .collect::<Vec<_>>(),
        vec![R2]
    );
}

/// The golden `devices_list_v1_recovery.loro` (format 1 with a recovery member); regenerate with
/// `UPDATE_0096_FIXTURES=1`. A build before b4 reads it as three devices, one named "Recovery
/// code"; this build reads the same list with the fields.
#[test]
fn golden_devices_list_v1_recovery_reads_in_old_and_new_builds() {
    let path = fixture("devices_list_v1_recovery.loro");
    if std::env::var_os("UPDATE_0096_FIXTURES").is_some() {
        let list = DevicesList::new(1);
        list.set_label(A, "Workshop").unwrap();
        list.set_label(B, "Firefox on Linux").unwrap();
        list.mark_browser(B).unwrap();
        list.set_recovery_code(R, "Recovery code", fields())
            .unwrap();
        list.mark_recovery_code_used(R, 1_765_900_000, B).unwrap();
        list.switch_workspace(W1, "Boxes", true).unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(DEVICES_LIST_FORMAT_VERSION, 1);
    assert_eq!(
        devices_before_b4(&bytes),
        vec![
            (R, "Recovery code".to_owned(), false),
            (A, "Workshop".to_owned(), false),
            (B, "Firefox on Linux".to_owned(), true),
        ]
    );
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    let code = list.device(&R).unwrap().recovery_code.unwrap();
    assert_eq!(code.made, Some(1_765_800_000));
    assert_eq!(code.used, Some(1_765_900_000));
    assert_eq!(code.used_for, Some(B));
    assert_eq!(code.backup_id, Some([0x57; 16]));
    assert_eq!(code.backup_write, Some([0xe3; 64]));
    assert!(list.device(&B).unwrap().browser);
    assert_eq!(list.switched_on(), vec![W1]);
}

/// A list written before b4 has no recovery member; its devices read as before.
#[test]
fn an_old_list_has_no_recovery_member() {
    let bytes = std::fs::read(fixture("devices_list_v1.loro")).unwrap();
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    assert_eq!(list.recovery_codes(), Vec::new());
    assert_eq!(
        list.devices()
            .iter()
            .map(|d| (d.member, d.label.clone(), d.browser))
            .collect::<Vec<_>>(),
        devices_before_b4(&bytes)
    );
}

/// An optional field of another shape reads as absent; the row stays a recovery member, and a
/// `recovery` that is not `true` is no recovery member.
#[test]
fn odd_recovery_fields_read_as_absent() {
    let list = DevicesList::new(1);
    let doc = LoroDoc::new();
    doc.set_peer_id(9).unwrap();
    doc.import(&list.snapshot().unwrap()).unwrap();
    let mut odd = HashMap::new();
    odd.insert("label".to_owned(), LoroValue::from("Recovery code"));
    odd.insert("recovery".to_owned(), LoroValue::from(true));
    odd.insert("made".to_owned(), LoroValue::from(-5_i64));
    odd.insert("used".to_owned(), LoroValue::from("yesterday"));
    odd.insert("used_for".to_owned(), LoroValue::from("b2".repeat(31)));
    odd.insert("backup_id".to_owned(), LoroValue::from("XY".repeat(16)));
    odd.insert("backup_write".to_owned(), LoroValue::from(7_i64));
    doc.get_map("devices")
        .insert(&"5e".repeat(32), LoroValue::from(odd))
        .unwrap();
    let mut not_true = HashMap::new();
    not_true.insert("label".to_owned(), LoroValue::from("Workshop"));
    not_true.insert("recovery".to_owned(), LoroValue::from("yes"));
    doc.get_map("devices")
        .insert(&"a1".repeat(32), LoroValue::from(not_true))
        .unwrap();
    doc.commit();
    let read =
        DevicesList::from_snapshot(1, &doc.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    assert_eq!(
        read.device(&R),
        Some(DeviceEntry {
            member: R,
            label: "Recovery code".to_owned(),
            browser: false,
            recovery_code: Some(RecoveryCodeEntry::default()),
        })
    );
    assert_eq!(read.device(&A).unwrap().recovery_code, None);
}

/// The write entropy is never printed.
#[test]
fn debug_hides_the_write_entropy() {
    let printed = format!("{:?}", fields());
    assert!(printed.contains("[secret]"));
    assert!(!printed.contains("e3e3"));
    assert!(!printed.contains("227"));
}
