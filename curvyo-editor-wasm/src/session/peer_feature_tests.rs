//! ADR dqvc, Sync, option A: the feature list of a shared document travels with the presence and
//! the snapshot, so a session that joined earlier learns that a peer now uses a feature it does
//! not know (`docs/guides/format-features.md`). Two sessions on one relay.

#![allow(clippy::assert_is_empty)]

use std::collections::BTreeMap;

use curvyo_document_core::{FeatureEntry, Level};
use curvyo_ui_core::presence::{PRESENCE_VERSION, PresencePayload};

use super::align_test_support::draw_rect;
use super::sync_test_support::{Net, shared_pair};

fn entry(level: Level) -> FeatureEntry {
    FeatureEntry {
        v: 1,
        level,
        since: "9.0".to_owned(),
    }
}

/// A presence of `peer` as a build that lists `features` sends it, put on the wire from `from`.
fn send_features(net: &mut Net, from: usize, features: BTreeMap<String, FeatureEntry>) {
    let payload = PresencePayload {
        v: PRESENCE_VERSION,
        label: "Anna".to_owned(),
        peer: net.s(from).peer.to_string(),
        tool: "select".to_owned(),
        features,
        ..PresencePayload::default()
    };
    let now = net.now;
    let link = net.s(from).sync.as_mut().unwrap();
    link.client
        .set_presence(serde_json::to_vec(&payload).unwrap(), now);
    net.run(300);
}

fn notices(net: &mut Net, i: usize) -> Vec<String> {
    std::iter::from_fn(|| net.s(i).take_sync_notice())
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn an_unknown_required_feature_in_a_peers_presence_switches_to_view_only() {
    let (mut net, a, b) = shared_pair();
    assert!(!net.s(b).document.is_view_only());
    let _ = notices(&mut net, b);
    send_features(
        &mut net,
        a,
        BTreeMap::from([("future.engine".to_owned(), entry(Level::Required))]),
    );
    let notice = net.s(b).read_only_notice().expect("view only");
    assert_eq!(notice.feature, "future.engine");
    assert_eq!(notice.since.as_deref(), Some("9.0"));
    let text = notices(&mut net, b).join(" ");
    assert!(
        text.contains("future.engine") && text.contains("9.0"),
        "the notice line names feature and since: {text}"
    );
    assert!(net.s(b).pack_for_save().is_err(), "a save is refused");
}

#[test]
fn an_unknown_readonly_feature_switches_to_view_only_and_sends_nothing_further() {
    let (mut net, a, b) = shared_pair();
    send_features(
        &mut net,
        a,
        BTreeMap::from([("future.shape".to_owned(), entry(Level::Readonly))]),
    );
    assert!(net.s(b).document.is_view_only());
    let sent = net.s(b).sync.as_ref().unwrap().exported.clone();
    draw_rect(net.s(b), (50.0, 50.0), (60.0, 60.0));
    net.s(b).sync_export();
    assert_eq!(net.s(b).sync.as_ref().unwrap().exported, sent);
    let before = net.json(a);
    net.run(500);
    assert_eq!(net.json(a), before, "A never sees B's stray write");
    draw_rect(net.s(a), (70.0, 70.0), (80.0, 80.0));
    net.run(500);
    assert_eq!(net.json(a), net.json(b), "updates still arrive in B");
}

#[test]
fn an_unknown_optional_feature_changes_nothing() {
    let (mut net, a, b) = shared_pair();
    let _ = notices(&mut net, b);
    send_features(
        &mut net,
        a,
        BTreeMap::from([("future.hint".to_owned(), entry(Level::Optional))]),
    );
    assert!(!net.s(b).document.is_view_only());
    assert!(notices(&mut net, b).is_empty());
}

#[test]
fn a_peer_without_a_feature_list_means_no_features() {
    let (mut net, _a, b) = shared_pair();
    net.run(500);
    assert!(!net.s(b).document.is_view_only());
    let old: PresencePayload = serde_json::from_str(
        r#"{"v":1,"label":"Old","peer":"7","pointer":null,"selection":[],"tool":"select","drag":null}"#,
    )
    .unwrap();
    assert!(old.features.is_empty());
}

#[test]
fn a_known_feature_in_use_is_sent_and_known_to_the_peer() {
    let (mut net, a, b) = shared_pair();
    net.run(500);
    let own = curvyo_document_core::used_features(&net.s(a).document);
    let sent = net.s(a).sync.as_ref().unwrap().own_features.clone();
    assert_eq!(sent.map(|(_, f)| f), Some(own));
    assert!(!net.s(b).document.is_view_only());
}

#[test]
fn a_snapshot_of_a_peer_with_an_unknown_readonly_feature_switches_to_view_only() {
    let (mut net, _a, b) = shared_pair();
    let file = super::view_only_tests::file_of(
        &net.s(b).document,
        &serde_json::json!({"future.shape": {"v": 1, "level": "readonly", "since": "1.5"}}),
    );
    assert!(net.s(b).merge_snapshot(&file));
    assert_eq!(net.s(b).read_only_notice().unwrap().feature, "future.shape");
}

#[test]
fn a_snapshot_with_an_unknown_required_feature_pauses_without_a_rejection() {
    let (mut net, _a, b) = shared_pair();
    let file = super::view_only_tests::file_of(
        &net.s(b).document,
        &serde_json::json!({"future.engine": {"v": 1, "level": "required", "since": "2.0"}}),
    );
    assert!(net.s(b).merge_snapshot(&file), "not rejected, no resync");
    assert_eq!(
        net.s(b).read_only_notice().unwrap().feature,
        "future.engine"
    );
}

#[test]
fn unsaved_local_edits_keep_the_session_dirty_and_the_notice_says_they_cannot_be_saved() {
    let (mut net, a, b) = shared_pair();
    net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    draw_rect(net.s(b), (50.0, 50.0), (60.0, 60.0));
    assert!(net.s(b).is_dirty());
    let _ = notices(&mut net, b);
    send_features(
        &mut net,
        a,
        BTreeMap::from([("future.shape".to_owned(), entry(Level::Readonly))]),
    );
    assert!(net.s(b).document.is_view_only());
    assert!(net.s(b).is_dirty(), "closing still warns");
    let text = notices(&mut net, b).join(" ");
    assert!(text.contains("unsaved changes cannot be saved"), "{text}");
    assert!(net.s(b).pack_for_save().is_err(), "Save stays refused");
}

#[test]
fn a_clean_session_that_pauses_is_not_dirty() {
    let (mut net, a, b) = shared_pair();
    net.s(b).pack_for_save().unwrap();
    net.s(b).mark_saved();
    send_features(
        &mut net,
        a,
        BTreeMap::from([("future.shape".to_owned(), entry(Level::Readonly))]),
    );
    assert!(!net.s(b).is_dirty());
    assert!(!notices(&mut net, b).join(" ").contains("unsaved"));
}
