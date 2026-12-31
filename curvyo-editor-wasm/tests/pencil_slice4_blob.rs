//! Blob at session level (`specs/0158-pen-display` slice 4 part 4b, criteria 15 to 20): shapes of
//! the outline brushes' look are drawn into a document, a Marker stroke is fed as flat
//! `PenSample` records with Blob on, and what merges, what stays, the step and the memberships
//! are read back.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Color, Direction, Document, DocumentSize, NewAnchor, NewOperation, NewOutputPage,
    NodeId, PathSnapshot, Point, RectBounds, Style, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::Brush;

fn record(session: &Session, at: Point, phase: f64, time: f64) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px_per_mm = 1.0 / (unit.x - origin.x);
    vec![
        (at.x - origin.x) * px_per_mm,
        (at.y - origin.y) * px_per_mm,
        f64::NAN,
        f64::NAN,
        f64::NAN,
        0.0,
        phase,
        0.0,
        time,
    ]
}

/// A Marker stroke along the line from `a` to `b` (400 samples), then a hover.
fn stroke(session: &mut Session, a: Point, b: Point) {
    let mut flat = Vec::new();
    for i in 0..=400 {
        let t = f64::from(i) / 400.0;
        let p = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        flat.extend(record(session, p, 1.0, f64::from(i) * 8.0));
    }
    flat.extend(record(session, b, 0.0, 3300.0));
    session.pen_samples(&flat);
}

/// The look of an outline-brush shape: a new path's stroke colour as Fill Solid, Stroke off.
fn blob_style() -> Style {
    let mut style = Style::default();
    style.fill.enabled = true;
    style.fill.color = style.stroke.color;
    style.fill.opacity = style.stroke.opacity;
    style.stroke.enabled = false;
    style
}

/// A closed square of side `side` at `(x, y)` with `style`, anchor ids from `first`.
fn square(doc: &Document, (x, y, side): (f64, f64, f64), style: &Style, first: u64) -> NodeId {
    let anchors: Vec<NewAnchor> = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)]
        .iter()
        .enumerate()
        .map(|(i, &(dx, dy))| {
            NewAnchor::corner(
                AnchorId::new(70, first + i as u64),
                Point::new(x + dx, y + dy),
            )
        })
        .collect();
    doc.create_outlines(&[(anchors, true)], style).unwrap()
}

fn open(doc: &Document) -> Session {
    let mut session = Session::open(71, &pack(doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    session.set_pencil_brush(Brush::Marker);
    session.set_pencil_blob(true);
    session
}

fn doc_of(session: &Session) -> Document {
    unpack(2, &session.pack("test").unwrap()).unwrap()
}

fn paths(session: &Session) -> Vec<PathSnapshot> {
    let doc = doc_of(session);
    doc.object_ids()
        .into_iter()
        .filter_map(|id| doc.path(id))
        .collect()
}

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
    doc_of(session)
        .operations(manufacturing)
        .unwrap()
        .into_iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .into_iter()
        .flatten()
        .collect()
}

#[test]
fn c15_blob_is_off_by_default_and_kept_across_brushes() {
    let mut session = Session::new(1);
    assert!(!session.pencil_blob());
    session.set_pencil_blob(true);
    session.set_pencil_brush(Brush::Round);
    session.set_pencil_brush(Brush::Calligraphy);
    assert!(session.pencil_blob(), "kept while Round hides it");
    // Off, two overlapping strokes are two shapes.
    session.set_pencil_blob(false);
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    stroke(&mut session, Point::new(20.0, 50.0), Point::new(80.0, 50.0));
    stroke(&mut session, Point::new(50.0, 20.0), Point::new(50.0, 80.0));
    assert_eq!(paths(&session).len(), 2);
}

#[test]
fn c17_c18_the_merge_is_one_new_shape_in_the_lowest_place_in_one_step() {
    let doc = Document::new(70);
    let mut lowest_style = blob_style();
    lowest_style.stroke.width = curvyo_document_core::Length::from_mm(0.7);
    let low = square(&doc, (40.0, 40.0, 10.0), &lowest_style, 0);
    let between = doc.create_rect(RectBounds {
        origin: Point::new(150.0, 150.0),
        width: curvyo_document_core::Length::from_mm(5.0),
        height: curvyo_document_core::Length::from_mm(5.0),
    });
    let high = square(&doc, (60.0, 40.0, 10.0), &blob_style(), 10);
    let (m, op) = operation_with(&doc, &[low]);
    let mut session = open(&doc);
    let before = doc_of(&session).object_ids();
    stroke(&mut session, Point::new(30.0, 45.0), Point::new(80.0, 45.0));
    let after = doc_of(&session);
    let ids = after.object_ids();
    assert_eq!(ids.len(), 2, "the union and the rectangle between");
    let merged = ids.iter().copied().find(|&id| id != between).unwrap();
    assert!(!before.contains(&merged), "a new id");
    assert_eq!(
        ids[0], merged,
        "in the lowest candidate's place, the rectangle stays above it"
    );
    let path = after.path(merged).unwrap();
    assert!(
        (path.style.stroke.width.as_mm() - 0.7).abs() < 1e-9,
        "the lowest's style"
    );
    // Refitted: the squares' corners stay nodes, the stroke's round ends are curves.
    for corner in [(40.0, 40.0), (50.0, 50.0), (60.0, 40.0), (70.0, 50.0)] {
        assert!(
            path.anchors
                .iter()
                .any(|a| (a.point.x - corner.0).abs() < 1e-9 && (a.point.y - corner.1).abs() < 1e-9),
            "corner {corner:?} kept"
        );
    }
    assert!(
        path.anchors
            .iter()
            .any(|a| a.handle_in.length() > 0.0 || a.handle_out.length() > 0.0),
        "curves, not a polyline"
    );
    assert_eq!(
        members_of(&session, m, op),
        vec![merged],
        "the lowest's operation"
    );
    assert_eq!(session.selected_object_count(), 1);
    assert_eq!(
        session.history_target_name(Direction::Undo).as_deref(),
        Some("Marker stroke")
    );
    let shape_before = doc.path(low).unwrap();
    session.undo();
    let undone = doc_of(&session);
    assert_eq!(
        undone.object_ids(),
        before,
        "every candidate back with its id and place"
    );
    assert_eq!(undone.path(low).unwrap().anchors, shape_before.anchors);
    assert!(undone.path(high).is_some());
    assert_eq!(members_of(&session, m, op), vec![low]);
    session.redo();
    let redone = doc_of(&session);
    assert_eq!(redone.object_ids(), ids);
    assert_eq!(
        redone.path(merged).unwrap().anchors,
        path.anchors,
        "the same result"
    );
}

#[test]
fn c19_a_stroke_that_overlaps_nothing_is_added_alone() {
    let doc = Document::new(70);
    let far = square(&doc, (150.0, 150.0, 10.0), &blob_style(), 0);
    // Touches the stroke's region only at its round end's far point: no overlap.
    let mut session = open(&doc);
    stroke(&mut session, Point::new(20.0, 50.0), Point::new(80.0, 50.0));
    let ids = doc_of(&session).object_ids();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&far));
    assert_eq!(
        doc_of(&session).path(far).unwrap().anchors,
        doc.path(far).unwrap().anchors
    );
}

#[test]
fn c20_shapes_that_are_no_candidates_are_never_changed() {
    let doc = Document::new(70);
    let mut red = blob_style();
    red.fill.color = Color { r: 200, g: 0, b: 0 };
    let other_colour = square(&doc, (30.0, 45.0, 6.0), &red, 0);
    let mut stroked = blob_style();
    stroked.stroke.enabled = true;
    let with_stroke = square(&doc, (40.0, 45.0, 6.0), &stroked, 10);
    let mut faint = blob_style();
    faint.fill.opacity = curvyo_document_core::Opacity::new(0.5).unwrap();
    let other_opacity = square(&doc, (50.0, 45.0, 6.0), &faint, 20);
    let locked = square(&doc, (60.0, 45.0, 6.0), &blob_style(), 30);
    doc.set_node_locked(&[locked], true).unwrap();
    let hidden = square(&doc, (70.0, 45.0, 6.0), &blob_style(), 40);
    doc.set_node_visible(&[hidden], false).unwrap();
    let rect = doc.create_rect(RectBounds {
        origin: Point::new(80.0, 45.0),
        width: curvyo_document_core::Length::from_mm(6.0),
        height: curvyo_document_core::Length::from_mm(6.0),
    });
    let others = [
        other_colour,
        with_stroke,
        other_opacity,
        locked,
        hidden,
        rect,
    ];
    let mut session = open(&doc);
    stroke(
        &mut session,
        Point::new(20.0, 48.0),
        Point::new(100.0, 48.0),
    );
    let after = doc_of(&session);
    let ids = after.object_ids();
    assert_eq!(
        ids.len(),
        others.len() + 1,
        "the stroke is a shape of its own"
    );
    for id in others {
        assert!(ids.contains(&id));
        assert_eq!(after.object(id), doc.object(id), "unchanged");
    }
    assert_eq!(session.take_unsupported_width_notice(), "", "no notice");
}

#[test]
fn c20_a_shape_on_another_layer_is_never_merged() {
    let doc = Document::new(70);
    let back = doc.new_layer(None);
    doc.set_draw_parent(Some(back));
    let below = square(&doc, (40.0, 45.0, 10.0), &blob_style(), 0);
    let front = doc.new_layer(None);
    let mut session = open(&doc);
    assert_eq!(session.active_layer(), Some(front));
    stroke(&mut session, Point::new(30.0, 50.0), Point::new(80.0, 50.0));
    let after = doc_of(&session);
    assert_eq!(after.object_ids().len(), 2);
    assert_eq!(after.object(below), doc.object(below));
}

#[test]
fn edge_two_earlier_merges_and_a_shape_overlapped_twice_merge_into_one() {
    let mut session = open(&Document::new(70));
    stroke(&mut session, Point::new(20.0, 50.0), Point::new(80.0, 50.0));
    stroke(&mut session, Point::new(20.0, 70.0), Point::new(80.0, 70.0));
    assert_eq!(paths(&session).len(), 2);
    // A U-turn that crosses both twice.
    let mut flat = Vec::new();
    let points: Vec<Point> = (0..=600)
        .map(|i| {
            let t = f64::from(i) / 600.0;
            if t < 0.5 {
                Point::new(30.0, 40.0 + 80.0 * t)
            } else {
                Point::new(30.0 + 40.0 * (t - 0.5), 80.0 - 80.0 * (t - 0.5))
            }
        })
        .collect();
    for (i, p) in points.iter().enumerate() {
        flat.extend(record(&session, *p, 1.0, i as f64 * 8.0));
    }
    flat.extend(record(&session, points[600], 0.0, 5000.0));
    session.pen_samples(&flat);
    assert_eq!(paths(&session).len(), 1, "one object");
}

#[test]
fn c20_members_of_a_group_at_any_depth_are_never_merged() {
    let doc = Document::new(70);
    let a = square(&doc, (30.0, 45.0, 10.0), &blob_style(), 0);
    let b = square(&doc, (50.0, 45.0, 10.0), &blob_style(), 10);
    let c = square(&doc, (70.0, 45.0, 10.0), &blob_style(), 20);
    let inner = doc.group_objects(&[a, b]).unwrap();
    let outer = doc.group_objects(&[inner, c]).unwrap();
    let mut session = open(&doc);
    stroke(&mut session, Point::new(20.0, 50.0), Point::new(90.0, 50.0));
    let after = doc_of(&session);
    assert!(after.is_group(inner) && after.is_group(outer));
    for id in [a, b, c] {
        assert_eq!(after.object(id), doc.object(id), "member unchanged");
    }
    assert_eq!(
        after.object_ids().len(),
        4,
        "the stroke is a shape of its own"
    );
}

/// The outline of `path` (every subpath) flattened, 16 points per segment, and its length.
fn outline_length(path: &PathSnapshot) -> f64 {
    path.subpaths()
        .map(|sub| {
            let nodes = sub.anchors;
            (0..nodes.len())
                .map(|i| {
                    let (from, to) = (&nodes[i], &nodes[(i + 1) % nodes.len()]);
                    let (c1, c2) = (
                        Point::new(
                            from.point.x + from.handle_out.x,
                            from.point.y + from.handle_out.y,
                        ),
                        Point::new(to.point.x + to.handle_in.x, to.point.y + to.handle_in.y),
                    );
                    let at = |t: f64| {
                        let u = 1.0 - t;
                        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        Point::new(
                            w[0] * from.point.x + w[1] * c1.x + w[2] * c2.x + w[3] * to.point.x,
                            w[0] * from.point.y + w[1] * c1.y + w[2] * c2.y + w[3] * to.point.y,
                        )
                    };
                    (0..16)
                        .map(|k| {
                            let (p, q) = (at(f64::from(k) / 16.0), at(f64::from(k + 1) / 16.0));
                            libm::hypot(q.x - p.x, q.y - p.y)
                        })
                        .sum::<f64>()
                })
                .sum::<f64>()
        })
        .sum()
}

#[test]
fn c17_three_pressure_strokes_merged_are_curves_of_one_node_per_two_mm() {
    let mut session = open(&Document::new(70));
    for (k, (a, b)) in [
        (Point::new(20.0, 50.0), Point::new(120.0, 60.0)),
        (Point::new(30.0, 30.0), Point::new(60.0, 90.0)),
        (Point::new(90.0, 30.0), Point::new(70.0, 90.0)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut flat = Vec::new();
        for i in 0..=400 {
            let t = f64::from(i) / 400.0;
            let p = Point::new(
                a.x + (b.x - a.x) * t,
                a.y + (b.y - a.y) * t + 4.0 * libm::sin(t * 12.0),
            );
            let mut r = record(&session, p, 1.0, f64::from(i) * 8.0 + 10_000.0 * k as f64);
            r[2] = 0.5 + 0.4 * libm::sin(std::f64::consts::TAU * 2.0 * t);
            flat.extend(r);
        }
        flat.extend(record(&session, b, 0.0, 3300.0 + 10_000.0 * k as f64));
        session.pen_samples(&flat);
    }
    let all = paths(&session);
    assert_eq!(all.len(), 1, "the three strokes are one shape");
    let nodes = all[0].all_anchors().count();
    let length = outline_length(&all[0]);
    println!(
        "BLOB three pressure strokes: {nodes} nodes, {length:.0} mm, {:.2} mm per node",
        length / nodes as f64
    );
    assert!(
        all[0].all_anchors().any(|a| a.handle_in.length() > 0.0),
        "curves, not a polyline"
    );
    assert!(
        length / nodes as f64 >= 2.0,
        "{nodes} nodes on {length:.0} mm"
    );
}
