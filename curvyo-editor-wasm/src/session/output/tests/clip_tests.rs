//! Clip groups in the laser job (`specs/0067-clipping` criterion 18): a clipped leaf burns only its
//! visible region, in a Cut, in a Cut-out and through a placed page (`adrs.md` K7).

use curvyo_document_core::NodeId;

use super::burn_tests::{burn_pieces, piece_box, size};
use super::{cut, draw_rect};
use crate::session::Session;

/// A laser page with a 20 mm square at (10, 10) clipped by a 20 mm square at (20, 20).
fn laser_with_clip_group() -> (Session, Vec<NodeId>) {
    let mut s = Session::new(670_001);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let at = |x: f64, y: f64| (origin.x + x, origin.y + y);
    let content = draw_rect(&mut s, at(10.0, 10.0), at(30.0, 30.0));
    let clip = draw_rect(&mut s, at(20.0, 20.0), at(40.0, 40.0));
    s.selection.set(&[content, clip]);
    s.sync_context();
    assert_eq!(s.set_clip_selection().code(), "clipped");
    let group = s.document.parent_group(content).unwrap();
    let leaves = s.document.leaves_of(group);
    s.selection.set(&[]);
    (s, leaves)
}

fn the_one_piece_is_10_mm(s: &Session) {
    let pieces = burn_pieces(s);
    assert_eq!(
        pieces.len(),
        1,
        "only the visible region, not the clip: {pieces:?}"
    );
    let (w, h) = size(piece_box(&pieces[0]));
    assert!(
        (w - 10.0).abs() < 0.01 && (h - 10.0).abs() < 0.01,
        "{w} x {h}"
    );
}

#[test]
fn a_cut_burns_only_the_visible_region() {
    let (mut s, leaves) = laser_with_clip_group();
    cut(&mut s, &leaves);
    the_one_piece_is_10_mm(&s);
}

#[test]
fn a_cut_out_burns_only_the_visible_region() {
    let (mut s, leaves) = laser_with_clip_group();
    s.selection.set(&leaves);
    s.press_operation_kind("cut_out", true).unwrap();
    s.selection.set(&[]);
    the_one_piece_is_10_mm(&s);
}

/// Slice 2, criteria 23, 27, 28: an image clipped by a 4 mm square over its black half burns only
/// the dots inside, on the unclipped grid; in a Cut it is its frame cut by the clip.
#[test]
fn a_clipped_image_burns_only_its_dots_inside_and_cuts_as_frame_and_clip() {
    use super::raster_tests::{half_black_png, image_op, laser_page, place_image};
    for cutting in [false, true] {
        let mut s = laser_page();
        let image = place_image(
            &s,
            &half_black_png(40, 20),
            "Photo 1",
            (50.0, 50.0, 20.0, 10.0),
        );
        let origin = s
            .active_manufacturing()
            .unwrap()
            .page
            .clone()
            .unwrap()
            .origin;
        let clip = s.document.create_rect(curvyo_document_core::RectBounds {
            origin: curvyo_document_core::Point::new(origin.x + 52.0, origin.y + 52.0),
            width: curvyo_document_core::Length::from_mm(4.0),
            height: curvyo_document_core::Length::from_mm(4.0),
        });
        // The document's Set clip: the session's own refusals are tested elsewhere.
        let group = s
            .document
            .set_clip(&[image, clip])
            .expect("a picture may be content");
        let leaves = s.document.leaves_of(group);
        if cutting {
            cut(&mut s, &leaves);
            let pieces = burn_pieces(&s);
            assert_eq!(pieces.len(), 1, "{pieces:?}");
            let (w, h) = size(piece_box(&pieces[0]));
            assert!(
                (w - 4.0).abs() < 0.01 && (h - 4.0).abs() < 0.01,
                "{w} x {h}"
            );
        } else {
            image_op(&mut s, &leaves);
            let job = s.laser_job().unwrap();
            let burned: usize = job.built.job.sweeps.iter().map(|w| w.burned_dots()).sum();
            assert_eq!(burned, 40 * 40, "4 x 4 mm of black at 0.1 mm");
        }
    }
}

/// `adrs.md` K7 (ADR 0109 §3): a clip group drawn on a drawing page and placed on a laser page
/// through `0100` burns through the placement's clone only inside its clip.
#[test]
fn a_clip_group_on_a_placed_page_burns_only_its_visible_region() {
    let mut s = Session::new(670_002);
    let first = s.active_page().origin;
    let at = |x: f64, y: f64| (first.x + x, first.y + y);
    let content = draw_rect(&mut s, at(10.0, 10.0), at(30.0, 30.0));
    let clip = draw_rect(&mut s, at(20.0, 20.0), at(40.0, 40.0));
    s.selection.set(&[content, clip]);
    s.sync_context();
    assert_eq!(s.set_clip_selection().code(), "clipped");
    s.selection.set(&[]);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.place_page_on_active(curvyo_document_core::FIRST_PAGE_ID));
    let placement = s.selected_placement().unwrap();
    cut(&mut s, &[placement]);
    // The placed page's own frame (210 x 297) is cut too; the clip group gives one 10 mm piece.
    let pieces: Vec<(f64, f64)> = burn_pieces(&s)
        .iter()
        .map(|piece| size(piece_box(piece)))
        .filter(|&(w, _)| w < 100.0)
        .collect();
    assert_eq!(
        pieces.len(),
        1,
        "only the visible region, not the clip: {pieces:?}"
    );
    let (w, h) = pieces[0];
    assert!(
        (w - 10.0).abs() < 0.01 && (h - 10.0).abs() < 0.01,
        "{w} x {h}"
    );
}
