//! `specs/qg91-machine-heads` criterion 11: heads travel in the machine record through the
//! library with no new sync rule, and a build that does not know a record's format neither shows
//! the machine nor overwrites it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_laser_core::{
    MergeReason, RecordError, RecordMerge, merge_machine_record, read_record, record_file_name,
    write_record,
};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn golden(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/machine_profiles")
            .join(name),
    )
    .unwrap()
}

/// The record with heads, its modified stamp set to `modified`.
fn with_heads(modified: i64) -> String {
    let mut p = read_record(&record_file_name(ID), &golden("format10_heads.json")).unwrap();
    assert_eq!(p.values.heads.len(), 3);
    p.modified = modified;
    write_record(&p)
}

/// The same machine without heads (a device that has not seen them yet), older by one.
fn without_heads(modified: i64) -> String {
    let mut p = read_record(&record_file_name(ID), &golden("format10_heads.json")).unwrap();
    p.values.heads.clear();
    p.modified = modified;
    write_record(&p)
}

#[test]
fn c11_heads_sync_by_the_ordinary_newest_wins_rule() {
    let newer = with_heads(20);
    let older = without_heads(10);
    // Heads added on this device win over the older headless record elsewhere.
    assert!(matches!(
        merge_machine_record(ID, &newer, Some(&older)),
        RecordMerge::IncomingWins { .. }
    ));
    // And a headless edit that is newer wins over the older record with heads: heads follow the
    // record, no field-wise merge, no new rule.
    assert!(matches!(
        merge_machine_record(ID, &without_heads(30), Some(&newer)),
        RecordMerge::IncomingWins { .. }
    ));
    assert_eq!(
        merge_machine_record(ID, &newer, Some(&newer)),
        RecordMerge::Same
    );
    // The heads arrive intact.
    let read = read_record(&record_file_name(ID), &newer).unwrap();
    assert_eq!(read.values.heads[0].name, "LU3-40A 40 W");
}

#[test]
fn c11_a_build_that_does_not_know_the_format_skips_and_never_overwrites() {
    // What a build one record format older sees of this build's record: a format number above
    // its own. Modelled with the one after this build's: it is `Newer`, never read, never shown.
    let text = with_heads(20);
    assert!(text.contains("\"format_version\": 10"));
    let beyond = text.replacen("\"format_version\": 10", "\"format_version\": 11", 1);
    assert_eq!(
        read_record(&record_file_name(ID), &beyond),
        Err(RecordError::Newer)
    );
    // Incoming from a newer build: skipped, the local record stays untouched.
    assert_eq!(
        merge_machine_record(ID, &beyond, Some(&without_heads(10))),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Newer
        }
    );
    // Local from a newer build: kept as it is, the incoming text only becomes a conflict copy.
    assert!(matches!(
        merge_machine_record(ID, &with_heads(30), Some(&beyond)),
        RecordMerge::LocalNewer { .. }
    ));
}

/// The previous record format's reader would refuse the key `heads` (the record rejects unknown
/// keys); this build refuses a format-9 record that carries it, so a half-way record is damaged.
#[test]
fn c11_a_format_9_record_with_heads_is_damaged_not_read() {
    let nine = with_heads(20).replacen("\"format_version\": 10", "\"format_version\": 9", 1);
    assert_eq!(
        read_record(&record_file_name(ID), &nine),
        Err(RecordError::Damaged)
    );
}
