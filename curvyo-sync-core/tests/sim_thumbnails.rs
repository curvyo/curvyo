//! Thumbnail blobs in a tagged workspace room (plan C2.3 stage 4, ADR 17n3 decision 3 and note
//! 2026-12-22, `specs/yccg-cloud` criteria 46, 48, 64; Frage 1hhm B): the save's sealed put
//! goes out before the list push that names it, a browser asks for a workspace's thumbnails in
//! tag order at most 64 per `BlobGet`, and a blob that is absent, does not open or names another
//! document is the placeholder; no PNG travels in cleartext.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod subset_sim;
mod support;

use curvyo_sync_core::{
    BLOB_GET_MAX, ClientFrame, SessionError, SessionEvent, StreamTag, THUMBNAIL_BLOB_MAX,
    thumbnail_tag,
};
use subset_sim::{Dev, LIST, WORKSPACE, Ws, doc, tag, tagged_room};

/// A marker the tester searches the wire for (criterion 55's kind).
const MARKER: &[u8] = b"SECRET-THUMB-7731";

/// A PNG-shaped picture of `len` bytes carrying the marker.
fn png(len: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(MARKER);
    bytes.resize(len, 0x42);
    bytes
}

fn thumbnails(dev: &Dev) -> Vec<([u8; 16], Option<Vec<u8>>)> {
    dev.events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::Thumbnail { document, png } => Some((*document, png.clone())),
            _ => None,
        })
        .collect()
}

fn blob_gets(dev: &Dev) -> Vec<Vec<StreamTag>> {
    dev.sent
        .iter()
        .filter_map(|frame| match frame {
            ClientFrame::BlobGet { tags } => Some(tags.clone()),
            _ => None,
        })
        .collect()
}

/// Where in `dev`'s sent frames the first `BlobPut` and the first tagged push of the list are.
fn put_and_list_push(dev: &Dev) -> (usize, usize) {
    let put = dev
        .sent
        .iter()
        .position(|f| matches!(f, ClientFrame::BlobPut { .. }))
        .expect("a put");
    let list = dev
        .sent
        .iter()
        .enumerate()
        .skip(put)
        .find(|(_, f)| matches!(f, ClientFrame::TaggedPush { tag: t, .. } if *t == tag(LIST)))
        .map(|(i, _)| i)
        .expect("the list push");
    (put, list)
}

#[test]
fn criterion_46_a_saved_thumbnail_is_put_before_the_list_push_and_a_browser_reads_it() {
    let (mut ws, a, w) = tagged_room();
    let picture = png(9_000);
    // The save: the blob first, then the list commit with its `thumb` register.
    assert!(
        ws.devs[a]
            .session()
            .put_thumbnail(doc(1), &picture)
            .unwrap()
    );
    ws.edit(a, LIST, 1);
    ws.run(200);
    let (put, list) = put_and_list_push(&ws.devs[a]);
    assert!(put < list, "the BlobPut precedes the list push");
    assert_eq!(ws.devs[a].s().thumbnail_puts_waiting(), 0, "stored");
    assert_eq!(ws.index().blobs.len(), 1);

    let asked = ws.devs[w]
        .session()
        .fetch_thumbnails(&[doc(1), doc(2)])
        .unwrap();
    let mut by_tag = vec![doc(1), doc(2)];
    by_tag.sort_by_key(|d| thumbnail_tag(WORKSPACE, *d));
    assert_eq!(asked, by_tag, "in tag order");
    ws.pump();
    let mut got = thumbnails(&ws.devs[w]);
    got.sort();
    assert_eq!(
        got,
        vec![(doc(1), Some(picture)), (doc(2), None)],
        "the picture, and the placeholder for a document without a blob"
    );
}

#[test]
fn criterion_46_a_newer_put_replaces_the_blob_and_an_oversized_or_non_png_one_is_not_sent() {
    let (mut ws, a, w) = tagged_room();
    let session = ws.devs[a].session();
    assert!(
        !session
            .put_thumbnail(doc(1), &png(THUMBNAIL_BLOB_MAX + 1))
            .unwrap()
    );
    assert!(!session.put_thumbnail(doc(1), b"GIF89a").unwrap());
    assert_eq!(session.thumbnail_puts_waiting(), 0);
    assert!(
        session
            .put_thumbnail(doc(1), &png(THUMBNAIL_BLOB_MAX))
            .unwrap()
    );
    ws.run(100);
    let newer = png(600);
    ws.devs[a].session().put_thumbnail(doc(1), &newer).unwrap();
    ws.run(100);
    assert_eq!(ws.index().blobs.len(), 1, "one blob per document");
    ws.devs[w].session().fetch_thumbnails(&[doc(1)]).unwrap();
    ws.pump();
    assert_eq!(thumbnails(&ws.devs[w]), vec![(doc(1), Some(newer))]);
}

#[test]
fn criterion_46_d_a_blob_that_does_not_open_or_names_another_document_is_the_placeholder() {
    let (mut ws, a, w) = tagged_room();
    // A member's blob of document 1 planted under document 2's tag.
    ws.devs[a].blob_tamper = Some(|tag, _| *tag = thumbnail_tag(WORKSPACE, [2; 16]));
    ws.devs[a]
        .session()
        .put_thumbnail(doc(1), &png(300))
        .unwrap();
    ws.run(100);
    // A blob whose ciphertext was changed.
    ws.devs[a].blob_tamper = Some(|_, envelope| {
        let last = envelope.len() - 1;
        envelope[last] ^= 1;
    });
    ws.devs[a]
        .session()
        .put_thumbnail(doc(3), &png(300))
        .unwrap();
    ws.run(100);
    ws.devs[w]
        .session()
        .fetch_thumbnails(&[doc(1), doc(2), doc(3)])
        .unwrap();
    ws.pump();
    let mut got = thumbnails(&ws.devs[w]);
    got.sort();
    assert_eq!(got, vec![(doc(1), None), (doc(2), None), (doc(3), None)]);
}

#[test]
fn criterion_48_b_thumbnails_are_asked_in_tag_order_at_most_64_per_blob_get_and_once() {
    let (mut ws, _, w) = tagged_room();
    let documents: Vec<[u8; 16]> = (0..200_u8)
        .map(|n| {
            let mut id = [n; 16];
            id[15] = 0xee;
            id
        })
        .collect();
    assert_eq!(
        ws.devs[w]
            .session()
            .fetch_thumbnails(&documents)
            .unwrap()
            .len(),
        200
    );
    // Asked again while open: nothing new goes out.
    assert_eq!(
        ws.devs[w]
            .session()
            .fetch_thumbnails(&documents)
            .unwrap()
            .len(),
        0
    );
    ws.pump();
    let gets = blob_gets(&ws.devs[w]);
    assert_eq!(
        gets.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![BLOB_GET_MAX, BLOB_GET_MAX, BLOB_GET_MAX, 8]
    );
    let asked: Vec<StreamTag> = gets.concat();
    let mut sorted = asked.clone();
    sorted.sort_unstable();
    assert_eq!(
        asked, sorted,
        "ascending tag order, independent of any row order"
    );
    assert_eq!(thumbnails(&ws.devs[w]).len(), 200, "every one answered");
}

#[test]
fn a_thumbnail_waits_while_the_room_is_not_known_to_be_tagged_and_never_counts_as_unsent() {
    // A room made by a protocol 4 build is untagged; a put there would tag it ahead of the
    // conversion, so it waits.
    let mut ws = Ws::new();
    let old = ws.add(1, true);
    ws.share(old, 2, 1);
    assert!(
        ws.devs[old]
            .session()
            .put_thumbnail(doc(1), &png(200))
            .unwrap()
    );
    ws.run(500);
    assert!(
        !ws.devs[old]
            .sent
            .iter()
            .any(|f| matches!(f, ClientFrame::BlobPut { .. })),
        "no blob into an untagged room"
    );
    assert_eq!(ws.index().blobs.len(), 0, "the room stays untagged");
    assert_eq!(ws.devs[old].s().thumbnail_puts_waiting(), 1);
    assert_eq!(ws.devs[old].s().waiting(), 0, "no unsent edit");
}

#[test]
fn a_put_made_offline_goes_out_after_the_reconnect_and_a_question_offline_is_refused() {
    let (mut ws, a, w) = tagged_room();
    ws.set_link(a, false);
    ws.devs[a]
        .session()
        .put_thumbnail(doc(2), &png(400))
        .unwrap();
    ws.set_link(w, false);
    assert_eq!(
        ws.devs[w].session().fetch_thumbnails(&[doc(2)]),
        Err(SessionError::Offline)
    );
    ws.set_link(a, true);
    ws.set_link(w, true);
    ws.run(15_000);
    assert_eq!(ws.index().blobs.len(), 1);
    assert_eq!(ws.devs[a].s().thumbnail_puts_waiting(), 0);
}

#[test]
fn criterion_64_no_png_and_no_marker_travels_in_cleartext() {
    let (mut ws, a, w) = tagged_room();
    ws.devs[a]
        .session()
        .put_thumbnail(doc(1), &png(5_000))
        .unwrap();
    ws.edit(a, LIST, 1);
    ws.run(100);
    ws.devs[w].session().fetch_thumbnails(&[doc(1)]).unwrap();
    ws.pump();
    assert!(thumbnails(&ws.devs[w])[0].1.is_some(), "it arrived");
    let found = |needle: &[u8]| {
        ws.devs
            .iter()
            .flat_map(|dev| dev.wire.iter())
            .any(|message| message.windows(needle.len()).any(|w| w == needle))
    };
    assert!(!found(b"\x89PNG"), "no PNG signature on the wire");
    assert!(!found(MARKER), "no marker on the wire");
    assert!(!found(b"CVTHUMB1"), "no thumbnail plaintext on the wire");
}
