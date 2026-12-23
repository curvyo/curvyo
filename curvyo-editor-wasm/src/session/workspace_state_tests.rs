//! The one sync state (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision 5, S7): "In sync"
//! only when settled; a push waiting for its answer, a full room and an unswept link say so.

use curvyo_sync_core::{Bytes, Quotas, RoomId};

use super::align_test_support::draw_rect;
use super::device_facts::OwnState;
use super::sync_test_support::{Net, view};
use super::workspace_sync_tests::{WORKSPACE, joined, open_document};

/// The page's writer and sweep of device `i`, its files being up to date: the records waiting
/// for files are written, then every due document is swept.
pub(super) fn sweep_all(net: &mut Net, i: usize) {
    for item in net.s(i).take_background() {
        net.s(i).background_written(item.document, item.seq);
    }
    for (id, _) in net.s(i).workspace_sweep_due() {
        net.s(i).workspace_swept(id);
    }
}

fn state(net: &mut Net, i: usize) -> OwnState {
    let group = super::device_sync_tests::group();
    net.s(i).device_facts(&group, true).unwrap().state
}

#[test]
fn a_push_waiting_for_its_answer_is_syncing_never_in_sync() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(500);
    sweep_all(&mut net, a);
    net.run(100);
    assert_eq!(state(&mut net, a), OwnState::InSync);
    assert_eq!(view(net.s(a))["workspace"]["settled"], true);
    net.delay = Some((a, 2_000));
    draw_rect(net.s(a), (50.0, 50.0), (60.0, 60.0));
    net.run(500);
    assert!(
        matches!(state(&mut net, a), OwnState::Syncing { .. }),
        "{:?}",
        state(&mut net, a)
    );
    assert_eq!(view(net.s(a))["workspace"]["settled"], false);
    net.run(3_000);
    assert_eq!(state(&mut net, a), OwnState::InSync);
}

#[test]
fn a_full_room_counts_the_documents_waiting() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    sweep_all(&mut net, a);
    let used = net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0;
    net.relay.set_quotas(Quotas {
        room: Bytes(used + 200),
        total: None,
    });
    net.run_ticking(61_000);
    for n in 0..30 {
        draw_rect(
            net.s(a),
            (f64::from(n) * 12.0, 0.0),
            (f64::from(n) * 12.0 + 10.0, 10.0),
        );
    }
    net.run(2_000);
    assert_eq!(state(&mut net, a), OwnState::Full { waiting: 1 });
    assert_eq!(net.s(a).workspace_waiting(), 1, "one document");
}

#[test]
fn an_unswept_link_after_a_resume_is_syncing_until_swept() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(500);
    let files = super::sync_test_support::kept(&mut net, a);
    net.set_link(a, false);
    net.set_link(a, true);
    let reopened = super::sync_test_support::reopen(
        &net,
        0xa9,
        files,
        "Anna",
        &super::sync_test_support::seeds(1, 3),
    );
    net.devices[a] = super::sync_test_support::Device {
        session: reopened,
        conn: None,
        link_up: true,
        connects: 0,
    };
    net.pump();
    net.run(3_000);
    assert_eq!(
        state(&mut net, a),
        OwnState::Syncing { done: 1, total: 2 },
        "the open document is done, the other one not swept"
    );
    sweep_all(&mut net, a);
    net.run(100);
    assert_eq!(state(&mut net, a), OwnState::InSync);
}

/// N41: offline, an edit and its Save (whose registers go into the list) wait as one change of
/// one document, not two **(Proposal)**.
#[test]
fn an_offline_save_waits_as_one_change() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(500);
    sweep_all(&mut net, a);
    net.set_link(a, false);
    let now = net.now;
    net.s(a).sync_disconnected(now);
    net.pump();
    draw_rect(net.s(a), (50.0, 50.0), (60.0, 60.0));
    net.run(300);
    assert_eq!(net.s(a).workspace_waiting(), 1);
    net.s(a).pack_for_save().unwrap();
    net.s(a).mark_saved();
    net.s(a)
        .workspace_record_save(
            curvyo_document_core::ByteCount(1_000),
            curvyo_document_core::UnixMillis::new(1_800_000_000_000),
        )
        .unwrap();
    net.run(300);
    assert_eq!(
        net.s(a).workspace_waiting(),
        1,
        "one document, its save included"
    );
}

/// Criterion 41 e: a workspace room that refuses this build (`Refused{protocol}`) puts the link in
/// the state "Needs a newer Curvyo", above Offline, and the open document stays as it was.
#[test]
fn a_room_refusing_this_build_needs_a_newer_curvyo() {
    use curvyo_sync_core::{RefusalReason, SessionEvent};
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    let before = net.s(a).document.export_json().unwrap();
    net.set_link(a, false);
    let link = net.s(a).sync.as_mut().unwrap();
    link.cloud
        .event(&SessionEvent::Refused(RefusalReason::Protocol));
    assert_eq!(state(&mut net, a), OwnState::NeedsNewer);
    assert_eq!(
        view(net.s(a))["access"]["word"],
        "Needs a newer Curvyo",
        "{}",
        view(net.s(a))["access"]
    );
    assert_eq!(net.s(a).document.export_json().unwrap(), before);
}
