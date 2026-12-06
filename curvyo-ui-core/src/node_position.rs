//! The shown position of the selected anchors and the moves that type a new one
//! (`specs/0172-node-edit-overhaul` criteria 81 and 82, ADR notes N11).

use curvyo_document_core::{AnchorId, DisplayUnit, Length, NodeId, PathSnapshot, Point};

use crate::bar_length::format_bar_length;
use crate::display_unit_text::parse_length;
use crate::node_nudge::node_positions;
use crate::transform_commit::MAX_COORDINATE_MM;

/// The axis of a typed position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The X field.
    X,
    /// The Y field.
    Y,
}

/// The centre of the axis-aligned box of the selected anchors, handles ignored, in the frame the
/// rulers read; `None` when none of `nodes` resolves in `paths`. With the count of nodes found.
#[must_use]
pub fn shown(paths: &[PathSnapshot], nodes: &[(NodeId, AnchorId)]) -> Option<(Point, usize)> {
    let positions = node_positions(paths, nodes);
    let (first, rest) = positions.split_first()?;
    let (low, high) = rest
        .iter()
        .fold((first.2, first.2), |(low, high), &(_, _, p)| {
            (
                Point::new(low.x.min(p.x), low.y.min(p.y)),
                Point::new(high.x.max(p.x), high.y.max(p.y)),
            )
        });
    Some((
        Point::new(f64::midpoint(low.x, high.x), f64::midpoint(low.y, high.y)),
        positions.len(),
    ))
}

/// The text of the X and Y fields for `centre` in `unit`, without the unit symbol.
#[must_use]
pub fn shown_texts(centre: Point, unit: DisplayUnit) -> (String, String) {
    (
        format_bar_length(Length::from_mm(centre.x), unit),
        format_bar_length(Length::from_mm(centre.y), unit),
    )
}

/// What typing a value into X or Y comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum TypedPosition {
    /// Not a number ("Enter a number").
    NotANumber,
    /// The typed value, or a node it would move, lies beyond the coordinate limit.
    TooFar,
    /// The text equals the shown one: nothing is recorded.
    Unchanged,
    /// Each node's id and new position, ready for `Document::move_anchors`.
    Moves(Vec<(NodeId, AnchorId, Point)>),
}

/// Typing `text` (in `unit`) into the `axis` field while `nodes` are selected: every node moves by
/// the typed value minus the exact centre on that axis, the other axis untouched. A Spiro path's
/// controls go through the inverse of its transform, as a nudge does.
#[must_use]
pub fn type_position(
    paths: &[PathSnapshot],
    nodes: &[(NodeId, AnchorId)],
    axis: Axis,
    text: &str,
    unit: DisplayUnit,
) -> TypedPosition {
    let Some(typed) = parse_length(text, unit).map(Length::as_mm) else {
        return TypedPosition::NotANumber;
    };
    if !typed.is_finite() {
        return TypedPosition::NotANumber;
    }
    if typed.abs() > MAX_COORDINATE_MM {
        return TypedPosition::TooFar;
    }
    let Some((centre, _)) = shown(paths, nodes) else {
        return TypedPosition::NotANumber;
    };
    let (exact, shown_text) = match axis {
        Axis::X => (centre.x, shown_texts(centre, unit).0),
        Axis::Y => (centre.y, shown_texts(centre, unit).1),
    };
    let as_shown = parse_length(&shown_text, unit).map(Length::as_mm);
    if as_shown.is_some_and(|value| (value - typed).abs() <= 1e-9) {
        return TypedPosition::Unchanged;
    }
    let delta = typed - exact;
    let mut moves = Vec::new();
    for (path, anchor, point) in node_positions(paths, nodes) {
        let mut target = match axis {
            Axis::X => Point::new(point.x + delta, point.y),
            Axis::Y => Point::new(point.x, point.y + delta),
        };
        if target.x.abs() > MAX_COORDINATE_MM || target.y.abs() > MAX_COORDINATE_MM {
            return TypedPosition::TooFar;
        }
        if let Some(matrix) = paths
            .iter()
            .find(|p| p.id == path)
            .and_then(|snapshot| snapshot.spiro_transform.as_deref().copied())
        {
            let Some(inverse) = matrix.inverse_representable() else {
                return TypedPosition::NotANumber;
            };
            target = inverse.apply_point(target);
        }
        moves.push((path, anchor, target));
    }
    TypedPosition::Moves(moves)
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Angle, Document, NewAnchor};

    use super::*;

    fn setup(points: &[(f64, f64)]) -> (Document, Vec<PathSnapshot>, Vec<(NodeId, AnchorId)>) {
        let document = Document::new(1);
        let ids: Vec<AnchorId> = (1..)
            .map(|n| AnchorId::new(1, n))
            .take(points.len())
            .collect();
        let anchors: Vec<NewAnchor> = ids
            .iter()
            .zip(points)
            .map(|(&id, &(x, y))| NewAnchor::corner(id, Point::new(x, y)))
            .collect();
        let path = document.create_path(&anchors, false);
        let paths = vec![document.path(path).unwrap()];
        let nodes = ids.iter().map(|&id| (path, id)).collect();
        (document, paths, nodes)
    }

    fn moved(result: &TypedPosition) -> Vec<Point> {
        match result {
            TypedPosition::Moves(moves) => moves.iter().map(|m| m.2).collect(),
            other => panic!("moves expected, got {other:?}"),
        }
    }

    /// Criterion 81: one node shows its anchor, typing X moves it on that axis only.
    #[test]
    fn one_node_shows_its_anchor_and_x_moves_it_alone() {
        let (_, paths, nodes) = setup(&[(12.5, 40.0), (100.0, 100.0)]);
        let one = &nodes[..1];
        let (centre, count) = shown(&paths, one).unwrap();
        assert_eq!(
            (count, shown_texts(centre, DisplayUnit::Mm)),
            (1, ("12.5".into(), "40".into()))
        );
        let result = type_position(&paths, one, Axis::X, "20", DisplayUnit::Mm);
        let points = moved(&result);
        assert!((points[0].x - 20.0).abs() < 1e-9 && (points[0].y - 40.0).abs() < 1e-9);
    }

    /// Criterion 81: several nodes show the centre of the anchors' box; typing X moves all by the
    /// same difference.
    #[test]
    fn several_nodes_show_the_box_centre_and_move_together() {
        let (_, paths, nodes) = setup(&[(10.0, 10.0), (30.0, 50.0)]);
        let (centre, count) = shown(&paths, &nodes).unwrap();
        assert_eq!((count, centre), (2, Point::new(20.0, 30.0)));
        let points = moved(&type_position(
            &paths,
            &nodes,
            Axis::X,
            "25",
            DisplayUnit::Mm,
        ));
        assert!((points[0].x - 15.0).abs() < 1e-9 && (points[0].y - 10.0).abs() < 1e-9);
        assert!((points[1].x - 35.0).abs() < 1e-9 && (points[1].y - 50.0).abs() < 1e-9);
    }

    /// Criterion 81: the text that is already shown records nothing; the exact value is kept.
    #[test]
    fn the_shown_text_records_nothing() {
        let (_, paths, nodes) = setup(&[(12.500_04, 40.0)]);
        for same in ["12.5", " 12,5 ", "12.50", "1.25cm"] {
            assert_eq!(
                type_position(&paths, &nodes, Axis::X, same, DisplayUnit::Mm),
                TypedPosition::Unchanged,
                "{same:?}"
            );
        }
        assert!(matches!(
            type_position(&paths, &nodes, Axis::X, "12.6", DisplayUnit::Mm),
            TypedPosition::Moves(_)
        ));
    }

    /// Criterion 82: what every length field accepts, and nothing else.
    #[test]
    fn typed_text_follows_parse_length_and_refuses_the_rest() {
        let (_, paths, nodes) = setup(&[(0.0, 0.0)]);
        let x = |text, unit| moved(&type_position(&paths, &nodes, Axis::X, text, unit))[0].x;
        assert!((x("2 cm", DisplayUnit::Mm) - 20.0).abs() < 1e-9);
        assert!((x("0,5in", DisplayUnit::Mm) - 12.7).abs() < 1e-9);
        assert!((x("-3", DisplayUnit::Mm) + 3.0).abs() < 1e-9);
        for bad in ["12.5+3", "abc", "", "1e3"] {
            assert_eq!(
                type_position(&paths, &nodes, Axis::X, bad, DisplayUnit::Mm),
                TypedPosition::NotANumber,
                "{bad:?}"
            );
        }
        assert_eq!(
            type_position(&paths, &nodes, Axis::X, "10000001", DisplayUnit::Mm),
            TypedPosition::TooFar
        );
    }

    /// Criterion 82: beyond 1e7 mm for any node refuses the whole move.
    #[test]
    fn a_result_beyond_the_limit_for_any_node_refuses() {
        let (_, paths, nodes) = setup(&[(0.0, 0.0), (5_000_000.0, 0.0)]);
        // centre 2.5e6; typing 6e6 moves the second node to 8.5e6, still inside
        assert!(matches!(
            type_position(&paths, &nodes, Axis::X, "6000000", DisplayUnit::Mm),
            TypedPosition::Moves(_)
        ));
        // 9e6 would put the second node at 1.15e7
        assert_eq!(
            type_position(&paths, &nodes, Axis::X, "9000000", DisplayUnit::Mm),
            TypedPosition::TooFar
        );
    }

    /// A path with a placement transform moves along the document axis: the target goes through
    /// the inverse of the transform, to 1e-9 mm.
    #[test]
    fn a_transformed_path_moves_along_the_document_axis() {
        let (_, mut paths, nodes) = setup(&[(10.0, 0.0)]);
        let rotation = curvyo_document_core::Affine::rotation_about(
            Point::new(0.0, 0.0),
            Angle::from_radians(0.5),
        );
        paths[0].spiro_transform = Some(Box::new(rotation));
        let result = type_position(&paths, &nodes, Axis::X, "20", DisplayUnit::Mm);
        let local = moved(&result)[0];
        let back = rotation.apply_point(local);
        assert!((back.x - 20.0).abs() < 1e-9 && back.y.abs() < 1e-9);
    }
}
