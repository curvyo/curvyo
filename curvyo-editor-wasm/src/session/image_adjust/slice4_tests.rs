//! `specs/cb8k` slice 4 in the session: the Pictures part of an unfolded Image row (criteria 31,
//! 32), the open row and the selection (criteria 33, 34), the row's operation (criterion 35) and
//! the Style tab pointer with its jump (criterion 37).

use curvyo_document_core::{FIRST_PAGE_ID, NodeId, Vec2};

use super::pictures_view::PicturesPartView;
use super::tests::{image_op, laser_page, place, place_on_page};
use crate::session::Session;

/// Unfolds operation row `op`, kept unfolded when it already is.
fn unfold(s: &mut Session, op: NodeId) {
    if s.operations.unfolded() != Some(op) {
        assert!(s.unfold_operation_row(op));
    }
}

/// The Pictures part of operation row `op` in the Operations view.
fn part(s: &Session, op: NodeId) -> Option<PicturesPartView> {
    s.operations_view()
        .unwrap()
        .rows
        .into_iter()
        .find(|row| row.id == op)
        .unwrap()
        .pictures
}

/// Which rows of `op` are open.
fn open_rows(s: &Session, op: NodeId) -> Vec<bool> {
    part(s, op).unwrap().rows.iter().map(|r| r.open).collect()
}

/// A drawing-page image placed on a laser page, a laser-page image and its clone, all in one
/// Image operation: (session, drawing image, placement, image, clone, operation).
fn three_sources() -> (Session, NodeId, NodeId, NodeId, NodeId, NodeId) {
    let mut s = Session::new(290_401);
    let drawn = place_on_page(&s);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.place_page_on_active(FIRST_PAGE_ID));
    let placement = s.selected_placement().unwrap();
    s.document
        .translate_objects(&[placement], Vec2::new(60.0, 0.0))
        .unwrap();
    let image = place(&s, 8.0, 4.0);
    s.selection.set(&[image]);
    s.linked_clone();
    let clone = s.selection.ids()[0];
    s.document
        .translate_objects(&[clone], Vec2::new(20.0, 0.0))
        .unwrap();
    let op = image_op(&mut s, &[image, clone, placement], 0.1);
    s.selection.set(&[]);
    (s, drawn, placement, image, clone, op)
}

/// Criteria 31, 32: one row per picture in Layers order (the clone on top of its image, then the
/// placed page's member), each with its summary; no part on a folded row or a row without one.
#[test]
fn c31_the_pictures_part_lists_each_picture_in_layers_order() {
    let (mut s, _, _, _, _, op) = three_sources();
    if s.operations.unfolded() == Some(op) {
        assert!(s.unfold_operation_row(op), "fold");
    }
    assert!(part(&s, op).is_none(), "only on the unfolded row");
    unfold(&mut s, op);
    let view = part(&s, op).unwrap();
    assert_eq!(view.name, "Pictures in Image 1");
    let rows: Vec<_> = view
        .rows
        .iter()
        .map(|r| (r.summary.as_str(), r.placed))
        .collect();
    assert_eq!(
        rows,
        [
            ("Original's \u{b7} Expert \u{b7} Floyd", false),
            ("Expert \u{b7} Floyd", false),
            ("Expert \u{b7} Floyd", true),
        ]
    );
    assert!(view.rows.iter().all(|r| r.readable));
    assert_eq!(view.rows[1].name, "Photo 1");
    let json = s.operations_view_json();
    assert_eq!(
        json.matches("\"pictures\"").count(),
        1,
        "absent on other rows"
    );
}

/// Criterion 31: an Image operation with no raster leaf has no Pictures part.
#[test]
fn c31_no_part_without_a_picture() {
    let mut s = Session::new(290_403);
    let path = crate::session::align_test_support::draw_rect(&mut s, (10.0, 10.0), (30.0, 30.0));
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let op = image_op(&mut s, &[path], 0.1);
    unfold(&mut s, op);
    assert!(part(&s, op).is_none());
}

/// Criteria 33, 34: opening a row selects its placement, the group edits its picture (also a
/// placed page's member), opening another folds it, folding keeps the selection; no history step.
#[test]
fn c33_opening_a_row_selects_its_placement_and_folds_the_other() {
    let (mut s, drawn, placement, image, _, op) = three_sources();
    unfold(&mut s, op);
    let steps = s.undo_len();
    assert!(s.set_picture_row_open(op, 1, true));
    assert_eq!(s.selection.ids(), [image]);
    assert_eq!(open_rows(&s, op), [false, true, false]);
    assert_eq!(s.adjust_target(), Some(image));
    assert!(s.set_picture_row_open(op, 2, true));
    assert_eq!(s.selection.ids(), [placement], "the placed page");
    assert_eq!(open_rows(&s, op), [false, false, true]);
    assert_eq!(s.adjust_target(), Some(drawn), "the member's own registers");
    assert_eq!(s.undo_len(), steps, "opening is no history step");
    assert!(s.pick_adjust_preset("photo"));
    assert_eq!(
        s.document
            .shown_adjustments(drawn)
            .unwrap()
            .adjustments
            .preset
            .as_deref(),
        Some("photo")
    );
    let steps = s.undo_len();
    assert!(s.set_picture_row_open(op, 2, false));
    assert_eq!(s.undo_len(), steps, "folding is no history step");
    assert_eq!(open_rows(&s, op), [false, false, false]);
    assert_eq!(
        s.selection.ids(),
        [placement],
        "folding keeps the selection"
    );
    let json = s.adjustments_view_json();
    assert!(!json.contains("state_line"), "criterion 33: no state line");
}

/// Criterion 34: a canvas selection of one picture of the unfolded Image row opens its row; any
/// other selection leaves the rows; a selection with another row unfolded changes nothing.
#[test]
fn c34_a_selection_opens_the_row_of_the_unfolded_image_operation() {
    let (mut s, _, _, image, clone, op) = three_sources();
    unfold(&mut s, op);
    s.selection.set(&[clone]);
    assert_eq!(open_rows(&s, op), [true, false, false]);
    s.selection.set(&[]);
    assert_eq!(open_rows(&s, op), [true, false, false], "rows as they are");
    s.selection.set(&[image, clone]);
    assert_eq!(open_rows(&s, op), [true, false, false]);
    let other = image_op(&mut s, &[image], 0.2);
    unfold(&mut s, other);
    let before = open_rows(&s, other);
    s.selection.set(&[clone]);
    assert_eq!(
        open_rows(&s, other),
        before,
        "the clone is not in the unfolded row"
    );
}

/// Criterion 34: the row an unfolding Image row opens: the selected picture, else the one open
/// there last, else the only one, else none.
#[test]
fn c34_the_order_of_the_row_an_unfolding_operation_opens() {
    let (mut s, _, _, image, _, op) = three_sources();
    let fold = |s: &mut Session| {
        if s.operations.unfolded().is_some() {
            let at = s.operations.unfolded().unwrap();
            assert!(s.unfold_operation_row(at));
        }
    };
    fold(&mut s);
    unfold(&mut s, op);
    assert_eq!(open_rows(&s, op), [false, false, false], "rule 4: none");
    s.selection.set(&[image]);
    fold(&mut s);
    unfold(&mut s, op);
    assert_eq!(open_rows(&s, op), [false, true, false], "rule 1: selected");
    assert!(s.set_picture_row_open(op, 2, true));
    s.selection.set(&[]);
    fold(&mut s);
    unfold(&mut s, op);
    assert_eq!(open_rows(&s, op), [false, false, true], "rule 2: last open");
    let single = image_op(&mut s, &[image], 0.2);
    s.selection.set(&[]);
    fold(&mut s);
    unfold(&mut s, single);
    assert_eq!(open_rows(&s, single), [true], "rule 3: the only picture");
}

/// Criterion 35: a picture in operations at 0.1 and 0.2 mm: the row of the second resolves its
/// derived numbers and Make editable at 0.2 mm and preselects the pane's operation.
#[test]
fn c35_the_rows_operation_sets_the_interval() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    let first = image_op(&mut s, &[image], 0.1);
    let second = image_op(&mut s, &[image], 0.2);
    s.selection.set(&[image]);
    assert!(s.pick_adjust_preset("photo"));
    unfold(&mut s, first);
    assert!(s.set_picture_row_open(first, 0, true));
    let at_first = s.adjustments_view().unwrap().derived.unwrap();
    unfold(&mut s, second);
    assert!(s.set_picture_row_open(second, 0, true));
    let at_second = s.adjustments_view().unwrap().derived.unwrap();
    assert_ne!(
        at_first.rows, at_second.rows,
        "numbers at the row's Interval"
    );
    assert!(s.before_after_view().subject.ends_with("0.20 mm"));
    // The pane's pick of the first operation leaves the row's numbers at its own Interval.
    assert!(s.pick_before_after_operation(first));
    let picked = s.adjustments_view().unwrap().derived.unwrap();
    assert_eq!(
        picked.rows, at_second.rows,
        "the row's operation wins in the group"
    );
    assert!(s.make_adjust_editable());
    assert_eq!(
        s.take_adjust_notice().as_deref(),
        Some("Numbers fixed for Image 2, 0.20 mm.")
    );
}

/// Criterion 35: a row opened by a selection on the canvas uses its operation's Interval, even
/// after a row of another operation was opened by a press.
#[test]
fn c35_a_row_opened_by_the_canvas_uses_its_operation() {
    let mut s = laser_page();
    let image = place(&s, 8.0, 4.0);
    let other = place(&s, 4.0, 4.0);
    let first = image_op(&mut s, &[image], 0.1);
    let second = image_op(&mut s, &[image, other], 0.2);
    s.selection.set(&[image]);
    assert!(s.pick_adjust_preset("photo"));
    unfold(&mut s, first);
    assert!(s.set_picture_row_open(first, 0, true));
    let at_first = s.adjustments_view().unwrap().derived.unwrap();
    unfold(&mut s, second);
    s.selection.set(&[]);
    s.selection.set(&[image]);
    let at_second = s.adjustments_view().unwrap().derived.unwrap();
    assert_eq!(s.open_picture_row().map(|(op, _)| op), Some(second));
    assert_ne!(at_first.rows, at_second.rows, "numbers at 0.2 mm");
}

/// The page id of the laser page.
fn laser_page_id(s: &Session) -> String {
    let id = s.active_manufacturing().unwrap().id;
    s.document
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing() == Some(id))
        .unwrap()
        .id
}

/// Criterion 37: no pointer for a default picture without a laser page, "Not in an Image
/// operation" once adjusted; on a drawing page placed on a laser page it names the operation and
/// its page, and the jump opens the row there with no history step.
#[test]
fn c37_the_pointer_and_its_jump() {
    let mut s = Session::new(290_402);
    let drawn = place_on_page(&s);
    s.selection.set(&[drawn]);
    assert!(s.adjust_pointer_view().is_none(), "no laser page, defaults");
    assert!(s.pick_adjust_preset("photo"));
    let view = s.adjust_pointer_view().unwrap();
    assert_eq!(view.summary, "Photo \u{b7} Atkinson");
    assert_eq!(view.line, "Not in an Image operation");
    assert!(view.button.is_none());

    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let laser = laser_page_id(&s);
    let laser_name = s.active_page().name;
    assert!(s.place_page_on_active(FIRST_PAGE_ID));
    let placement = s.selected_placement().unwrap();
    let op = image_op(&mut s, &[placement], 0.1);
    let second = image_op(&mut s, &[placement], 0.2);
    if s.operations.unfolded().is_some() {
        let at = s.operations.unfolded().unwrap();
        assert!(s.unfold_operation_row(at));
    }
    assert!(s.activate_page(FIRST_PAGE_ID));
    s.selection.set(&[drawn]);
    let view = s.adjust_pointer_view().unwrap();
    assert_eq!(view.line, format!("Image 1 on {laser_name} and 1 more"));
    let button = view.button.unwrap();
    assert_eq!(button.text, "Show on laser page");
    assert_eq!(button.name, format!("Show in Image 1 on {laser_name}"));

    let steps = s.undo_len();
    assert_eq!(s.show_picture_in_operations(), Some(op));
    assert_eq!(s.active_page().id, laser);
    assert_eq!(s.panel_content(), curvyo_ui_core::PanelContent::Operations);
    assert_eq!(s.operations.unfolded(), Some(op));
    assert_eq!(s.selection.ids(), [placement]);
    assert_eq!(s.open_picture_row().map(|(_, r)| r.node), Some(drawn));
    assert_eq!(s.undo_len(), steps, "no history step");
    let _ = second;

    let image = place(&s, 8.0, 4.0);
    image_op(&mut s, &[image], 0.1);
    s.selection.set(&[image]);
    let view = s.adjust_pointer_view().unwrap();
    assert_eq!(view.line, "Image 3");
    assert_eq!(view.button.unwrap().text, "Show in Operations");
}

/// The host's contract (`frontend/tests/picturesPart_cb8k.test.ts` reads these): the Pictures
/// part with its second row open, and the pointer of that picture on its laser page.
#[test]
fn the_pictures_part_and_the_pointer_match_their_fixtures() {
    let (mut s, _, _, image, _, op) = three_sources();
    unfold(&mut s, op);
    assert!(s.set_picture_row_open(op, 1, true));
    let json = serde_json::to_string(&part(&s, op)).unwrap();
    super::contract_tests::check("pictures_view", "three_sources", &json);
    s.selection.set(&[image]);
    let json = serde_json::to_string(&s.adjust_pointer_view()).unwrap();
    super::contract_tests::check("pictures_view", "pointer_on_laser_page", &json);
}
