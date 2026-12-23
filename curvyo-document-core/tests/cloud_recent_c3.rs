//! `specs/yccg-cloud` c3 (plan C3.1, C3.2; criteria 49, 50, 54 c): the cloud's Recent as the map
//! `recent` of the devices list with the registers `recent_cleared` and `recent_on`, in
//! `format_version` 1, the same on every device of the group.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{
    DEVICES_LIST_FORMAT_VERSION, DevicesList, RECENT_KEPT, RECENT_REPEAT_MS, RecentEntry,
    UnixMillis,
};

const W1: [u8; 16] = [0x11; 16];
const W2: [u8; 16] = [0x22; 16];
const D1: [u8; 16] = [0xd1; 16];
const D2: [u8; 16] = [0xd2; 16];
const D3: [u8; 16] = [0xd3; 16];
const A: [u8; 32] = [0xa1; 32];

const T0: i64 = 1_766_400_000_000;

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn opening(document: [u8; 16], workspace: [u8; 16], at: i64, name: &str) -> RecentEntry {
    RecentEntry {
        document,
        workspace,
        at: UnixMillis::new(at),
        name: name.to_owned(),
        folders: vec!["Sides".to_owned()],
    }
}

fn sync(a: &DevicesList, b: &DevicesList) {
    let to_b = a.export_updates(&b.version()).unwrap();
    let to_a = b.export_updates(&a.version()).unwrap();
    b.import_updates(&to_b).unwrap();
    a.import_updates(&to_a).unwrap();
}

fn documents(list: &DevicesList) -> Vec<[u8; 16]> {
    list.recent().into_iter().map(|e| e.document).collect()
}

/// An opening is read back with its workspace, time, name and folders; newest first.
#[test]
fn an_opening_is_written_and_read_newest_first() {
    let list = DevicesList::new(1);
    assert!(list.recent_on(), "absent means on");
    assert!(list.record_opening(&opening(D1, W1, T0, "Lid")).unwrap());
    assert!(
        list.record_opening(&opening(D2, W2, T0 + 5, "Poster"))
            .unwrap()
    );
    let recent = list.recent();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0], opening(D2, W2, T0 + 5, "Poster"));
    assert_eq!(recent[1], opening(D1, W1, T0, "Lid"));
}

/// Criterion 49 b: a document that is not the newest is written at once; the newest one again
/// at most once per 60 s.
#[test]
fn the_newest_entry_is_written_again_at_most_once_per_minute() {
    let list = DevicesList::new(1);
    assert!(list.record_opening(&opening(D1, W1, T0, "Lid")).unwrap());
    assert!(
        !list
            .record_opening(&opening(D1, W1, T0 + RECENT_REPEAT_MS - 1, "Lid"))
            .unwrap()
    );
    assert_eq!(list.recent()[0].at, UnixMillis::new(T0));
    assert!(
        list.record_opening(&opening(D1, W1, T0 + RECENT_REPEAT_MS, "Lid"))
            .unwrap()
    );
    // Another document, then the first again: at once, it is not the newest.
    assert!(
        list.record_opening(&opening(D2, W1, T0 + RECENT_REPEAT_MS + 1, "Side"))
            .unwrap()
    );
    assert!(
        list.record_opening(&opening(D1, W1, T0 + RECENT_REPEAT_MS + 2, "Lid"))
            .unwrap()
    );
    assert_eq!(documents(&list), vec![D1, D2]);
}

/// Criterion 49 c: the newest 50 are kept, older ones are dropped by the writer.
#[test]
fn the_newest_fifty_are_kept() {
    let list = DevicesList::new(1);
    for n in 0..60u8 {
        let mut doc = [0; 16];
        doc[0] = n;
        list.record_opening(&opening(doc, W1, T0 + i64::from(n), "Doc"))
            .unwrap();
    }
    let recent = list.recent();
    assert_eq!(recent.len(), RECENT_KEPT);
    assert_eq!(recent[0].document[0], 59);
    assert_eq!(recent[RECENT_KEPT - 1].document[0], 10);
}

/// Criterion 49: two devices opening different documents at once both keep their entry, and
/// every device of the group reads the same list.
#[test]
fn openings_on_two_devices_meet_in_one_list() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    sync(&a, &b);
    a.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
    b.record_opening(&opening(D2, W2, T0 + 1, "Poster"))
        .unwrap();
    sync(&a, &b);
    assert_eq!(documents(&a), vec![D2, D1]);
    assert_eq!(a.recent(), b.recent());
}

/// Criterion 50 a: Remove takes the entry off every device.
#[test]
fn remove_takes_the_entry_off_every_device() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
    a.record_opening(&opening(D2, W1, T0 + 1, "Side")).unwrap();
    sync(&a, &b);
    assert!(b.remove_recent(D1).unwrap());
    assert!(!b.remove_recent(D3).unwrap(), "nothing to remove");
    sync(&a, &b);
    assert_eq!(documents(&a), vec![D2]);
}

/// Criterion 50 b: Clear list empties Recent everywhere; an opening a device made before it saw
/// the clear, with an earlier time, stays hidden; documents opened afterwards appear.
#[test]
fn clear_list_empties_recent_on_every_device() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
    sync(&a, &b);
    assert!(a.clear_recent(UnixMillis::new(T0 + 10)).unwrap());
    // `b` has not seen the clear yet and opens a document.
    b.record_opening(&opening(D2, W1, T0 + 9, "Side")).unwrap();
    sync(&a, &b);
    assert_eq!(a.recent(), Vec::new());
    assert_eq!(b.recent(), Vec::new());
    assert_eq!(a.recent_cleared(), Some(UnixMillis::new(T0 + 10)));
    b.record_opening(&opening(D3, W1, T0 + 11, "Base")).unwrap();
    sync(&a, &b);
    assert_eq!(documents(&a), vec![D3]);
}

/// Criterion 50 c: off empties Recent and writes nothing; a device that finds an entry written
/// before its writer saw the switch deletes it; on again starts empty.
#[test]
fn keep_a_recent_list_off_writes_nothing_and_empties_it() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
    sync(&a, &b);
    assert!(a.set_recent_on(false, UnixMillis::new(T0 + 10)).unwrap());
    assert!(!a.recent_on());
    assert_eq!(a.recent(), Vec::new());
    assert!(!a.record_opening(&opening(D2, W1, T0 + 11, "Side")).unwrap());
    // `b` writes one more before it sees the switch.
    b.record_opening(&opening(D3, W1, T0 + 12, "Base")).unwrap();
    sync(&a, &b);
    assert!(!b.recent_on());
    assert_eq!(a.recent(), Vec::new(), "hidden while off");
    assert!(a.drop_recent_while_off().unwrap(), "the finder deletes it");
    assert!(!a.drop_recent_while_off().unwrap());
    sync(&a, &b);
    assert_eq!(b.recent_entries_held(), 0);
    assert!(a.set_recent_on(true, UnixMillis::new(T0 + 20)).unwrap());
    assert!(!a.set_recent_on(true, UnixMillis::new(T0 + 21)).unwrap());
    assert_eq!(a.recent(), Vec::new(), "on again starts empty");
    a.record_opening(&opening(D1, W1, T0 + 22, "Lid")).unwrap();
    assert_eq!(documents(&a), vec![D1]);
}

/// Criterion 54 c: a restored device reads Recent and the switch from the group's snapshot.
#[test]
fn a_restored_device_reads_recent_and_the_switch_from_the_snapshot() {
    let a = DevicesList::new(1);
    a.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
    let restored = DevicesList::from_snapshot(9, &a.snapshot().unwrap()).unwrap();
    assert_eq!(restored.recent(), a.recent());
    a.set_recent_on(false, UnixMillis::new(T0 + 1)).unwrap();
    let restored = DevicesList::from_snapshot(9, &a.snapshot().unwrap()).unwrap();
    assert!(!restored.recent_on());
}

/// The golden `devices_list_v1_recent.loro` (regenerate with `UPDATE_C3_FIXTURES=1`): format 1
/// with Recent; the reader of c2 (devices, workspaces, summaries) reads it unchanged, and a list
/// written before c3 has no Recent and reads as on.
#[test]
fn golden_devices_list_v1_recent() {
    let path = fixture("devices_list_v1_recent.loro");
    if std::env::var_os("UPDATE_C3_FIXTURES").is_some() {
        let list = DevicesList::new(1);
        list.set_label(A, "Workshop").unwrap();
        list.switch_workspace(W1, "Box job", true).unwrap();
        list.record_opening(&opening(D1, W1, T0, "Lid")).unwrap();
        list.record_opening(&opening(D2, W1, T0 + 1_000, "Side"))
            .unwrap();
        list.remove_recent(D2).unwrap();
        list.record_opening(&opening(D3, W1, T0 + 2_000, "Base"))
            .unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(DEVICES_LIST_FORMAT_VERSION, 1);
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    assert_eq!(list.label(&A).as_deref(), Some("Workshop"));
    assert_eq!(list.switched_on(), vec![W1]);
    assert_eq!(list.summaries(), Vec::new());
    assert_eq!(documents(&list), vec![D3, D1]);
    assert_eq!(list.recent()[1], opening(D1, W1, T0, "Lid"));
    assert!(list.recent_on());
    // A device that reads the golden takes the later changes of a c3 device (no newer format
    // is written, so a c2 device's check passes too).
    let other = DevicesList::from_snapshot(8, &bytes).unwrap();
    other
        .record_opening(&opening(D2, W1, T0 + 3_000, "Side"))
        .unwrap();
    list.import_updates(&other.export_updates(&list.version()).unwrap())
        .unwrap();
    assert_eq!(documents(&list), vec![D2, D3, D1]);
}
