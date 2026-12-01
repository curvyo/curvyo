//! The Manual stitch (`specs/0160-embroidery` criterion 36, `adrs.md` EM13): the needle goes down
//! at each node of an item's line in path order, nothing added.

use crate::plan::ItemOutline;

/// The needle points of `outline` (page mm): its nodes in path order, the handles ignored, a
/// closed outline back on its first node. No ties and no points between nodes; the plan splits a
/// step longer than the maximum stitch.
#[must_use]
pub(crate) fn manual_stitch(outline: &ItemOutline) -> Vec<kurbo::Point> {
    let mut points: Vec<kurbo::Point> = outline
        .anchors
        .iter()
        .map(|&(p, _, _)| kurbo::Point::new(p.x, p.y))
        .collect();
    if outline.closed && points.len() > 1 {
        points.push(points[0]);
    }
    points
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Point, Vec2};

    use super::*;

    #[test]
    fn the_needle_goes_down_at_each_node_and_a_closed_path_returns_to_its_first() {
        let node = |x: f64, y: f64| (Point::new(x, y), Vec2::new(3.0, 1.0), Vec2::ZERO);
        let zigzag = ItemOutline {
            anchors: vec![
                node(0.0, 0.0),
                node(5.0, 4.0),
                node(10.0, 0.0),
                node(15.0, 4.0),
                node(20.0, 0.0),
            ],
            closed: false,
        };
        let points = manual_stitch(&zigzag);
        assert_eq!(points.len(), 5, "criterion 36: the handles ignored");
        assert_eq!(points[1], kurbo::Point::new(5.0, 4.0));
        let ring = ItemOutline {
            closed: true,
            ..zigzag
        };
        let points = manual_stitch(&ring);
        assert_eq!(points.len(), 6);
        assert_eq!(points[5], points[0]);
    }
}
