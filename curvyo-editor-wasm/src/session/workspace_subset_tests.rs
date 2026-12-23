//! A workspace link in subset mode (plan C2.2 stage 3): a browser that does not keep the
//! workspace fetches its list and the untagged part, a document on demand, never offline; its
//! stored state per stream is handed out only after that stream's catch-up; a cancel drops what
//! came of the stream; Keep switches to all mode; the list arrives within criterion 47 b's
//! budget of thread CPU time.

use curvyo_sync_core::SessionError;

use super::device_sync_tests::group;
use super::sync_test_support::{SERVER, seeds, thread_cpu};
use super::workspace_subset::HeldStreams;
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, shared_workspace};
use super::{Session, Session as S};

/// A shares the workspace; B, a member of the room, arrives in subset mode holding nothing.
fn subset_member() -> (super::sync_test_support::Net, usize, usize) {
    let (mut net, a, _) = shared_workspace();
    let b = net.add(Session::new(0xb2));
    let now = net.now;
    net.s(a).reconcile_workspace(&group(), true).unwrap();
    net.pump();
    assert!(
        net.s(b)
            .join_synced_workspace(SERVER, WORKSPACE, "Box job", "Ben", &seeds(2, 0), now)
    );
    assert!(net.s(b).workspace_use_subset(&HeldStreams::default()));
    net.pump();
    net.run(1_000);
    (net, a, b)
}

fn stored(session: &S) -> (Option<u64>, Vec<([u8; 16], u64)>) {
    session.workspace_stored_streams().expect("a subset link")
}

#[test]
fn a_subset_link_hands_out_stored_cursors_only_after_each_catch_up() {
    let (mut net, _a, b) = subset_member();
    assert!(net.s(b).sync_online());
    let (untagged, streams) = stored(net.s(b));
    assert!(untagged.is_some(), "the untagged part's catch-up ended");
    assert_eq!(
        streams.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        vec![WORKSPACE],
        "the list only: no document was asked for"
    );
    assert!(net.s(b).workspace_fetch_progress(LID).is_none());
    net.s(b).workspace_fetch_document(LID, 0).unwrap();
    net.pump();
    net.run(200);
    let shown = net.s(b).workspace_fetch_progress(LID).unwrap();
    assert!(shown.done);
    let (_, streams) = stored(net.s(b));
    assert!(streams.iter().any(|(s, _)| *s == LID));
    assert!(!streams.iter().any(|(s, _)| *s == LEFT));
}

#[test]
fn a_press_offline_fetches_and_queues_nothing() {
    let (mut net, _a, b) = subset_member();
    net.set_link(b, false);
    net.run(6_000);
    assert!(!net.s(b).sync_online());
    assert_eq!(
        net.s(b).workspace_fetch_document(LEFT, 0),
        Err(SessionError::Offline)
    );
    net.set_link(b, true);
    net.run(15_000);
    assert!(net.s(b).sync_online());
    assert!(
        net.s(b).workspace_fetch_progress(LEFT).is_none(),
        "the press while offline is not fetched later"
    );
}

#[test]
fn a_cancel_drops_the_stream_and_keep_switches_to_all_mode() {
    let (mut net, _a, b) = subset_member();
    net.s(b).workspace_fetch_document(LEFT, 0).unwrap();
    net.s(b).workspace_cancel_document(LEFT);
    net.pump();
    net.run(15_000);
    assert!(net.s(b).sync_online());
    assert!(net.s(b).workspace_fetch_progress(LEFT).is_none());
    let (_, streams) = stored(net.s(b));
    assert!(!streams.iter().any(|(s, _)| *s == LEFT));
    // Keep: the whole room in all mode; no stored state per stream is handed out then.
    assert!(net.s(b).workspace_keep(true, &HeldStreams::default()));
    net.pump();
    net.run(15_000);
    assert!(net.s(b).sync_online());
    assert!(net.s(b).workspace_stored_streams().is_none());
    assert!(net.s(b).workspace_keep(false, &HeldStreams::default()));
    net.pump();
    net.run(15_000);
    assert!(net.s(b).workspace_stored_streams().is_some());
}

/// Criterion 47 b: the page's own work from the press to the list is within 2 s of thread CPU
/// time (here the whole subset start: admission, the untagged part and the list).
#[test]
fn criterion_47_the_list_arrives_within_its_cpu_budget() {
    let (mut net, a, _) = shared_workspace();
    let b = net.add(Session::new(0xb2));
    net.s(a).reconcile_workspace(&group(), true).unwrap();
    net.pump();
    let spent = thread_cpu(|| {
        let now = net.now;
        net.s(b)
            .join_synced_workspace(SERVER, WORKSPACE, "Box job", "Ben", &seeds(2, 0), now);
        net.s(b).workspace_use_subset(&HeldStreams::default());
        net.pump();
        net.run(500);
    });
    assert!(net.s(b).sync_online());
    assert!(
        spent < std::time::Duration::from_secs(2),
        "{spent:?} of thread CPU time"
    );
}

#[test]
fn the_room_known_tagged_is_handed_out_and_taken_back() {
    let (mut net, _a, b) = subset_member();
    assert!(
        net.s(b).workspace_room_tagged(),
        "a room made by a version 5 device"
    );
    let mut fresh = Session::new(0xb3);
    assert!(!fresh.workspace_room_tagged());
    assert!(
        !fresh.workspace_assume_tagged(),
        "no workspace link, nothing taken"
    );
    assert!(net.s(b).workspace_assume_tagged());
}

/// ux-notes 20.2: in subset mode a listed document without its file is away (no `Write` step,
/// nothing fetched for it); once it is asked for it is written like any arriving document.
#[test]
fn documents_not_here_are_away_until_asked_for() {
    let (mut net, _a, b) = subset_member();
    let empty = super::workspace_tree::DiskScan::default();
    let mut stamp = || curvyo_document_core::Created {
        at: 1_800_000_000,
        id: [9; 16],
    };
    assert!(
        !matches!(
            net.s(b).own_state(false),
            super::device_facts::OwnState::Receiving { .. }
        ),
        "a subset link is never receiving the workspace whole"
    );
    let answer = net.s(b).workspace_disk_plan(&empty, &mut stamp).unwrap();
    let away: Vec<[u8; 16]> = answer.away.iter().map(|a| a.document).collect();
    assert!(away.contains(&LID) && away.contains(&LEFT));
    assert!(
        !answer
            .steps
            .iter()
            .any(|s| matches!(s, super::workspace_tree::DiskStep::Write { .. })),
        "nothing is written for a document that is not here"
    );
    net.s(b).workspace_fetch_document(LID, 0).unwrap();
    let answer = net.s(b).workspace_disk_plan(&empty, &mut stamp).unwrap();
    assert!(!answer.away.iter().any(|a| a.document == LID));
    assert!(answer.away.iter().any(|a| a.document == LEFT));
    assert!(answer.steps.iter().any(
        |s| matches!(s, super::workspace_tree::DiskStep::Write { document, .. } if *document == LID)
    ));
}

/// c2 fault 1 a: a document whose file is here carries the list's time in the plan, which a
/// browser's row shows in place of when the file arrived.
#[test]
fn a_document_here_carries_the_lists_time() {
    let (mut net, _a, b) = subset_member();
    let scan = super::workspace_tree::DiskScan {
        folders: vec![vec!["Sides".to_owned()]],
        documents: vec![curvyo_document_core::ScannedDocument {
            path: vec!["Lid.curvyo".to_owned()],
            document: Some(LID),
        }],
        known: std::collections::HashMap::new(),
    };
    let mut stamp = || curvyo_document_core::Created {
        at: 1_800_000_000,
        id: [9; 16],
    };
    let channel = net.s(b).workspace_channel_mut().unwrap();
    let node = channel
        .list
        .entries()
        .into_iter()
        .find(|e| e.document == Some(LID))
        .unwrap()
        .node;
    let saved = 1_799_000_000_000;
    channel
        .list
        .set_document_summary(
            node,
            curvyo_document_core::DocumentSummary {
                modified: curvyo_document_core::UnixMillis::new(saved),
                bytes: curvyo_document_core::ByteCount(1_000),
                pages: 1,
            },
        )
        .unwrap();
    let answer = net.s(b).workspace_disk_plan(&scan, &mut stamp).unwrap();
    assert_eq!(answer.times, vec![(vec!["Lid.curvyo".to_owned()], saved)]);
}

/// The documents whose records the host's writer got from `session`, each reported written.
fn drain(session: &mut S) -> std::collections::BTreeSet<[u8; 16]> {
    let mut got = std::collections::BTreeSet::new();
    loop {
        let items = session.take_background();
        if items.is_empty() {
            return got;
        }
        for item in items {
            got.insert(item.document);
            session.background_written(item.document, item.seq);
        }
    }
}

/// c2 fault 1 c: Keep on this device ends with every document of the list here, also one that
/// was evicted after an earlier Keep moved the marker's cursor past all of its records.
#[test]
fn keep_brings_back_a_document_evicted_after_an_earlier_keep() {
    let (mut net, a, b) = subset_member();
    // A later change of the list: the room has a record after every document's snapshot.
    net.s(a)
        .workspace_list_edit(
            super::workspace_tree::ListEdit::CreateFolder {
                path: vec!["Spare".to_owned()],
            },
            curvyo_document_core::Created {
                at: 1_800_000_100,
                id: [5; 16],
            },
        )
        .unwrap();
    net.run(3_000);
    assert!(net.s(b).workspace_keep(true, &HeldStreams::default()));
    net.pump();
    net.run(15_000);
    let first = drain(net.s(b));
    assert!(first.contains(&LID) && first.contains(&LEFT), "{first:?}");
    net.run(1_000);
    assert!(net.s(b).take_workspace_marker().is_some());
    let cursor = net.s(b).workspace_channel().unwrap().marker_cursor;
    assert!(cursor > 0, "the kept link moved the marker's cursor");
    // Keep off: every whole file is stored at the marker's cursor; then LEFT is evicted.
    let held = HeldStreams {
        untagged: cursor,
        streams: vec![(WORKSPACE, cursor), (LID, cursor)],
        here: vec![LID],
    };
    assert!(net.s(b).workspace_keep(false, &held));
    net.pump();
    net.run(15_000);
    drain(net.s(b));
    assert!(net.s(b).workspace_keep(true, &held));
    assert_eq!(
        net.s(b).own_state(false),
        super::device_facts::OwnState::Receiving { done: 1, total: 2 },
        "a kept workspace counts the documents still to come (54 a)"
    );
    net.pump();
    net.run(15_000);
    let again = drain(net.s(b));
    net.run(15_000);
    let again: std::collections::BTreeSet<_> = again.union(&drain(net.s(b))).copied().collect();
    assert!(
        again.contains(&LEFT),
        "the evicted document came back: {again:?}"
    );
    assert!(
        net.s(b).workspace_stored_streams().is_none(),
        "a kept link ends in all mode"
    );
}

/// c2 fault 1 e: once the room is reachable again a subset link is online within the
/// reconnect's backoff (at most 10 s plus its jitter), so "Not available offline" leaves then.
#[test]
fn a_subset_link_is_online_again_within_the_backoff() {
    let (mut net, _a, b) = subset_member();
    net.s(b).workspace_fetch_document(LID, 0).unwrap();
    net.pump();
    net.run(1_000);
    net.set_link(b, false);
    net.run(60_000);
    assert!(!net.s(b).sync_online());
    net.set_link(b, true);
    let mut waited = 0;
    while !net.s(b).sync_online() && waited < 60_000 {
        net.run(100);
        waited += 100;
    }
    assert!(waited <= 12_500, "online again after {waited} ms");
}

/// Architect review 2 of c2, must 4: Keep pressed in subset mode while a document is still
/// being received (its file is written before its catch-up ends, so the host lists it `here`)
/// fetches that document from 0 like every listed document without a stored stream; `here`
/// counts only for a workspace that was already kept (a start in all mode).
#[test]
fn keep_while_a_document_is_received_brings_it_whole() {
    let (mut net, a, b) = subset_member();
    net.s(a)
        .workspace_list_edit(
            super::workspace_tree::ListEdit::CreateFolder {
                path: vec!["Spare".to_owned()],
            },
            curvyo_document_core::Created {
                at: 1_800_000_100,
                id: [5; 16],
            },
        )
        .unwrap();
    net.run(3_000);
    // An earlier Keep moved the marker's cursor past every record; Keep off stored LID only.
    assert!(net.s(b).workspace_keep(true, &HeldStreams::default()));
    net.pump();
    net.run(15_000);
    drain(net.s(b));
    net.run(1_000);
    assert!(net.s(b).take_workspace_marker().is_some());
    let cursor = net.s(b).workspace_channel().unwrap().marker_cursor;
    assert!(cursor > 0);
    let held = HeldStreams {
        untagged: cursor,
        streams: vec![(WORKSPACE, cursor), (LID, cursor)],
        here: vec![LID],
    };
    assert!(net.s(b).workspace_keep(false, &held));
    net.pump();
    net.run(15_000);
    drain(net.s(b));
    // LEFT was evicted; it is pressed and Keep comes before its catch-up ended, its file here.
    net.s(b).workspace_fetch_document(LEFT, 0).unwrap();
    let receiving = HeldStreams {
        here: vec![LID, LEFT],
        ..held
    };
    assert!(net.s(b).workspace_keep(true, &receiving));
    assert_eq!(
        net.s(b).own_state(false),
        super::device_facts::OwnState::Receiving { done: 1, total: 2 },
        "LEFT still to come"
    );
    net.pump();
    net.run(15_000);
    let mut got = drain(net.s(b));
    net.run(15_000);
    got.extend(drain(net.s(b)));
    assert!(got.contains(&LEFT), "LEFT arrived whole: {got:?}");
    assert!(net.s(b).workspace_stored_streams().is_none(), "all mode");
}

/// Architect review 3 of c2, should 1: Keep pressed on a link whose relay then answers only
/// protocol 4 reads the room whole; its catch-up ends Keep's fetch and the link is in all mode
/// from then on, so a later upgraded relay does not make it a subset link again.
#[test]
fn keep_on_a_link_that_falls_back_ends_in_all_mode() {
    let (mut net, _a, b) = subset_member();
    assert!(net.s(b).sync_online());
    net.refuse5 = Some(b);
    assert!(net.s(b).workspace_keep(true, &HeldStreams::default()));
    assert!(
        !net.s(b).workspace_channel().unwrap().keep_fetch.is_empty(),
        "pressed while the relay spoke protocol 5"
    );
    net.pump();
    net.run(15_000);
    assert!(net.s(b).sync_online());
    assert!(
        !net.s(b).sync.as_ref().unwrap().client.is_subset(),
        "fell back"
    );
    assert!(
        net.s(b).workspace_channel().unwrap().keep_fetch.is_empty(),
        "the catch-up from 0 ended Keep's fetch"
    );
    assert!(
        net.s(b)
            .sync
            .as_ref()
            .unwrap()
            .client
            .fetched_streams()
            .is_empty(),
        "the link was put in all mode, not left asking for a subset"
    );
    assert!(
        net.s(b).workspace_channel().unwrap().received.is_none(),
        "no \"Receiving n of m\" left"
    );
    // The relay is upgraded: it refuses the tagged room's protocol 4 `Hello` after the `Proof`,
    // the link asks again in protocol 5 and stays in all mode.
    net.refuse5 = None;
    net.set_link(b, false);
    net.run(6_000);
    net.set_link(b, true);
    net.run(30_000);
    assert!(net.s(b).sync_online());
    assert!(
        net.s(b).workspace_stored_streams().is_none(),
        "a kept link in all mode"
    );
}
