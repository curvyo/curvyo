//! A workspace link in a tagged room (plan C2.2): a join holds a document's stream snapshot back
//! until the list that places it arrived, and a snapshot entry under another stream's tag is
//! dropped with one relay-fault notice per session.

use curvyo_document_core::{Created, Document, WorkspaceList, pack};
use curvyo_sync_core::{
    RecordKind, RoomId, StreamEntry, encode_snapshot_stream, split_snapshot, stream_tag,
};
use curvyo_ui_core::share_text::RELAY_FAULT_NOTICE;

use super::workspace_channel::{Routed, WorkspaceChannel, WorkspaceWrite};
use super::workspace_sync_tests::{LEFT, LID, WORKSPACE, joined};

/// The opened parts of one stream's snapshot (one entry), as the session hands them out.
fn parts(stream: [u8; 16], bytes: Vec<u8>, id: u8) -> Vec<Vec<u8>> {
    split_snapshot(
        &encode_snapshot_stream(&[StreamEntry { stream, bytes }]),
        [id; 16],
    )
}

/// A list placing `Lid` at the top; its snapshot bytes.
fn list_snapshot() -> Vec<u8> {
    let list = WorkspaceList::new(7);
    list.create_document(None, "Lid", LID, Created { at: 1, id: [1; 16] })
        .unwrap();
    list.snapshot().unwrap()
}

fn joining_channel() -> WorkspaceChannel {
    let mut channel = WorkspaceChannel::new(WORKSPACE, "Box job", WorkspaceList::new(8), 8);
    channel.joining = true;
    channel
}

fn route_all(channel: &mut WorkspaceChannel, stream: [u8; 16], seq: u64, parts: &[Vec<u8>]) {
    let tag = stream_tag(RoomId(WORKSPACE), stream);
    for part in parts {
        assert_eq!(
            channel.route_tagged(tag, seq, RecordKind::Snapshot, part),
            Routed::Done(true)
        );
    }
}

fn documents_written(channel: &WorkspaceChannel) -> Vec<[u8; 16]> {
    channel
        .writes
        .iter()
        .filter_map(|w| match w {
            WorkspaceWrite::Document { document, .. } => Some(*document),
            _ => None,
        })
        .collect()
}

/// A document's snapshot that comes before the list is held back, written once the list places
/// it, and the join ends when every listed document arrived.
#[test]
fn a_join_holds_a_document_back_until_the_list_places_it() {
    let mut channel = joining_channel();
    let lid = pack(&Document::new(3), "test").unwrap();
    route_all(&mut channel, LID, 5, &parts(LID, lid, 1));
    assert_eq!(
        documents_written(&channel),
        Vec::<[u8; 16]>::new(),
        "held back"
    );
    assert_eq!(channel.tagged.held_back.len(), 1);
    assert!(channel.joining);
    route_all(
        &mut channel,
        WORKSPACE,
        5,
        &parts(WORKSPACE, list_snapshot(), 2),
    );
    assert_eq!(documents_written(&channel), vec![LID]);
    assert_eq!(channel.tagged.held_back.len(), 0);
    assert!(!channel.joining, "every listed document arrived");
}

/// A snapshot entry whose sealed stream is not the tag's is dropped as a relay fault and never
/// written; the list's tag carrying a document's entry does not place it either.
#[test]
fn an_entry_under_another_streams_tag_is_dropped_as_a_relay_fault() {
    let mut channel = joining_channel();
    route_all(
        &mut channel,
        WORKSPACE,
        5,
        &parts(WORKSPACE, list_snapshot(), 2),
    );
    let lid = pack(&Document::new(3), "test").unwrap();
    let wrong = stream_tag(RoomId(WORKSPACE), LEFT);
    for part in parts(LID, lid, 3) {
        let _ = channel.route_tagged(wrong, 6, RecordKind::Snapshot, &part);
    }
    assert!(channel.take_fault());
    assert!(!channel.take_fault(), "taken once");
    assert_eq!(documents_written(&channel), Vec::<[u8; 16]>::new());
    assert!(channel.joining, "Lid has not arrived");
}

/// The session tells the maker of a relay fault once per session, however often it happens.
#[test]
fn a_relay_fault_is_noticed_once_per_session() {
    let (mut net, _, b, _) = joined();
    while net.s(b).take_sync_notice().is_some() {}
    let lid = pack(&Document::new(3), "test").unwrap();
    let wrong = stream_tag(RoomId(WORKSPACE), LEFT);
    for round in 0..2_u8 {
        for part in parts(LID, lid.clone(), 10 + round) {
            net.s(b)
                .route_workspace_tagged(wrong, 90, RecordKind::Snapshot, &part);
        }
        // The session's events are read at its next tick.
        net.run(100);
    }
    let mut notices = Vec::new();
    while let Some((text, _)) = net.s(b).take_sync_notice() {
        notices.push(text);
    }
    assert_eq!(
        notices
            .iter()
            .filter(|t| t.as_str() == RELAY_FAULT_NOTICE)
            .count(),
        1,
        "{notices:?}"
    );
}
