//! `specs/fr9h-bed-ruler-label-clipping` slice 2 (criteria 9 to 12): the four Padding fields of the
//! engraved grid, their limit, their step, their storage and what they change on the page.

#![allow(clippy::assert_is_empty)]

use super::add_fixture;
use super::tests::{laser, mm, view};
use curvyo_document_core::NodeId;
use serde_json::Value;

use super::super::Session;

fn grid(s: &mut Session) -> NodeId {
    add_fixture(s, "grid").unwrap()
}

fn padding_of(s: &Session) -> [f64; 4] {
    let g = view(s).rows()[0].grid.clone().unwrap();
    [
        g.padding_top_mm,
        g.padding_right_mm,
        g.padding_bottom_mm,
        g.padding_left_mm,
    ]
}

fn bed(s: &Session) -> (f64, f64) {
    let size = s.active_fixtures().unwrap().page.size;
    (size.width.as_mm(), size.height.as_mm())
}

/// Criterion 9: four fields, default 0, each change one step "Set grid padding"; a value above half
/// the bed on its axis is set to that half with a notice naming the range.
#[test]
fn c9_the_padding_fields_default_to_zero_step_once_and_stop_at_half_the_bed() {
    let mut s = laser();
    let id = grid(&mut s);
    assert_eq!(padding_of(&s), [0.0; 4]);
    let (width, height) = bed(&s);
    assert!(s.set_fixture_length(id, "padding_left_mm", mm(12.5)));
    assert_eq!(padding_of(&s)[3], 12.5);
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("Set grid padding")
    );
    assert_eq!(s.take_fixture_notice(), None);
    assert!(s.set_fixture_length(id, "padding_top_mm", mm(1.0e6)));
    let half_height = height / 2.0;
    assert_eq!(padding_of(&s)[0], half_height);
    let notice = s.take_fixture_notice().unwrap();
    assert_eq!(
        notice,
        format!("Padding top is 0 to {half_height} mm. Set to {half_height} mm.")
    );
    assert!(notice.len() <= 70);
    assert!(
        !s.set_fixture_length(id, "padding_right_mm", mm(-3.0)),
        "already 0: no step, the notice names the range"
    );
    assert_eq!(padding_of(&s)[1], 0.0, "below the range reads as 0");
    assert!(
        s.take_fixture_notice()
            .unwrap()
            .starts_with("Padding right is 0 to")
    );
    assert!(s.set_fixture_length(id, "padding_bottom_mm", mm(width)));
    assert_eq!(padding_of(&s)[2], height / 2.0);
    let steps = s.undo_len();
    let _ = s.undo();
    assert_eq!(s.undo_len(), steps - 1, "one undo is one field");
}

/// Criterion 11: a padding is stored with the grid only while it is not 0; a grid without keys
/// reads 0 and an untouched file writes none.
#[test]
fn c11_a_padding_is_stored_only_while_it_is_not_zero() {
    let mut s = laser();
    let id = grid(&mut s);
    let keys = |s: &Session| -> Vec<String> {
        s.document
            .fixture(id)
            .unwrap()
            .params
            .keys()
            .filter(|k| k.starts_with("padding_"))
            .cloned()
            .collect()
    };
    assert!(keys(&s).is_empty(), "a new grid stores none");
    assert!(s.set_fixture_length(id, "padding_left_mm", mm(8.0)));
    assert_eq!(keys(&s), ["padding_left_mm"]);
    assert_eq!(
        s.document.fixture(id).unwrap().params["padding_left_mm"],
        Value::from(8.0)
    );
    assert!(s.set_fixture_length(id, "padding_left_mm", mm(0.0)));
    assert!(keys(&s).is_empty(), "0 removes the key");
    assert!(
        !s.set_fixture_length(id, "padding_left_mm", mm(0.0)),
        "already 0: no step"
    );
}

/// Criterion 10: the grid's lines and tapes start inside the inset while the frame stays the bed;
/// the tape numbers fit the inset; the snap targets are the inset's lines.
#[test]
fn c10_the_lines_the_tapes_the_numbers_and_the_snap_follow_the_inset() {
    let mut s = laser();
    let id = grid(&mut s);
    let (width, height) = bed(&s);
    let spec = |s: &Session| match s.active_fixtures().unwrap().get(id).unwrap().shape {
        super::shape::Shape::Grid(spec) => spec,
        _ => panic!("a grid"),
    };
    assert!(s.set_fixture_length(id, "padding_left_mm", mm(20.0)));
    assert!(s.set_fixture_length(id, "padding_top_mm", mm(10.0)));
    let padded = curvyo_laser_core::layout(spec(&s), s.active_fixtures().unwrap().page.size);
    assert_eq!(padded.area.left, 20.0);
    assert_eq!(padded.area.top, 10.0);
    assert_eq!(padded.area.width, width - 20.0);
    assert_eq!(padded.area.height, height - 10.0);
    // The frame stays the bed: the page's size is untouched.
    assert_eq!(bed(&s), (width, height));
    // No line leaves the inset.
    for line in padded.minor.iter().chain(&padded.major) {
        for p in [line.start, line.end] {
            assert!(p.x >= 20.0 - 1e-9 && p.y >= 10.0 - 1e-9, "{p:?}");
        }
    }
    // The tape numbers: every label of a tape stays inside the inset frame on screen.
    let origin = s.active_fixtures().unwrap().page.origin;
    let (left, top) = s.view().document_to_screen(origin);
    let scale = s.view().scale();
    let labels = s.fixture_labels();
    let tape: Vec<_> = labels.iter().filter(|l| l.kind == "tape").collect();
    assert!(!tape.is_empty());
    for l in tape {
        assert!(
            l.x >= left + 20.0 * scale - 0.1 && l.y >= top + 10.0 * scale - 0.1,
            "{} at {},{}",
            l.text,
            l.x,
            l.y
        );
    }
    // The snap targets are the inset's lines, running along the inset only.
    let targets = super::snap::targets_of(&s.active_fixtures().unwrap());
    let lines: Vec<_> = targets
        .iter()
        .filter(|t| t.kind == curvyo_ui_core::TargetKind::Fixture && t.extent.0 != t.extent.1)
        .collect();
    assert!(!lines.is_empty());
    for t in lines {
        let (a, b) = t.extent;
        assert!(
            a.x.min(b.x) >= origin.x + 20.0 - 1e-9 && a.y.min(b.y) >= origin.y + 10.0 - 1e-9,
            "{t:?}"
        );
    }
}
