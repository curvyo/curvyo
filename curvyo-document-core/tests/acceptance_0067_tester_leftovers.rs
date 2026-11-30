//! Independent tester tests for `specs/0067-clipping` at the document model, the leftovers of
//! slice 1 that pass 1 did not reach (criteria 16, the copy of a clip group, the damaged file of
//! ADR 0109) and the picture round trip of slice 2 (criterion 24). Written from
//! `specification.md` and ADR 0109's damage rule before the implementation was read; only public
//! API is used.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
#![allow(missing_docs, clippy::doc_markdown, clippy::too_many_lines)]
// Short names for the coordinates and the document in each test, as the repo's other tester files do.
#![allow(clippy::many_single_char_names)]

use std::sync::Arc;

use curvyo_document_core::{
    Affine, AnchorId, CopySource, Document, EllipseFrame, Length, NewAnchor, NewImage, NodeId,
    NodeKind, NodeRead, Point, RectBounds, Vec2, pack, unpack,
};

/// A closed square path: a clone of a path needs no conversion (a primitive would).
fn square(d: &Document, x: f64, y: f64, side: f64) -> NodeId {
    let corner =
        |n: u64, px: f64, py: f64| NewAnchor::corner(AnchorId::new(9, n), Point::new(px, py));
    d.create_path(
        &[
            corner(1, x, y),
            corner(2, x + side, y),
            corner(3, x + side, y + side),
            corner(4, x, y + side),
        ],
        true,
    )
}

const DAMAGED_V96: &[u8] = include_bytes!("fixtures/clip_group_damaged_v101.curvyo");
const GOOD_V96: &[u8] = include_bytes!("fixtures/clip_group_v101.curvyo");
const PICTURE: &[u8] =
    include_bytes!("../../curvyo-image-core/tests/fixtures/images/png_phys_300dpi.png");

fn doc() -> Document {
    Document::new(7)
}

fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn circle(d: &Document, cx: f64, cy: f64, r: f64) -> NodeId {
    d.create_ellipse(EllipseFrame {
        center: Point::new(cx, cy),
        rx: Length::from_mm(r),
        ry: Length::from_mm(r),
    })
}

fn nodes(d: &Document) -> Vec<NodeRead> {
    d.read_nodes()
}

fn exists(d: &Document, id: NodeId) -> bool {
    nodes(d).iter().any(|n| n.id == id)
}

fn kids(d: &Document, parent: NodeId) -> Vec<NodeId> {
    nodes(d)
        .into_iter()
        .filter(|n| n.parent == Some(parent))
        .map(|n| n.id)
        .collect()
}

fn kind_of(d: &Document, id: NodeId) -> NodeKind {
    nodes(d)
        .into_iter()
        .find(|n| n.id == id)
        .expect("node exists")
        .kind
}

fn image_picture(d: &Document) -> NodeId {
    d.add_images(&[NewImage {
        bytes: Arc::from(PICTURE.to_vec()),
        placement: Affine::IDENTITY,
        name: "picture".to_owned(),
    }])
    .expect("the picture is added")[0]
}

// ---------------------------------------------------------------------------------------------
// Criterion 16: a linked clone may be the content or the clip; a clip group is not offered one.
// ---------------------------------------------------------------------------------------------

#[test]
fn c16_a_linked_clone_as_the_clip_is_the_clip_and_its_original_stays() {
    let d = doc();
    let under = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let source = square(&d, 40.0, 0.0, 40.0);
    let clone = d.linked_clone(&[source], &[]).expect("clone")[0];
    // The clone is the topmost of the selection, so it is the clip.
    let g = d
        .set_clip(&[under, clone])
        .expect("set clip with a clone on top");
    assert_eq!(d.clip_of(g), Some(clone), "the clone is the clip");
    assert!(exists(&d, source), "the original is untouched");
    assert!(exists(&d, under), "the content stays");
    assert_eq!(
        kids(&d, g).len(),
        2,
        "the clip group holds the content and the clone"
    );
}

#[test]
fn c16_a_linked_clone_as_content_stays_content_under_a_clip() {
    let d = doc();
    let source = square(&d, 40.0, 0.0, 40.0);
    let clone = d.linked_clone(&[source], &[]).expect("clone")[0];
    let top = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let g = d
        .set_clip(&[clone, top])
        .expect("set clip with a clone as content");
    assert_eq!(d.clip_of(g), Some(top), "the rectangle on top is the clip");
    assert!(
        kids(&d, g).contains(&clone),
        "the clone is content in the group"
    );
    assert!(exists(&d, source), "the original is untouched");
}

#[test]
fn c16_a_clip_group_is_not_offered_a_linked_clone() {
    let d = doc();
    let under = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let top = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[under, top]).expect("set clip");
    let refused = d.linked_clone(&[g], &[]);
    assert!(
        refused.is_err(),
        "a clip group cannot be linked-cloned (as a group, 0049 criterion 4); got {refused:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Copy and paste: the copy of a clip group holds its own clip, and the original keeps its clip.
// ---------------------------------------------------------------------------------------------

#[test]
fn copy_of_a_clip_group_remaps_its_clip_to_a_new_id() {
    let d = doc();
    let under = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let top = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[under, top]).expect("set clip");
    let copies = d
        .duplicate_objects(
            &[CopySource {
                id: g,
                anchor_ids: Vec::new(),
            }],
            Vec2::new(30.0, 0.0),
        )
        .expect("duplicate");
    let copy = copies[0];
    assert!(d.is_clip_group(copy), "the copy is a clip group");
    let copy_clip = d.clip_of(copy).expect("the copy has a clip");
    assert_ne!(
        copy_clip, top,
        "the copy's clip is a new object, not the original's"
    );
    assert!(
        kids(&d, copy).contains(&copy_clip),
        "the copy's clip is one of its own children"
    );
    assert_eq!(kids(&d, copy).len(), 2, "the copy holds clip and content");
    assert_eq!(
        d.clip_of(g),
        Some(top),
        "the original still clips with its own clip"
    );
}

// ---------------------------------------------------------------------------------------------
// ADR 0109 damage rule: a `clip` on a node that is not a group is refused at open.
// ---------------------------------------------------------------------------------------------

#[test]
fn a_damaged_clip_register_on_a_leaf_is_refused_at_open() {
    assert!(
        unpack(1, DAMAGED_V96).is_err(),
        "clip_group_damaged_v101.curvyo carries a clip on a node that is not a group: refused at open (ADR 0109)"
    );
}

#[test]
fn the_good_clip_golden_opens_with_its_clip_groups() {
    let d = unpack(1, GOOD_V96).expect("clip_group_v101.curvyo opens");
    assert!(
        !d.clip_groups().is_empty(),
        "the golden holds clip groups that read back as clip groups"
    );
    for (group, clip) in d.clip_groups() {
        assert_eq!(d.clip_of(group), Some(clip));
        assert!(d.is_clip_group(group));
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 24: Set clip then Release clip on a picture leaves the asset and the picture's
// registers unchanged.
// ---------------------------------------------------------------------------------------------

#[test]
fn c24_set_and_release_clip_on_a_picture_leaves_asset_and_registers_unchanged() {
    let d = doc();
    let picture = image_picture(&d);
    let top = circle(&d, 50.0, 25.0, 20.0);
    let before_json = d.export_json().expect("export");
    let before_assets = d.asset_bytes();
    let before_kind = kind_of(&d, picture);
    let g = d
        .set_clip(&[picture, top])
        .expect("a picture can be clipped (criterion 23)");
    assert!(d.is_clip_group(g));
    d.release_clip(&[g]).expect("release");
    assert_eq!(
        d.asset_bytes(),
        before_assets,
        "the picture's asset bytes are not touched"
    );
    assert_eq!(
        kind_of(&d, picture),
        before_kind,
        "the picture object keeps its registers"
    );
    assert_eq!(
        d.export_json().expect("export"),
        before_json,
        "set then release gives the document back"
    );
}

#[test]
fn c24_pack_of_a_clipped_picture_keeps_the_picture_asset() {
    let d = doc();
    let picture = image_picture(&d);
    let top = circle(&d, 50.0, 25.0, 20.0);
    d.set_clip(&[picture, top]).expect("set clip");
    let bytes = pack(&d, "0.1.0").expect("pack");
    let back = unpack(2, &bytes).expect("the packed file reopens");
    assert_eq!(
        back.asset_bytes(),
        d.asset_bytes(),
        "the whole picture is saved with the clip"
    );
    assert_eq!(back.clip_groups().len(), 1, "the clip group reopens");
}
