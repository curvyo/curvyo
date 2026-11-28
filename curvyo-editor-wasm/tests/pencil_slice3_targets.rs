//! What the Pencil may edit at session level (`specs/0158-pen-display` slice 3): a deliberate
//! selection gesture makes the just-drawn stroke a target (criterion 13), only plain paths are
//! Continue, Redraw or Segment targets (criteria 13, 30), and every edit keeps the operation
//! membership (criterion 28, ADR 0095 amendment S8).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{
    Affine, AnchorId, CurveKind, Direction, Document, DocumentSize, FontKind, FontRef,
    GeneratedRecord, Length, NewAnchor, NewOperation, NewOutputPage, NodeId, Point, RectBounds,
    TextLayoutValues, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{RowPress, Session, Tool};

const CONTACT: f64 = 1.0;
const HOVER: f64 = 0.0;
const SEGMENT_NOTICE: &str =
    "Segment erase works on paths and shapes. Use Object to erase other things.";

/// One flat pen record at document point `at` (`tip` 0 or eraser 1).
fn record(session: &Session, at: Point, phase: f64, end: f64, time: f64) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px_per_mm = 1.0 / (unit.x - origin.x);
    vec![
        (at.x - origin.x) * px_per_mm,
        (at.y - origin.y) * px_per_mm,
        if phase == CONTACT { 0.5 } else { 0.0 },
        f64::NAN,
        f64::NAN,
        end,
        phase,
        0.0,
        time,
    ]
}

/// Contact samples through `points`, then a hover at the last; the eraser end when `eraser`.
fn through(session: &Session, points: &[Point], eraser: bool) -> Vec<f64> {
    let end = if eraser { 1.0 } else { 0.0 };
    let mut flat = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        flat.extend(record(session, p, CONTACT, end, i as f64 * 8.0));
    }
    #[allow(clippy::cast_precision_loss)]
    flat.extend(record(
        session,
        points[points.len() - 1],
        HOVER,
        end,
        points.len() as f64 * 8.0,
    ));
    flat
}

fn line(a: Point, b: Point, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / n as f64;
            Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

fn draw(session: &mut Session, a: Point, b: Point) {
    let flat = through(session, &line(a, b, 200), false);
    session.pen_samples(&flat);
}

/// A stroke from P's line near x = 50 out to y = 110 and back to the line near x = 90.
fn redraw_bump(session: &mut Session) {
    let mut stroke = line(Point::new(50.0, 100.5), Point::new(70.0, 110.0), 100);
    stroke.extend(line(Point::new(70.0, 110.0), Point::new(90.0, 100.5), 100));
    let flat = through(session, &stroke, false);
    session.pen_samples(&flat);
}

fn open(doc: &Document) -> Session {
    let mut session = Session::open(71, &pack(doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    session
}

fn blank() -> Session {
    let mut session = Session::new(1);
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    session
}

fn doc_of(session: &Session) -> Document {
    unpack(2, &session.pack("test").unwrap()).unwrap()
}

fn object_count(session: &Session) -> usize {
    doc_of(session).object_ids().len()
}

fn undo_name(session: &mut Session) -> Option<String> {
    session.history_target_name(Direction::Undo)
}

fn rid(id: NodeId) -> String {
    serde_json::to_string(&id).unwrap()
}

fn corner(tag: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(AnchorId::new(70, tag), Point::new(x, y))
}

fn straight(doc: &Document, tag: u64, a: (f64, f64), b: (f64, f64)) -> NodeId {
    doc.create_path(&[corner(tag, a.0, a.1), corner(tag + 1, b.0, b.1)], false)
}

/// A selection gesture on a session.
type Gesture = fn(&mut Session);

/// Makes one object in a document.
type Maker = fn(&Document) -> NodeId;

/// The Select or Node tool pressed and released at `at` (a click), or from `at` to `to` (a
/// marquee); the Pencil again afterwards.
fn gesture(session: &mut Session, tool: Tool, at: Point, to: Option<Point>) {
    session.set_tool(tool);
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    let end = to.unwrap_or(at);
    if to.is_some() {
        session.pointer_hover(Point::new(f64::midpoint(at.x, end.x), end.y), false, false);
        session.pointer_hover(end, false, false);
    }
    session.pointer_up(end, false, false);
    session.set_tool(Tool::Pencil);
}

// ------------------------------------------------------------ criterion 13: deliberate selection

#[test]
fn criterion_13_a_deliberate_selection_of_the_just_drawn_stroke_makes_it_a_target() {
    let a = Point::new(20.0, 100.0);
    let e = Point::new(60.0, 100.0);
    let gestures: [(&str, Gesture); 5] = [
        ("Select click", |s| {
            gesture(s, Tool::Select, Point::new(40.0, 100.0), None);
        }),
        ("Select marquee", |s| {
            gesture(
                s,
                Tool::Select,
                Point::new(10.0, 90.0),
                Some(Point::new(70.0, 110.0)),
            );
        }),
        ("Node click", |s| {
            gesture(s, Tool::Node, Point::new(40.0, 100.0), None);
        }),
        ("Layers row", |s| {
            let id = doc_of(s).object_ids()[0];
            s.press_layer_row(&rid(id), RowPress::Plain);
        }),
        ("Pencil tap", |s| {
            let flat = through(s, &[Point::new(40.0, 100.0)], false);
            s.pen_samples(&flat);
        }),
    ];
    for (name, select) in gestures {
        let mut session = blank();
        draw(&mut session, a, e);
        assert_eq!(
            session.selected_object_count(),
            1,
            "{name}: the stroke is selected"
        );
        select(&mut session);
        assert_eq!(session.selected_object_count(), 1, "{name}: still selected");
        draw(
            &mut session,
            Point::new(60.3, 100.0),
            Point::new(100.0, 100.0),
        );
        assert_eq!(object_count(&session), 1, "{name}: continued");
        assert_eq!(
            undo_name(&mut session).as_deref(),
            Some("Continue stroke"),
            "{name}"
        );
    }
}

#[test]
fn criterion_13_36_without_a_gesture_the_next_stroke_from_the_end_is_a_new_path() {
    let mut session = blank();
    draw(
        &mut session,
        Point::new(20.0, 100.0),
        Point::new(60.0, 100.0),
    );
    // A tool switch alone is no selection gesture.
    session.set_tool(Tool::Select);
    session.set_tool(Tool::Pencil);
    draw(
        &mut session,
        Point::new(60.3, 100.0),
        Point::new(100.0, 100.0),
    );
    assert_eq!(object_count(&session), 2);
    assert_eq!(undo_name(&mut session).as_deref(), Some("Pencil stroke"));
}

// ------------------------------------------------------------ criteria 13, 30: only plain paths

/// A generated object of a kind this build does not have, one open outline from (20, 100) to
/// (120, 100).
fn generated_line(doc: &Document) -> NodeId {
    doc.create_generated(
        &GeneratedRecord {
            kind: "future.generators/plate".into(),
            seed: 1,
            params: serde_json::Map::new(),
            parts: vec![vec![vec![0.0, 0.0, 0.0, 0.0, 100.0, 0.0, 100.0, 0.0]]],
            part_keys: Vec::new(),
            part_paints: std::collections::BTreeMap::new(),
        },
        Affine::translation(Vec2::new(20.0, 100.0)),
    )
    .unwrap()
}

/// A generated object of a kind this build does not have, one closed outline of 100 x 40 mm with
/// its top side on y = 100 from x = 20 to 120.
fn generated_square(doc: &Document) -> NodeId {
    let (w, h) = (100.0, 40.0);
    let square = vec![
        0.0, 0.0, 0.0, 0.0, w, 0.0, w, 0.0, w, 0.0, w, h, w, h, w, h, 0.0, h, 0.0, h, 0.0, h, 0.0,
        0.0, 0.0, 0.0,
    ];
    doc.create_generated(
        &GeneratedRecord {
            kind: "future.generators/plate".into(),
            seed: 1,
            params: serde_json::Map::new(),
            parts: vec![vec![square]],
            part_keys: Vec::new(),
            part_paints: std::collections::BTreeMap::new(),
        },
        Affine::translation(Vec2::new(20.0, 100.0)),
    )
    .unwrap()
}

fn curve_path(doc: &Document, kind: CurveKind) -> NodeId {
    let id = doc.create_path(
        &[
            corner(1, 20.0, 100.0),
            corner(2, 70.0, 100.0),
            corner(3, 120.0, 100.0),
        ],
        false,
    );
    doc.set_curve_kind(id, kind).unwrap();
    id
}

fn text(doc: &Document) -> NodeId {
    let missing = FontRef {
        family: "Nowhere Sans".to_owned(),
        style: "Regular".to_owned(),
        face_hash: "d".repeat(64),
        face_index: 0,
        kind: FontKind::Outline,
    };
    doc.create_text(
        "Hi",
        &missing,
        Length::from_mm(10.0),
        Affine::translation(Vec2::new(20.0, 100.0)),
        &TextLayoutValues::DEFAULT,
    )
    .unwrap()
}

#[test]
fn criteria_13_30_generated_objects_shapes_clones_texts_spiro_and_b_splines_are_no_targets() {
    let makers: [(&str, Maker); 7] = [
        ("generated", generated_square),
        ("open generated", generated_line),
        ("shape", |d| {
            d.create_rect(RectBounds::from_corners(
                Point::new(20.0, 100.0),
                Point::new(120.0, 140.0),
            ))
        }),
        ("clone", |d| {
            let source = straight(d, 10, (20.0, 60.0), (120.0, 60.0));
            d.linked_clone(&[source], &[]).unwrap()[0]
        }),
        ("text", text),
        ("Spiro", |d| curve_path(d, CurveKind::Spiro)),
        ("B-spline", |d| curve_path(d, CurveKind::BSpline)),
    ];
    for (name, make) in makers {
        let doc = Document::new(70);
        let id = make(&doc);
        let mut session = open(&doc);
        let before = object_count(&session);
        // No end glyphs or ring: the same frame as with Edit selected path off.
        session.press_layer_row(&rid(id), RowPress::Plain);
        let near_end = |session: &mut Session| {
            let flat = record(session, Point::new(120.3, 100.0), HOVER, 0.0, 0.0);
            session.pen_samples(&flat);
            session.draw_list().triangle_count()
        };
        let on = near_end(&mut session);
        session.set_pencil_edit_selected(false);
        let off = near_end(&mut session);
        session.set_pencil_edit_selected(true);
        assert_eq!(on, off, "{name}: no target cues");
        for stroke in 0..2 {
            session.press_layer_row(&rid(id), RowPress::Plain);
            assert_eq!(session.selected_object_count(), 1, "{name}: selected");
            if stroke == 0 {
                draw(
                    &mut session,
                    Point::new(120.3, 100.0),
                    Point::new(160.0, 100.0),
                );
            } else {
                redraw_bump(&mut session);
            }
            assert_eq!(
                undo_name(&mut session).as_deref(),
                Some("Pencil stroke"),
                "{name}: stroke {stroke} is a new path"
            );
            assert_eq!(object_count(&session), before + stroke + 1, "{name}");
        }
    }
}

#[test]
fn criterion_30_a_generated_object_under_the_segment_eraser_is_left_alone_with_the_notice_once() {
    let doc = Document::new(70);
    let generated = generated_square(&doc);
    straight(&doc, 20, (40.0, 80.0), (40.0, 150.0));
    let mut session = open(&doc);
    session.set_pencil_erase_segment(true);
    let json = String::from_utf8(doc_of(&session).export_json().unwrap()).unwrap();
    let steps = session.history_len();
    for round in 0..2 {
        let flat = through(
            &session,
            &line(Point::new(30.0, 95.0), Point::new(30.0, 105.0), 20),
            true,
        );
        session.pen_samples(&flat);
        assert_eq!(session.history_len(), steps, "no undo step");
        let after = String::from_utf8(doc_of(&session).export_json().unwrap()).unwrap();
        assert_eq!(after, json, "nothing changed");
        assert!(doc_of(&session).is_generated(generated));
        let notice = session.take_unsupported_width_notice();
        if round == 0 {
            assert_eq!(notice, SEGMENT_NOTICE);
        } else {
            assert_eq!(notice, "", "the notice shows once");
        }
    }
}

// ------------------------------------------------------------ criterion 28: operation membership

/// A laser page with one Cut operation holding `members`; the manufacturing and the operation.
fn operation_with(doc: &Document, members: &[NodeId]) -> (NodeId, NodeId) {
    let made = doc
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let page = doc.pages().into_iter().find(|p| p.id == made.id).unwrap();
    let manufacturing = page.kind.manufacturing().unwrap();
    let targets: Vec<Vec<NodeId>> = members.iter().map(|&m| vec![m]).collect();
    let op = doc
        .add_operation(
            manufacturing,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &targets,
        )
        .unwrap();
    (manufacturing, op)
}

fn members_of(session: &Session, manufacturing: NodeId, op: NodeId) -> Vec<NodeId> {
    let doc = doc_of(session);
    let mut members: Vec<NodeId> = doc
        .operations(manufacturing)
        .unwrap()
        .into_iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .into_iter()
        .flatten()
        .collect();
    members.sort_by_key(|id| format!("{id:?}"));
    members
}

#[test]
fn criterion_28_segment_erase_pieces_keep_every_operation_membership_in_one_step() {
    let doc = Document::new(70);
    let p = straight(&doc, 1, (20.0, 100.0), (120.0, 100.0));
    let lines = [
        straight(&doc, 3, (50.0, 80.0), (50.0, 120.0)),
        straight(&doc, 5, (90.0, 80.0), (90.0, 120.0)),
    ];
    let (m, cut) = operation_with(&doc, &[p, lines[0]]);
    let (m2, engrave) = operation_with(&doc, &[p]);
    let mut session = open(&doc);
    session.set_pencil_erase_segment(true);
    let steps = session.history_len();
    let flat = through(
        &session,
        &line(Point::new(70.0, 95.0), Point::new(70.0, 105.0), 20),
        true,
    );
    session.pen_samples(&flat);
    assert_eq!(session.history_len(), steps + 1, "one step");
    assert_eq!(undo_name(&mut session).as_deref(), Some("Erase"));
    let after = doc_of(&session);
    let pieces: Vec<NodeId> = after
        .object_ids()
        .into_iter()
        .filter(|id| *id != lines[0] && *id != lines[1])
        .collect();
    assert_eq!(pieces.len(), 2);
    let mut expected_cut = vec![lines[0], pieces[0], pieces[1]];
    expected_cut.sort_by_key(|id| format!("{id:?}"));
    let mut expected_engrave = pieces.clone();
    expected_engrave.sort_by_key(|id| format!("{id:?}"));
    assert_eq!(members_of(&session, m, cut), expected_cut);
    assert_eq!(members_of(&session, m2, engrave), expected_engrave);
    // Undo restores P with its memberships; the pieces' entries go with them.
    session.undo();
    let mut restored = vec![p, lines[0]];
    restored.sort_by_key(|id| format!("{id:?}"));
    assert_eq!(members_of(&session, m, cut), restored);
    assert_eq!(members_of(&session, m2, engrave), vec![p]);
}

#[test]
fn criterion_28_continue_and_redraw_keep_the_path_and_its_membership() {
    let doc = Document::new(70);
    let p = straight(&doc, 1, (20.0, 100.0), (120.0, 100.0));
    let (m, op) = operation_with(&doc, &[p]);
    let mut session = open(&doc);
    session.press_layer_row(&rid(p), RowPress::Plain);
    draw(
        &mut session,
        Point::new(120.3, 100.0),
        Point::new(160.0, 100.0),
    );
    assert_eq!(undo_name(&mut session).as_deref(), Some("Continue stroke"));
    assert_eq!(members_of(&session, m, op), vec![p]);
    redraw_bump(&mut session);
    assert_eq!(undo_name(&mut session).as_deref(), Some("Redraw stroke"));
    assert_eq!(object_count(&session), 1);
    assert_eq!(members_of(&session, m, op), vec![p]);
}
