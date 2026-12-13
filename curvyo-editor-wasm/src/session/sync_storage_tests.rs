//! A shared workspace at its server quota and deleted on the server (`specs/yccg-cloud`
//! criteria 11, 12 and 16, plan task Q5), through the in-process relay: the Share tab's view
//! carries the use, the full state and the deletion, and nothing local is lost.

use curvyo_sync_core::{Bytes, Quotas, RoomId, SessionError};
use curvyo_ui_core::cloud_storage_text as texts;
use serde_json::Value;

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::{seeds, view};
use super::workspace_sync_tests::{WORKSPACE, joined, objects, open_document};

fn used(net: &super::sync_test_support::Net) -> u64 {
    net.relay.room(&RoomId(WORKSPACE)).unwrap().stored_bytes().0
}

fn storage(session: &super::Session) -> Value {
    view(session)["workspace"]["storage"].clone()
}

/// Criterion 11: the use is the tooltip words, a writer at the quota sees the full state and
/// the alert and keeps its edit, and a raised quota clears both without a reconnect.
#[test]
fn a_full_workspace_shows_its_state_and_a_raised_quota_clears_it() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    let room = used(&net) + 200;
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: None,
    });
    net.run_ticking(61_000);
    assert_eq!(
        storage(net.s(a))["description"],
        texts::usage_description(used(&net), room)
    );
    for n in 0..30 {
        draw_rect(
            net.s(a),
            (f64::from(n) * 12.0, 0.0),
            (f64::from(n) * 12.0 + 10.0, 10.0),
        );
    }
    net.run(2_000);
    let shown = view(net.s(a));
    assert_eq!(shown["workspace"]["headerLine"], "Server full");
    assert!(
        shown["stateLine"]
            .as_str()
            .unwrap()
            .starts_with("Server full, "),
        "{}",
        shown["stateLine"]
    );
    assert_eq!(
        shown["workspace"]["storage"]["alert"],
        texts::full_alert("Box job", room)
    );
    assert_eq!(objects(net.s(a)), 31, "the edit stays on this device");

    net.relay.set_quotas(Quotas {
        room: Bytes(2_000_000_000),
        total: None,
    });
    net.run_ticking(125_000);
    let shown = view(net.s(a));
    assert_eq!(shown["workspace"]["storage"]["alert"], "");
    assert_eq!(shown["workspace"]["headerLine"], "Shared, 2 people");
    assert_eq!(shown["state"], "connected");
}

/// Criterion 12: an admin deletes; both devices end, keep their documents, and the one that asked
/// goes local at once while the other gets the alert. A member cannot ask.
#[test]
fn an_admin_deletes_the_room_and_every_device_keeps_its_copy() {
    let (mut net, a, b, _) = joined();
    let before = (objects(net.s(a)), objects(net.s(b)));
    let va = view(net.s(a));
    assert_eq!(va["workspace"]["delete"]["admin"], true);
    assert_eq!(va["workspace"]["delete"]["blocker"], "");
    let vb = view(net.s(b));
    assert_eq!(
        vb["workspace"]["delete"]["blocker"],
        texts::ONLY_ADMIN,
        "a member sees the reason"
    );
    assert_eq!(net.s(b).delete_from_server(), Err(SessionError::NotAdmin));

    net.s(a).delete_from_server().unwrap();
    assert_eq!(view(net.s(a))["workspace"]["delete"]["deleting"], true);
    net.pump();
    net.run(1_000);

    let va = view(net.s(a));
    assert_eq!(va["ended"], "deleted");
    assert_eq!(va["deleted"]["requested"], true);
    assert_eq!(va["workspace"]["headerLine"], texts::DELETED_STATE);
    let vb = view(net.s(b));
    assert_eq!(vb["deleted"]["requested"], false);
    assert_eq!(vb["deleted"]["alert"], texts::deleted_alert("Box job"));
    assert!(net.relay.room(&RoomId(WORKSPACE)).is_none());
    assert!(net.relay.tombstoned(&RoomId(WORKSPACE)));
    assert_eq!(before, (objects(net.s(a)), objects(net.s(b))));
    let notices: Vec<(String, bool)> = std::iter::from_fn(|| net.s(b).take_sync_notice()).collect();
    assert!(notices.contains(&(texts::deleted_alert("Box job"), true)));

    // OK: the link is dropped and the workspace is local; nothing reconnects.
    net.s(b).drop_ended_link();
    assert_eq!(view(net.s(b))["shared"], false);
    assert_eq!(view(net.s(b))["workspace"], Value::Null);
}

/// Criterion 12: a device that was offline learns of the deletion on its next connect.
#[test]
fn an_offline_device_learns_of_the_deletion_when_it_connects() {
    let (mut net, a, b, _) = joined();
    net.set_link(b, false);
    net.s(a).delete_from_server().unwrap();
    net.pump();
    net.run(1_000);
    assert_ne!(view(net.s(b))["ended"], "deleted");
    net.set_link(b, true);
    net.run(30_000);
    let vb = view(net.s(b));
    assert_eq!(vb["ended"], "deleted");
    assert_eq!(vb["deleted"]["alert"], texts::deleted_alert("Box job"));
}

/// Tester observation, a4 review: a device that tries to join with an invite of a room the
/// server deleted since never had that workspace, so it is told the invite cannot be used, and
/// neither the "was deleted on the server" alert nor its canvas notice (which promise a local
/// copy) reach it.
#[test]
fn a_joiner_of_a_deleted_room_is_not_told_its_copy_stays() {
    let (mut net, a, _, _) = joined();
    let now = net.now;
    let (link, _) = net.s(a).create_invite(24 * 3600, now).unwrap();
    net.pump();
    net.s(a).delete_from_server().unwrap();
    net.pump();
    net.run(1_000);
    let c = net.add(Session::new(0xc2));
    net.s(c)
        .join_workspace(&link, "Cleo", "Box job", &seeds(3, 0), now)
        .unwrap();
    net.pump();
    net.run(2_000);
    let vc = view(net.s(c));
    assert_eq!(vc["ended"], "refused");
    assert_eq!(
        vc["deleted"],
        Value::Null,
        "no deleted alert for a copy it never had"
    );
    let notices: Vec<(String, bool)> = std::iter::from_fn(|| net.s(c).take_sync_notice()).collect();
    assert!(
        notices
            .iter()
            .all(|(text, _)| !text.contains("was deleted")),
        "{notices:?}"
    );
}

/// a4 UX review, observation 2: the first write that hits the limit shows the full state at
/// once, also when it is a picture (an asset push before the update).
#[test]
fn the_first_refused_picture_shows_the_full_alert_at_once() {
    let (mut net, a, _, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    net.run(200);
    let room = used(&net) + 200;
    net.relay.set_quotas(Quotas {
        room: Bytes(room),
        total: None,
    });
    net.run_ticking(61_000);
    let png = include_bytes!("../../../curvyo-image-core/tests/fixtures/images/png_rgba_8.png");
    net.s(a).import_begin_from(super::ImportOrigin::Paste, None);
    net.s(a).import_add(png, "");
    net.s(a).import_finish(false);
    net.run(2_000);
    assert_eq!(
        storage(net.s(a))["alert"],
        texts::full_alert("Box job", room),
        "a state of the room as the first refusal"
    );
    // It stays while the room stays full: a `Usage` that fits the smallest waiting push (the
    // update) must not lift the state while the picture ahead of it still does not fit.
    let mut absent = 0;
    for _ in 0..130 {
        net.run_ticking(1_000);
        if storage(net.s(a))["alert"] == "" {
            absent += 1;
        }
    }
    assert_eq!(absent, 0, "the alert flickered");
}
