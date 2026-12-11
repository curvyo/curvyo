//! The goldens of damaged and stale colour registers (`specs/0022-color-management`, ADR pbzb and
//! ADR 92ty): nothing is rewritten on read, what is damaged reads as absent, a stale link is not in
//! effect.

#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_document_core::{ThreadPaint, unpack};

fn open(name: &str) -> curvyo_document_core::Document {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    unpack(1, &std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn a_damaged_history_entry_and_a_damaged_copy_leave_the_rest_readable() {
    let d = open("project_damaged_v110.curvyo");
    assert_eq!(d.project_colour_history(), ["#112233FF", "#AABBCCDD"]);
    let copies = d.project_palette_copies();
    assert_eq!(
        copies.len(),
        2,
        "the texts are opaque here, both are listed"
    );
    assert_eq!(copies[0].1, "garbage", "never rewritten");
}

#[test]
fn only_the_link_whose_colour_still_matches_is_in_effect() {
    let d = open("thread_link_edge_v110.curvyo");
    let ids = d.object_ids();
    let links = d.thread_links(&ids, ThreadPaint::Stroke);
    assert_eq!(links.iter().filter(|l| l.is_some()).count(), 1, "{links:?}");
    assert!(links[0].is_some(), "the matching one");
    assert!(links[1].is_none(), "stale");
    assert!(links[2].is_none(), "damaged");
    let uses = d.thread_uses(None);
    assert_eq!(uses.threads.len(), 1);
    assert_eq!(uses.threads[0].objects, 1);
}
