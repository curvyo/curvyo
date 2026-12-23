//! Acceptance tests of the yccg c3 Recent in the group's devices list (`specs/yccg-cloud`
//! criteria 49, 50, 54 c, 63 and 66 e), through `DevicesList`'s public API only.
//!
//! Written from the specification before the production code was read. Runs against: the pure
//! core (two `DevicesList` replicas that exchange updates), no clock, no server, no I/O.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{DevicesList, RECENT_KEPT, RECENT_REPEAT_MS, RecentEntry, UnixMillis};

const T0: i64 = 1_800_000_000_000;

fn id(n: u16) -> [u8; 16] {
    let mut out = [0_u8; 16];
    out[..2].copy_from_slice(&n.to_be_bytes());
    out[15] = 1;
    out
}

fn open(n: u16, at: i64) -> RecentEntry {
    RecentEntry {
        document: id(n),
        workspace: [9; 16],
        at: UnixMillis::new(at),
        name: format!("Doc {n}"),
        folders: vec!["Sides".to_owned()],
    }
}

/// Brings `to` up to date with `from` (the sealed devices list's sync, both ways by two calls).
fn sync(from: &DevicesList, to: &DevicesList) {
    let bytes = from.export_updates(&to.version()).unwrap();
    to.import_updates(&bytes).unwrap();
}

fn both(a: &DevicesList, b: &DevicesList) {
    sync(a, b);
    sync(b, a);
}

fn names(list: &DevicesList) -> Vec<String> {
    list.recent().into_iter().map(|e| e.name).collect()
}

/// 49: a new group keeps a recent list (on by default) and it starts empty (49 d, 50 c).
#[test]
fn c3_49_a_new_group_has_recent_on_and_empty() {
    let list = DevicesList::new(1);
    assert!(list.recent_on());
    assert_eq!(list.recent(), []);
    assert_eq!(list.recent_entries_held(), 0);
}

/// 49 a to c: entries are newest first and carry name, workspace and folders sealed in the entry.
#[test]
fn c3_49c_entries_are_newest_first_and_carry_name_workspace_and_folders() {
    let list = DevicesList::new(1);
    assert!(list.record_opening(&open(1, T0)).unwrap());
    assert!(list.record_opening(&open(2, T0 + 1_000)).unwrap());
    assert!(list.record_opening(&open(3, T0 + 2_000)).unwrap());
    assert_eq!(names(&list), ["Doc 3", "Doc 2", "Doc 1"]);
    let first = &list.recent()[0];
    assert_eq!(first.workspace, [9; 16]);
    assert_eq!(first.folders, vec!["Sides".to_owned()]);
    assert_eq!(first.at, UnixMillis::new(T0 + 2_000));
}

/// 49 b: opening an older entry again moves it to the front, one entry per document.
#[test]
fn c3_49b_reopening_a_document_moves_it_first_without_a_second_row() {
    let list = DevicesList::new(1);
    list.record_opening(&open(1, T0)).unwrap();
    list.record_opening(&open(2, T0 + 1_000)).unwrap();
    // Doc 1 is not first: written at once, however soon.
    assert!(list.record_opening(&open(1, T0 + 1_500)).unwrap());
    assert_eq!(names(&list), ["Doc 1", "Doc 2"]);
}

/// 49 b: repeated openings of the entry already first are written at most once per 60 s
/// (Proposal); the limit is exactly the constant and the boundary is exclusive.
#[test]
fn c3_49b_the_first_entry_is_rewritten_at_most_once_per_60_s() {
    assert_eq!(RECENT_REPEAT_MS, 60_000);
    let list = DevicesList::new(1);
    assert!(list.record_opening(&open(1, T0)).unwrap());
    assert!(!list.record_opening(&open(1, T0 + 1)).unwrap());
    assert!(!list.record_opening(&open(1, T0 + 59_999)).unwrap());
    assert_eq!(list.recent()[0].at, UnixMillis::new(T0), "nothing written");
    assert!(list.record_opening(&open(1, T0 + 60_000)).unwrap());
    assert_eq!(list.recent()[0].at, UnixMillis::new(T0 + 60_000));
}

/// 49 c: the newest 50 are kept, older ones are dropped (the entry map never grows past 50).
#[test]
fn c3_49c_the_newest_50_are_kept_and_older_ones_are_dropped() {
    assert_eq!(RECENT_KEPT, 50);
    let list = DevicesList::new(1);
    for n in 0..60_u16 {
        list.record_opening(&open(n, T0 + i64::from(n) * 1_000))
            .unwrap();
    }
    assert_eq!(list.recent_entries_held(), 50);
    let shown = list.recent();
    assert_eq!(shown.len(), 50);
    assert_eq!(shown[0].name, "Doc 59");
    assert_eq!(shown[49].name, "Doc 10");
    assert!(!names(&list).contains(&"Doc 9".to_owned()));
}

/// 49: the same entries on every device of the group, and equal ordering (ties by id).
#[test]
fn c3_49_every_device_of_the_group_holds_the_same_entries_in_the_same_order() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    a.record_opening(&open(1, T0)).unwrap();
    both(&a, &b);
    b.record_opening(&open(2, T0 + 5_000)).unwrap();
    a.record_opening(&open(3, T0 + 5_000)).unwrap(); // same time as Doc 2
    both(&a, &b);
    assert_eq!(a.recent(), b.recent());
    assert_eq!(a.recent().len(), 3);
    // Same time: the smaller document id first, on both.
    assert_eq!(names(&a)[..2], ["Doc 2", "Doc 3"]);
}

/// 49 and 56: two devices open different documents at once, nothing is lost.
#[test]
fn c3_49_concurrent_openings_on_two_devices_both_survive() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    a.record_opening(&open(1, T0)).unwrap();
    b.record_opening(&open(2, T0 + 100)).unwrap();
    both(&a, &b);
    assert_eq!(names(&a), ["Doc 2", "Doc 1"]);
    assert_eq!(names(&b), ["Doc 2", "Doc 1"]);
}

/// 50 a: Remove takes one entry off on this device and on the other after a sync; no other entry.
#[test]
fn c3_50a_remove_takes_one_entry_off_every_device() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    a.record_opening(&open(1, T0)).unwrap();
    a.record_opening(&open(2, T0 + 1_000)).unwrap();
    both(&a, &b);
    assert!(b.remove_recent(id(1)).unwrap());
    assert!(
        !b.remove_recent(id(1)).unwrap(),
        "a second remove is a no-op"
    );
    assert!(
        !b.remove_recent(id(77)).unwrap(),
        "an unknown entry is a no-op"
    );
    both(&a, &b);
    assert_eq!(names(&a), ["Doc 2"]);
    assert_eq!(names(&b), ["Doc 2"]);
}

/// 50 b: Clear list empties every device at once, touches no document, and later openings show.
#[test]
fn c3_50b_clear_list_empties_all_devices_and_later_openings_appear() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    for n in 0..5_u16 {
        a.record_opening(&open(n, T0 + i64::from(n))).unwrap();
    }
    both(&a, &b);
    assert!(a.clear_recent(UnixMillis::new(T0 + 10_000)).unwrap());
    assert_eq!(a.recent(), []);
    both(&a, &b);
    assert_eq!(b.recent(), [], "empty (and so hidden) on the other device");
    assert!(a.recent_on(), "Clear list does not switch Recent off");
    a.record_opening(&open(1, T0 + 20_000)).unwrap();
    both(&a, &b);
    assert_eq!(names(&b), ["Doc 1"]);
}

/// 50 b: an entry written by a device that had not yet seen the clear, with an older time, stays
/// hidden once the lists meet (entries at or before the clear are not shown).
#[test]
fn c3_50b_an_opening_older_than_a_clear_stays_hidden_after_the_merge() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    a.record_opening(&open(1, T0)).unwrap();
    both(&a, &b);
    a.clear_recent(UnixMillis::new(T0 + 10_000)).unwrap();
    b.record_opening(&open(2, T0 + 5_000)).unwrap(); // b had not seen the clear
    both(&a, &b);
    assert_eq!(a.recent(), []);
    assert_eq!(b.recent(), []);
}

/// 50 c: Off empties on every device, no opening writes anything, a stale entry is deleted by
/// the device that finds it; On again starts empty.
#[test]
fn c3_50c_keep_a_recent_list_off_and_on() {
    let (a, b) = (DevicesList::new(1), DevicesList::new(2));
    a.record_opening(&open(1, T0)).unwrap();
    both(&a, &b);
    assert!(a.set_recent_on(false, UnixMillis::new(T0 + 1_000)).unwrap());
    assert!(
        !a.set_recent_on(false, UnixMillis::new(T0 + 1_001)).unwrap(),
        "unchanged"
    );
    assert!(!a.recent_on());
    assert_eq!(a.recent(), []);
    both(&a, &b);
    assert!(!b.recent_on());
    assert_eq!(b.recent(), []);

    // Off: an opening writes no entry and no time (the map holds nothing).
    assert!(!b.record_opening(&open(2, T0 + 2_000)).unwrap());
    assert_eq!(b.recent_entries_held(), 0);

    // A device that wrote before it saw Off: the other deletes what it finds.
    let c = DevicesList::new(3);
    sync(&a, &c); // c knows Off, a stale writer d does not:
    let d = DevicesList::new(4);
    d.record_opening(&open(3, T0 + 3_000)).unwrap();
    sync(&d, &a);
    assert_eq!(a.recent(), [], "nothing shows while off");
    assert!(a.drop_recent_while_off().unwrap());
    assert_eq!(a.recent_entries_held(), 0);

    // On again: starts empty.
    assert!(a.set_recent_on(true, UnixMillis::new(T0 + 4_000)).unwrap());
    both(&a, &b);
    assert!(b.recent_on());
    assert_eq!(b.recent(), []);
    assert!(b.record_opening(&open(4, T0 + 5_000)).unwrap());
    assert_eq!(names(&b), ["Doc 4"]);
}

/// 54 c: after clearing site data the restored device reads the same Recent from the snapshot.
#[test]
fn c3_54c_a_device_restored_from_the_group_snapshot_has_the_same_recent_and_switch() {
    let a = DevicesList::new(1);
    a.record_opening(&open(1, T0)).unwrap();
    a.record_opening(&open(2, T0 + 1_000)).unwrap();
    let restored = DevicesList::from_snapshot(7, &a.snapshot().unwrap()).unwrap();
    assert_eq!(restored.recent(), a.recent());
    assert!(restored.recent_on());
    a.set_recent_on(false, UnixMillis::new(T0 + 2_000)).unwrap();
    let restored = DevicesList::from_snapshot(8, &a.snapshot().unwrap()).unwrap();
    assert!(!restored.recent_on(), "the switch has the value it had");
    assert_eq!(restored.recent(), []);
}

/// 49 e: Recent lives in the group's own list; a list of another group never receives it.
#[test]
fn c3_49e_another_group_has_its_own_list() {
    let mine = DevicesList::new(1);
    let friend = DevicesList::new(2);
    mine.record_opening(&open(1, T0)).unwrap();
    assert_eq!(friend.recent(), []);
}

/// Empty edge: names and folders may be empty and an entry still round-trips.
#[test]
fn c3_49_an_entry_with_an_empty_name_and_no_folders_round_trips() {
    let list = DevicesList::new(1);
    let mut entry = open(1, T0);
    entry.name = String::new();
    entry.folders = Vec::new();
    list.record_opening(&entry).unwrap();
    let back = DevicesList::from_snapshot(2, &list.snapshot().unwrap()).unwrap();
    assert_eq!(back.recent(), vec![entry]);
}
