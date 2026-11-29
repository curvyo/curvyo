//! The ink set and its pause (`specs/0158-pen-display` slice 6 criteria 4, 12).

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point};

use super::*;

fn stroke(doc: &Document, tag: u64) -> InkStroke {
    let id = doc.create_path(
        &[
            NewAnchor::corner(AnchorId::new(tag, 0), Point::new(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(tag, 1), Point::new(1.0, 1.0)),
        ],
        false,
    );
    InkStroke {
        id,
        snapshot: doc.path(id).unwrap(),
    }
}

fn lift(sample_ms: f64) -> Lift {
    Lift {
        sample_ms,
        frame_ms: Some(sample_ms),
    }
}

#[test]
fn the_ring_shows_from_half_a_second_and_the_conversion_comes_at_the_pause() {
    let doc = Document::new(1);
    let mut ink = InkSet::default();
    ink.add(stroke(&doc, 1), lift(1000.0));
    let at = |ms: f64| ink.countdown(Some(ms), Some(ms), 1500.0);
    assert_eq!(at(1490.0), Countdown::Quiet);
    assert_eq!(at(1500.0), Countdown::Ring(0.0));
    assert!(matches!(at(2490.0), Countdown::Ring(f) if (f - 0.99).abs() < 1e-9));
    assert_eq!(at(2500.0), Countdown::Due);
}

#[test]
fn either_clock_makes_it_due() {
    let doc = Document::new(1);
    let mut ink = InkSet::default();
    ink.add(stroke(&doc, 1), lift(0.0));
    assert_eq!(ink.countdown(None, Some(1500.0), 1500.0), Countdown::Due);
    assert_eq!(ink.countdown(Some(1500.0), None, 1500.0), Countdown::Due);
}

#[test]
fn off_or_a_short_pause_shows_no_ring() {
    let doc = Document::new(1);
    let mut ink = InkSet::default();
    ink.add(stroke(&doc, 1), lift(0.0));
    assert_eq!(ink.countdown(Some(1e6), None, 0.0), Countdown::Quiet);
    assert_eq!(ink.countdown(Some(400.0), None, 500.0), Countdown::Quiet);
    assert_eq!(ink.countdown(Some(500.0), None, 500.0), Countdown::Due);
}

#[test]
fn returned_ink_waits_until_a_stroke_is_added_or_erased() {
    let doc = Document::new(1);
    let (a, b) = (stroke(&doc, 1), stroke(&doc, 2));
    let mut ink = InkSet::returned(vec![a.clone(), b.clone()]);
    assert_eq!(
        ink.countdown(Some(1e6), Some(1e6), 1500.0),
        Countdown::Quiet
    );
    assert!(ink.retain(|s| s.id != a.id, lift(10.0)));
    assert_eq!(ink.countdown(Some(1510.0), None, 1500.0), Countdown::Due);
    let mut ink = InkSet::returned(vec![a]);
    ink.add(b, lift(10.0));
    assert_eq!(ink.strokes().len(), 2);
    assert_eq!(ink.countdown(Some(1510.0), None, 1500.0), Countdown::Due);
}

#[test]
fn an_empty_set_is_never_due() {
    let doc = Document::new(1);
    let mut ink = InkSet::default();
    ink.add(stroke(&doc, 1), lift(0.0));
    assert_eq!(ink.take().len(), 1);
    assert!(ink.is_empty());
    assert_eq!(ink.countdown(Some(1e6), None, 1500.0), Countdown::Quiet);
}
