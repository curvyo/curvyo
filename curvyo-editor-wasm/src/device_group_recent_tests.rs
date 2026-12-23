//! `specs/yccg-cloud` c3 on the device group: an opening is in the local list at once and
//! reaches the other device within the coalescer's window (criterion 49 b); Remove, Clear list
//! and Off reach it at once (criterion 50); an entry written by a device that had not seen Off
//! is deleted by the one that finds it.

use curvyo_document_core::{RecentEntry, SUMMARY_EXPORT_WINDOW_MS, UnixMillis};
use curvyo_sync_core::Millis;

use super::DeviceGroupGlue;
use super::tests::{Net, ROOM, SERVER, identity, seeds};

const WS: [u8; 16] = [0x31; 16];
const D1: [u8; 16] = [0xd1; 16];
const D2: [u8; 16] = [0xd2; 16];

fn opening(document: [u8; 16]) -> RecentEntry {
    RecentEntry {
        document,
        workspace: WS,
        at: UnixMillis::new(0),
        name: "Lid".to_owned(),
        folders: vec!["Sides".to_owned()],
    }
}

fn pair() -> (Net, usize, usize) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    net.run(500);
    net.devices[a].0.add_device(identity(2), "Laptop");
    net.run(200);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
    );
    net.run(1_000);
    (net, a, b)
}

fn shown(glue: &DeviceGroupGlue) -> Vec<[u8; 16]> {
    glue.recent().into_iter().map(|e| e.document).collect()
}

/// Criterion 49 b: first here at once, on the other device within 30 s (the 15 s window plus
/// transit); the entry carries the opening's time.
#[test]
fn an_opening_is_first_here_at_once_and_elsewhere_within_the_window() {
    let (mut net, a, b) = pair();
    net.run(SUMMARY_EXPORT_WINDOW_MS as u64 + 1_000);
    let now = Millis(net.now);
    assert!(net.devices[a].0.record_recent_opening(opening(D1), now));
    assert_eq!(shown(&net.devices[a].0), vec![D1], "here at once");
    assert_eq!(
        net.devices[a].0.recent()[0].at,
        UnixMillis::new(i64::try_from(now.0).unwrap())
    );
    net.run(300);
    assert_eq!(shown(&net.devices[b].0), vec![D1], "leading edge");
    // A second opening inside the window is held, then goes out at its end.
    assert!(
        net.devices[a]
            .0
            .record_recent_opening(opening(D2), Millis(net.now))
    );
    net.run(300);
    assert_eq!(shown(&net.devices[b].0), vec![D1], "held");
    net.run(SUMMARY_EXPORT_WINDOW_MS as u64);
    assert_eq!(shown(&net.devices[b].0), vec![D2, D1], "within 30 s");
}

/// UX review of c2/c3, M3: openings bound quicker than the host's look keep their own times,
/// so Recent shows them newest first, never in the order of their ids.
#[test]
fn openings_recorded_together_keep_the_time_of_their_binding() {
    let (mut net, a, _b) = pair();
    let now = Millis(net.now);
    let at = |ms: u64| UnixMillis::new(i64::try_from(ms).unwrap());
    let mut first = opening(D1);
    first.at = at(now.0 - 900);
    let mut second = opening(D2);
    second.at = at(now.0 - 500);
    assert!(net.devices[a].0.record_recent_opening(first, now));
    assert!(net.devices[a].0.record_recent_opening(second, now));
    assert_eq!(shown(&net.devices[a].0), vec![D2, D1]);
    assert_eq!(net.devices[a].0.recent()[1].at, at(now.0 - 900));
}

/// Criterion 50 a, b: Remove and Clear list leave the list here and go out at once.
#[test]
fn remove_and_clear_list_go_out_at_once() {
    let (mut net, a, b) = pair();
    net.devices[a]
        .0
        .record_recent_opening(opening(D1), Millis(net.now));
    net.run(100);
    net.devices[a]
        .0
        .record_recent_opening(opening(D2), Millis(net.now));
    net.run(SUMMARY_EXPORT_WINDOW_MS as u64 + 500);
    assert_eq!(shown(&net.devices[b].0), vec![D2, D1]);
    assert!(net.devices[b].0.remove_recent(D2, Millis(net.now)));
    assert_eq!(shown(&net.devices[b].0), vec![D1]);
    net.run(300);
    assert_eq!(
        shown(&net.devices[a].0),
        vec![D1],
        "at once, not after 15 s"
    );
    assert!(net.devices[a].0.clear_recent(Millis(net.now)));
    net.run(300);
    assert_eq!(net.devices[b].0.recent(), Vec::new());
}

/// Criterion 50 c: Off empties Recent everywhere and nothing writes; the device that finds an
/// entry written before its writer saw the switch deletes it; on again starts empty.
#[test]
fn off_empties_recent_everywhere_and_the_finder_deletes_a_late_entry() {
    let (mut net, a, b) = pair();
    assert!(net.devices[a].0.keep_recent(), "on by default");
    net.devices[a]
        .0
        .record_recent_opening(opening(D1), Millis(net.now));
    net.run(300);
    // `b` goes offline, writes one more, and comes back after `a` switched off.
    net.devices[b].0.disconnected(Millis(net.now));
    net.devices[b]
        .0
        .record_recent_opening(opening(D2), Millis(net.now));
    assert!(net.devices[a].0.set_keep_recent(false, Millis(net.now)));
    assert!(
        !net.devices[a]
            .0
            .record_recent_opening(opening(D1), Millis(net.now + 1)),
        "nothing writes while off"
    );
    net.run(5_000);
    assert!(!net.devices[b].0.keep_recent());
    for device in [a, b] {
        assert_eq!(net.devices[device].0.recent(), Vec::new());
        assert_eq!(
            net.devices[device].0.list().recent_entries_held(),
            0,
            "the late entry is deleted, not only hidden"
        );
    }
    assert!(net.devices[b].0.set_keep_recent(true, Millis(net.now)));
    net.run(300);
    assert!(net.devices[a].0.keep_recent());
    assert_eq!(
        net.devices[a].0.recent(),
        Vec::new(),
        "on again starts empty"
    );
}
