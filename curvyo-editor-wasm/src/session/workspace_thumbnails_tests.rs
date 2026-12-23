//! `specs/yccg-cloud` c2 stage 4 on the session (plan C2.3, criteria 46 and 48): a save's
//! thumbnail goes out sealed with its `thumb` register in the list, and another device asks for
//! it after the list, takes it for its store and shows it on the document's row.

use curvyo_document_core::UnixMillis;
use curvyo_sync_core::thumbnail_hash;

use super::workspace_sync_tests::{joined, open_document};

fn png(len: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(len, 0x5c);
    bytes
}

#[test]
fn criterion_46_a_save_sends_the_thumbnail_and_another_device_shows_it_once() {
    let (mut net, a, b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    let _ = net.s(a).pack_for_save().unwrap();
    net.s(a).mark_saved();
    let picture = png(2_000);
    net.s(a)
        .workspace_record_saved_with_thumbnail(UnixMillis::new(1_800_000_123_000), Some(&picture))
        .unwrap();
    net.run(500);
    let document = net.s(a).workspace_channel().unwrap().stream.unwrap();
    let thumb = |net: &mut super::sync_test_support::Net, i: usize| {
        net.s(i)
            .workspace_channel()
            .unwrap()
            .list
            .entries()
            .into_iter()
            .find(|e| e.document == Some(document))
            .and_then(|e| e.thumb)
    };
    assert_eq!(thumb(&mut net, a), Some(thumbnail_hash(&picture)));
    assert_eq!(
        thumb(&mut net, b),
        Some(thumbnail_hash(&picture)),
        "the list carried it"
    );

    assert_eq!(net.s(b).workspace_ask_thumbnails(), 1);
    net.run(300);
    let taken = net.s(b).workspace_take_thumbnail().expect("it arrived");
    assert_eq!(&taken[..16], &document);
    assert_eq!(&taken[16..32], &thumbnail_hash(&picture));
    assert_eq!(&taken[32..], picture.as_slice());
    assert!(net.s(b).workspace_take_thumbnail().is_none());
    let shown = net.s(b).workspace_shown_thumbnails();
    assert_eq!(shown.len(), 1);
    // The row's path as the tree's rows name it: the file path with `.curvyo`.
    assert!(
        shown[0]
            .0
            .last()
            .is_some_and(|name| name.ends_with(".curvyo"))
    );
    assert_eq!(shown[0].1, document);
    assert_eq!(shown[0].2, thumbnail_hash(&picture));
    assert_eq!(
        net.s(b).workspace_ask_thumbnails(),
        0,
        "held: not asked again"
    );
}

#[test]
fn a_save_without_a_thumbnail_or_with_one_over_16_kib_leaves_the_register_absent() {
    let (mut net, a, _b, written) = joined();
    open_document(&mut net, a, 0xa2, &written[0].1);
    let _ = net.s(a).pack_for_save().unwrap();
    net.s(a).mark_saved();
    net.s(a)
        .workspace_record_saved_with_thumbnail(UnixMillis::new(1), Some(&png(16_385)))
        .unwrap();
    net.s(a)
        .workspace_record_saved_with_thumbnail(UnixMillis::new(2), None)
        .unwrap();
    let document = net.s(a).workspace_channel().unwrap().stream.unwrap();
    let entry = net
        .s(a)
        .workspace_channel()
        .unwrap()
        .list
        .entries()
        .into_iter()
        .find(|e| e.document == Some(document))
        .unwrap();
    assert_eq!(entry.thumb, None);
    assert!(entry.summary.is_some(), "the summary is written as before");
}
