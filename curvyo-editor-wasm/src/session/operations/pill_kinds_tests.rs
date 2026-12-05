//! The operation pill and its hover × behave the same on every output page kind
//! (`specs/0171-machine-list-and-pills` criteria 9 to 13): one test body, run per kind.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use curvyo_render_core::Glyph;

use super::super::{Session, Tool};

/// A page kind: its process, the two operation kinds the tests press and their symbols.
struct Kind {
    process: &'static str,
    kinds: [&'static str; 2],
    glyphs: [Glyph; 2],
}

const KINDS: [Kind; 4] = [
    Kind {
        process: "curvyo.laser",
        kinds: ["cut", "engrave"],
        glyphs: [Glyph::Cut, Glyph::Engrave],
    },
    Kind {
        process: "curvyo.cutter",
        kinds: ["cut", "draw"],
        glyphs: [Glyph::Cut, Glyph::Draw],
    },
    Kind {
        process: "curvyo.embroidery",
        kinds: ["satin", "tatami_fill"],
        glyphs: [Glyph::Satin, Glyph::TatamiFill],
    },
    Kind {
        process: "curvyo.cnc",
        kinds: ["profile_outside", "profile_inside"],
        glyphs: [Glyph::ProfileOutside, Glyph::ProfileInside],
    },
];

fn square(s: &mut Session, left: f64) -> NodeId {
    let origin = s.active_page().origin;
    let at = |x: f64| {
        Point::new(
            origin.x + x,
            origin.y + 40.0 + if x > left { 20.0 } else { 0.0 },
        )
    };
    s.recording_unguarded(|this| {
        this.document
            .create_rect(RectBounds::from_corners(at(left), at(left + 20.0)))
    })
}

/// A page of `kind` with two squares: the first in both operations, the second in the first
/// only; nothing selected, a frame drawn.
fn setup(kind: &Kind) -> (Session, NodeId, NodeId) {
    let mut s = Session::new(171_001);
    s.add_page_of_kind(kind.process, None).unwrap();
    s.resize_viewport(1000.0, 800.0);
    let origin = s.active_page().origin;
    let (sx, sy) = s.view().document_to_screen(origin);
    s.begin_pan(sx, sy);
    s.pan_to(100.0, 100.0);
    s.end_pan();
    let a = square(&mut s, 20.0);
    let b = square(&mut s, 80.0);
    s.set_tool(Tool::Select);
    s.selection.set(&[a, b]);
    s.press_operation_kind(kind.kinds[0], true).unwrap();
    s.selection.set(&[a]);
    s.press_operation_kind(kind.kinds[1], true).unwrap();
    s.selection.set(&[]);
    let _ = s.draw_list();
    (s, a, b)
}

fn cells_of(s: &Session, item: NodeId) -> Vec<Glyph> {
    s.pill_cell_centres()
        .into_iter()
        .filter(|(i, _, _)| *i == item)
        .map(|(_, g, _)| g)
        .collect()
}

fn cell(s: &Session, item: NodeId, glyph: Glyph) -> Point {
    s.pill_cell_centres()
        .into_iter()
        .find(|(i, g, _)| *i == item && *g == glyph)
        .map_or_else(
            || panic!("no cell {glyph:?} of {item:?}: {:?}", s.pill_cell_centres()),
            |(_, _, at)| at,
        )
}

fn click(s: &mut Session, at: Point) {
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    let _ = s.draw_list();
}

#[test]
fn every_kind_draws_one_pill_cell_per_operation() {
    for kind in &KINDS {
        let (s, a, b) = setup(kind);
        let mut two = cells_of(&s, a);
        two.sort_by_key(|g| *g as u8);
        let mut want = kind.glyphs.to_vec();
        want.sort_by_key(|g| *g as u8);
        assert_eq!(two, want, "{}: two operations, two cells", kind.process);
        assert_eq!(
            cells_of(&s, b),
            vec![kind.glyphs[0]],
            "{}: one operation, one cell",
            kind.process
        );
    }
}

#[test]
fn every_kind_removes_by_the_hover_cross_in_five_steps() {
    for kind in &KINDS {
        let (mut s, a, _) = setup(kind);
        let name = kind.process;
        let at = cell(&s, a, kind.glyphs[1]);
        s.pointer_hover(at, false, false);
        assert_eq!(s.pill_hovered(), Some((a, kind.glyphs[1])), "{name}: hover");
        click(&mut s, at);
        assert_eq!(s.pill_armed(), Some((a, kind.glyphs[1])), "{name}: armed");
        let steps = s.undo_len();
        click(&mut s, at);
        assert_eq!(s.undo_len(), steps + 1, "{name}: one undo step");
        assert!(
            s.history_target_name(Direction::Undo)
                .unwrap()
                .starts_with("Remove from "),
            "{name}: step name"
        );
        assert_eq!(cells_of(&s, a), vec![kind.glyphs[0]], "{name}: cell gone");
        s.undo();
        let _ = s.draw_list();
        assert_eq!(cells_of(&s, a).len(), 2, "{name}: undo");
        s.redo();
        let _ = s.draw_list();
        assert_eq!(cells_of(&s, a), vec![kind.glyphs[0]], "{name}: redo");
    }
}

#[test]
fn every_kind_disarms_on_leaving_escape_and_a_press_elsewhere() {
    for kind in &KINDS {
        let (mut s, a, _) = setup(kind);
        let name = kind.process;
        let at = cell(&s, a, kind.glyphs[0]);
        let away = Point::new(at.x, at.y - 200.0);
        s.pointer_hover(at, false, false);
        click(&mut s, at);
        s.pointer_hover(away, false, false);
        assert!(s.pill_armed().is_none(), "{name}: leaving the cell");
        s.pointer_hover(at, false, false);
        click(&mut s, at);
        s.escape();
        assert!(s.pill_armed().is_none(), "{name}: Escape");
        s.pointer_hover(at, false, false);
        click(&mut s, at);
        click(&mut s, away);
        assert!(s.pill_armed().is_none(), "{name}: a press elsewhere");
        assert_eq!(cells_of(&s, a).len(), 2, "{name}: nothing removed");
    }
}

#[test]
fn every_kind_shows_a_grouped_object_without_a_cross() {
    for kind in &KINDS {
        let mut s = Session::new(171_002);
        s.add_page_of_kind(kind.process, None).unwrap();
        s.resize_viewport(1000.0, 800.0);
        let a = square(&mut s, 20.0);
        let b = square(&mut s, 80.0);
        s.set_tool(Tool::Select);
        s.selection.set(&[a, b]);
        s.group_selection();
        s.press_operation_kind(kind.kinds[0], true).unwrap();
        s.selection.set(&[]);
        let _ = s.draw_list();
        // The members hold their symbol through the group: no cell can remove it.
        assert!(
            s.pill_cell_centres().is_empty(),
            "{}: {:?}",
            kind.process,
            s.pill_cell_centres()
        );
    }
}

#[test]
fn every_kind_follows_the_operations_view() {
    for kind in &KINDS {
        let (mut s, a, _) = setup(kind);
        let page = s.active_page().id;
        assert!(!cells_of(&s, a).is_empty(), "{}: shown", kind.process);
        s.toggle_operations_view(&page);
        let _ = s.draw_list();
        assert!(cells_of(&s, a).is_empty(), "{}: view off", kind.process);
    }
}
