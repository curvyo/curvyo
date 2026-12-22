//! New workspace through the page's own glue (`specs/yccg-cloud` c1 criterion 44, `ux-notes.md`
//! 18.10 answer A4, architect review R1 and R4) with the in-memory relay: the words the page
//! reads (`cloud_list_glue`), Cancel's deletion when the link dropped, and the finish at the next
//! start of a workspace whose devices-list entry was never written. The page's own steps
//! (`frontend/src/lib/newWorkspaceFlow.ts`) are the frontend's tests.

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::Role;
use curvyo_sync_core::RoomId;

use super::Session;
use super::device_sync_tests::group;
use super::sync_test_support::{Net, seeds, view};
use super::workspace_summary_tests::{NEW_ROOM, genesis_count, quotas, start_new};
use crate::cloud_list_glue as page;

/// Criterion 44a, A4 step 3: the page reads `waiting` and "not admitted" until the relay stored
/// the first snapshot, then `stored` and "admitted"; a link that never came up says nothing else.
#[test]
fn made_is_read_only_after_the_snapshot_is_stored() {
    let mut net = Net::new();
    let a = start_new(&mut net);
    assert_eq!(page::make_verdict(net.s(a)), "waiting");
    assert!(!net.s(a).workspace_room_admitted());
    net.pump();
    net.run(300);
    assert_eq!(page::make_verdict(net.s(a)), "stored");
    assert!(net.s(a).workspace_room_admitted());

    let mut cut = Net::new();
    let b = cut.add(Session::new(0xc2));
    cut.set_link(b, false);
    let now = cut.now;
    cut.s(b)
        .share_workspace(
            super::sync_test_support::SERVER,
            "Anna",
            "Untitled",
            super::workspace_summary_tests::new_share(NEW_ROOM, [0x92; 16]),
            &seeds(1, 0),
            now,
        )
        .unwrap();
    cut.pump();
    cut.run(2_000);
    assert_eq!(page::make_verdict(cut.s(b)), "waiting");
    assert!(
        !cut.s(b).workspace_room_admitted(),
        "nothing to delete on Cancel"
    );
    assert!(cut.relay.room(&RoomId(NEW_ROOM)).is_none());
}

/// A3 and A4: a full cloud is the page's `cloud-full`; the room was admitted (Cancel deletes it)
/// and Create again on the same session makes no second room.
#[test]
fn a_full_cloud_is_cloud_full_and_the_retry_makes_no_second_room() {
    let mut net = Net::new();
    quotas(&mut net, 2_000_000_000, Some(300));
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert_eq!(page::make_verdict(net.s(a)), "cloud-full");
    assert!(net.s(a).workspace_room_admitted());
    quotas(&mut net, 2_000_000_000, None);
    let now = net.now;
    #[allow(clippy::cast_precision_loss)] // a test clock in ms, far below 2^52
    page::retry_make(net.s(a), now.0 as f64);
    net.pump();
    net.run(500);
    assert_eq!(page::make_verdict(net.s(a)), "stored");
    assert_eq!(genesis_count(&net), 1, "one genesis");
    assert_eq!(net.relay.room_ids().len(), 1, "one room");
}

/// R1: Cancel after admission with the link down: `DeleteRoom` is refused offline, the session
/// dials again, then the room is deleted and the link ends as `deleted`, which is what Cancel
/// waits for before it removes the local records.
#[test]
fn cancel_after_admission_deletes_the_room_after_a_dropped_link() {
    let mut net = Net::new();
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert!(net.s(a).workspace_room_admitted());
    net.set_link(a, false);
    let now = net.now;
    net.s(a).sync_disconnected(now);
    net.run(500);
    assert!(
        net.s(a).workspace_room_admitted(),
        "admitted once stays admitted"
    );
    assert!(
        net.s(a).delete_from_server().is_err(),
        "offline: nothing sent"
    );
    net.set_link(a, true);
    let now = net.now;
    net.s(a).sync_network_back(now);
    net.run(500);
    net.s(a).delete_from_server().unwrap();
    net.pump();
    net.run(300);
    assert!(net.relay.room(&RoomId(NEW_ROOM)).is_none(), "no room left");
    assert_eq!(view(net.s(a))["ended"], "deleted");
}

/// R4 (A4 step 5 at the next start): a made workspace whose devices-list entry was never written
/// is resumed from its marker by its admin, who adds the group's other device; the page then
/// writes the list entry (`lib/heldSweep.ts`).
#[test]
fn a_made_workspace_is_finished_at_the_next_start() {
    let mut net = Net::new();
    let a = start_new(&mut net);
    net.pump();
    net.run(300);
    assert_eq!(page::make_verdict(net.s(a)), "stored");
    let (_, keys) = net.s(a).take_key_update().unwrap_or_default();
    let marker = net.s(a).take_workspace_marker().expect("the marker files");
    // The tab closed here: no reconcile, no devices-list entry.
    net.set_link(a, false);

    let mut restarted = Session::new(0xc3);
    let now = net.now;
    assert!(restarted.resume_workspace(
        &marker.share_json,
        &marker.keyring_log,
        &marker.list,
        "Untitled",
        "Anna",
        keys,
        &seeds(1, 1),
        now,
    ));
    let r = net.add(restarted);
    net.pump();
    net.run(500);
    assert!(net.s(r).sync_online());
    let report = net
        .s(r)
        .reconcile_workspace(&group(), true)
        .expect("this browser is the room's admin");
    assert_eq!(report.written, 1, "the group's other device is added");
    net.pump();
    let b = IdentityKeys::from_entropy(&seeds(2, 0).identity)
        .identity()
        .member;
    let keyring = net.s(r).sync.as_ref().unwrap().client.keyring().unwrap();
    assert_eq!(keyring.role(&b), Some(Role::Admin));
    let summary: serde_json::Value =
        serde_json::from_str(&page::session_summary_json(net.s(r))).unwrap();
    assert_eq!(summary["documents"], 1, "the summary the page then writes");
    assert!(summary["modified"].is_i64() && summary["bytes"].is_u64());
}
