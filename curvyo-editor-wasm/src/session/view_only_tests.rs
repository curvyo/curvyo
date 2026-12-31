//! The core backstop of view only (ADR dqvc decision 3, `docs/guides/format-features.md`, "UX
//! notes: view only and refusal"): while the document carries a read-only notice the session
//! takes no history step, writes no recovery copy, sends no relay update and is never dirty.
//! The editing surfaces are off in the frontend; these tests hold when one is not.

#![allow(clippy::assert_is_empty)]

use curvyo_document_core::{Document, Length, Point, RectBounds, unpack};

use super::Session;
use super::align_test_support::draw_rect;
use super::sync_test_support::shared_pair;

/// The document as a build with a `readonly` feature it does not know would open it: packed with
/// the feature in its manifest and unpacked again, as an Open does.
fn view_only(document: &Document, peer: u64) -> Document {
    let features =
        serde_json::json!({"future.shape": {"v": 1, "level": "readonly", "since": "1.5"}});
    let opened = unpack(peer, &file_of(document, &features)).unwrap();
    assert!(opened.is_view_only());
    opened
}

fn make_view_only(session: &mut Session) {
    let peer = session.peer;
    session.document = view_only(&session.document, peer);
}

/// A packed file as a newer build wrote it, carrying `features` in its manifest.
pub(super) fn file_with_features(features: &serde_json::Value) -> Vec<u8> {
    file_of(&curvyo_document_core::Document::new(1), features)
}

/// `document` packed as a newer build wrote it, carrying `features` in its manifest.
#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
pub(super) fn file_of(
    document: &curvyo_document_core::Document,
    features: &serde_json::Value,
) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let packed = curvyo_document_core::pack(document, "9.9.9").unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(packed)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "manifest.json" {
            let mut manifest: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            manifest["features"] = features.clone();
            bytes = serde_json::to_vec(&manifest).unwrap();
        }
        writer
            .start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn stray_rect(session: &Session) {
    let _ = session.document.create_rect(RectBounds {
        origin: Point::new(80.0, 80.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
}

#[test]
fn undo_and_redo_do_nothing_in_a_view_only_document() {
    let mut session = Session::new(1);
    draw_rect(&mut session, (10.0, 10.0), (40.0, 30.0));
    let before = session.document.object_ids();
    make_view_only(&mut session);
    assert!(!session.undo().changed);
    assert!(!session.redo().changed);
    assert!(!session.object_undo().changed);
    assert_eq!(session.document.object_ids(), before);
}

#[test]
fn a_stray_write_takes_no_step_and_never_makes_the_project_dirty() {
    let mut session = Session::new(1);
    make_view_only(&mut session);
    stray_rect(&session);
    assert_eq!(session.document.own_step_count(), 0);
    assert!(!session.is_dirty());
}

#[test]
fn no_recovery_copy_is_started_for_a_view_only_document() {
    let mut session = Session::new(1);
    assert!(!session.recovery_changed(), "the first call only remembers");
    make_view_only(&mut session);
    stray_rect(&session);
    assert!(!session.recovery_changed());
    assert!(session.recovery_export().is_err());
}

#[test]
fn a_view_only_session_sends_no_relay_update() {
    let (mut net, a, b) = shared_pair();
    let sent = net.s(a).sync.as_ref().unwrap().exported.clone();
    make_view_only(net.s(a));
    stray_rect(net.s(a));
    net.s(a).sync_export();
    assert_eq!(net.s(a).sync.as_ref().unwrap().exported, sent);
    let before = net.json(b);
    net.run(500);
    assert_eq!(net.json(b), before, "B never sees the stray write");
}

#[test]
fn updates_still_arrive_in_a_view_only_session() {
    let (mut net, a, b) = shared_pair();
    make_view_only(net.s(b));
    draw_rect(net.s(a), (50.0, 50.0), (60.0, 60.0));
    net.run(500);
    assert_eq!(net.json(a), net.json(b), "B holds A's edit");
}

#[test]
fn a_view_only_session_keeps_the_select_tool_and_ignores_presses() {
    let mut session = Session::new(1);
    make_view_only(&mut session);
    session.set_tool(super::Tool::Rectangle);
    assert_eq!(session.tool(), super::Tool::Select);
    session.pointer_down(Point::new(10.0, 10.0), false);
    session.pointer_up(Point::new(40.0, 40.0), false, false);
    assert!(session.document.object_ids().is_empty());
    assert!(session.export_job("").is_none());
    assert!(session.send_job().is_none());
}

#[test]
fn editing_keys_are_refused_and_paste_and_history_jumps_do_nothing() {
    use super::keys::{KeyInput, KeyOutcome};
    let mut session = Session::new(1);
    draw_rect(&mut session, (10.0, 10.0), (40.0, 30.0));
    make_view_only(&mut session);
    let key = |session: &mut Session, key: &str, ctrl: bool| {
        session.key_down(KeyInput {
            key,
            shift: false,
            ctrl,
            alt: false,
            repeat: false,
            dom_blocked: false,
            mac: false,
            time_ms: 0.0,
        })
    };
    for (name, ctrl) in [
        ("Delete", false),
        ("ArrowLeft", false),
        ("v", true),
        ("z", true),
    ] {
        assert_eq!(
            key(&mut session, name, ctrl),
            KeyOutcome::ViewOnly,
            "{name}"
        );
    }
    assert_eq!(session.document.object_ids().len(), 1);
    assert!(!session.paste_held());
    assert_eq!(session.paste_source("x", 2), "nothing");
    assert_eq!(
        session.apply_history_item(false, 0),
        super::history_version::GoToOutcome::Ignored
    );
}

#[test]
fn the_output_view_of_a_view_only_laser_page_has_export_and_send_off() {
    let mut session = Session::new(1);
    session.add_page_of_kind("curvyo.laser", None).unwrap();
    make_view_only(&mut session);
    assert!(session.export_job("Poster.curvyo").is_none());
    assert!(session.send_job().is_none());
    let view = session
        .output_group_view()
        .expect("a laser page has an output group");
    assert!(!view.export.enabled);
    assert_eq!(
        view.export.tooltip.as_deref(),
        Some("Made with a newer Curvyo. Output is off.")
    );
    assert!(view.send.is_none_or(|send| !send.enabled));
}
