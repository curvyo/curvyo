//! The Fit dashes to corners switch in the session (`specs/0180-dash-corners` criteria 1 and 14):
//! shown only for a dashed stroke, ON for a new dash, mixed across the selection, one press sets
//! all.

use curvyo_document_core::{DashPattern, Length, NodeId, Point, RectBounds, StyleEdit};

use super::{Session, Tool};

fn select(session: &mut Session, ids: &[NodeId]) {
    session.set_tool(Tool::Select);
    session.selection.clear();
    for &id in ids {
        session.selection.add(id);
    }
}

fn rect(session: &Session, x: f64) -> NodeId {
    session.document.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(30.0),
        height: Length::from_mm(20.0),
    })
}

fn dash(session: &Session, id: NodeId) {
    let pattern = DashPattern::new(vec![6.0, 4.0]).unwrap();
    session
        .document
        .edit_style(&[id], &StyleEdit::StrokeDash(pattern))
        .unwrap();
}

fn fit(session: &Session, id: NodeId) -> bool {
    session.document.object(id).unwrap().style().stroke.dash_fit
}

/// Criterion 1: no switch for Solid; a new dash shows it ON.
#[test]
fn criterion_1_the_switch_shows_only_for_a_dash_and_starts_on() {
    let mut session = Session::new(1);
    let id = rect(&session, 0.0);
    select(&mut session, &[id]);
    assert_eq!(
        session.style_panel_view().stroke_dash_fit,
        "",
        "Solid: no row"
    );
    dash(&session, id);
    assert_eq!(session.style_panel_view().stroke_dash_fit, "on");
    session.set_stroke_dash_fit(false);
    assert_eq!(session.style_panel_view().stroke_dash_fit, "off");
    assert!(!fit(&session, id));
}

/// Criterion 14: different values show mixed; a press sets every dashed stroke and leaves a Solid
/// one in the selection without a value.
#[test]
fn criterion_14_mixed_values_show_mixed_and_a_press_sets_all() {
    let mut session = Session::new(1);
    let (a, b, solid) = (
        rect(&session, 0.0),
        rect(&session, 40.0),
        rect(&session, 80.0),
    );
    dash(&session, a);
    dash(&session, b);
    select(&mut session, &[b]);
    session.set_stroke_dash_fit(false);
    select(&mut session, &[a, b, solid]);
    assert_eq!(session.style_panel_view().stroke_dash_fit, "mixed");
    session.set_stroke_dash_fit(true);
    assert_eq!(session.style_panel_view().stroke_dash_fit, "on");
    assert!(fit(&session, a) && fit(&session, b));
    session.set_stroke_dash_fit(false);
    assert!(!fit(&session, a) && !fit(&session, b));
    // The Solid stroke got no value: a dash it takes later starts fitted.
    dash(&session, solid);
    assert!(fit(&session, solid));
}
