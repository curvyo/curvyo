//! A generated object's outline as a path snapshot, for a ghost or a live preview.

use curvyo_document_core::{
    Affine, GeneratedRecord, GeneratedSnapshot, NodeId, PathSnapshot, Point, Style,
};

/// The outline of `snapshot` as one compound path in the style `style`, its id the object's own,
/// with the paint runs of its parts (a code's Background and Finder colour); `None` for a record
/// without a subpath.
#[must_use]
pub fn outline_path(snapshot: &GeneratedSnapshot, style: Style) -> Option<PathSnapshot> {
    snapshot.outlines().into_iter().flatten().next()?;
    Some(curvyo_document_core::generated_path(snapshot, style))
}

/// The outline `record` would have placed with its origin at `at`: what the Generators tool's ghost
/// draws under the pointer.
#[must_use]
pub fn ghost_path(record: &GeneratedRecord, at: Point) -> Option<PathSnapshot> {
    let snapshot = GeneratedSnapshot {
        id: NodeId::NONE,
        record: record.clone(),
        frame: Affine::new(1.0, 0.0, 0.0, 1.0, at.x, at.y),
        series: None,
    };
    // The ghost is an outline only: no part paints.
    outline_path(&snapshot, Style::default()).map(|mut path| {
        path.paint_runs.clear();
        path
    })
}

/// A kind's default ghost drawn as SVG path data, for a Library tile (`0151` slice 4 item 2).
#[derive(Debug, Clone, PartialEq)]
pub struct GhostTile {
    /// Path data in millimetres, moved so its bounding box starts at the origin; each outline is
    /// closed or left open as stored.
    pub d: String,
    /// The bounding box's width in millimetres.
    pub width: f64,
    /// The bounding box's height in millimetres.
    pub height: f64,
}

/// The outline of `record` as a [`GhostTile`], `None` for a record without a drawn outline.
#[must_use]
pub fn ghost_tile(record: &GeneratedRecord) -> Option<GhostTile> {
    use std::fmt::Write as _;
    let path = ghost_path(record, Point::new(0.0, 0.0))?;
    let points = path.all_anchors().map(|anchor| anchor.point);
    let (mut min, mut max) = (
        Point::new(f64::MAX, f64::MAX),
        Point::new(f64::MIN, f64::MIN),
    );
    for point in points {
        min = Point::new(min.x.min(point.x), min.y.min(point.y));
        max = Point::new(max.x.max(point.x), max.y.max(point.y));
    }
    if min.x > max.x {
        return None;
    }
    let at = |point: Point, offset: curvyo_document_core::Vec2| {
        (point.x + offset.x - min.x, point.y + offset.y - min.y)
    };
    let mut d = String::new();
    for subpath in path.subpaths() {
        let Some(first) = subpath.anchors.first() else {
            continue;
        };
        let (x, y) = at(first.point, curvyo_document_core::Vec2::ZERO);
        let _ = write!(d, "M{x:.2} {y:.2}");
        let curve = |d: &mut String,
                     from: &curvyo_document_core::AnchorSnapshot,
                     to: &curvyo_document_core::AnchorSnapshot| {
            if from.handle_out == curvyo_document_core::Vec2::ZERO
                && to.handle_in == curvyo_document_core::Vec2::ZERO
            {
                let (x, y) = at(to.point, curvyo_document_core::Vec2::ZERO);
                let _ = write!(d, "L{x:.2} {y:.2}");
            } else {
                let (x1, y1) = at(from.point, from.handle_out);
                let (x2, y2) = at(to.point, to.handle_in);
                let (x, y) = at(to.point, curvyo_document_core::Vec2::ZERO);
                let _ = write!(d, "C{x1:.2} {y1:.2} {x2:.2} {y2:.2} {x:.2} {y:.2}");
            }
        };
        for pair in subpath.anchors.windows(2) {
            curve(&mut d, &pair[0], &pair[1]);
        }
        if subpath.closed {
            if let Some(last) = subpath.anchors.last() {
                curve(&mut d, last, first);
            }
            d.push('Z');
        }
    }
    Some(GhostTile {
        d,
        width: max.x - min.x,
        height: max.y - min.y,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::ExtensionSettings;
    use crate::instance::{find_kind, new_record};

    #[test]
    fn the_ghost_of_a_rounded_box_has_no_slits() {
        let found = find_kind(
            &ExtensionSettings::default(),
            "curvyo.generators/rounded-box",
        )
        .expect("rounded box");
        let ghost = crate::instance::new_ghost_record(&found).expect("ghost");
        let (real, _) = new_record(&found).expect("defaults");
        let ghost = ghost_path(&ghost, Point::new(0.0, 0.0)).expect("outline");
        let real = ghost_path(&real, Point::new(0.0, 0.0)).expect("outline");
        assert_eq!(ghost.extra_subpaths.len(), real.extra_subpaths.len());
        assert!(
            ghost.anchors.len() <= 4 + 1,
            "the strip is a plain rectangle"
        );
        assert!(real.anchors.len() > 100, "the real strip carries its slits");
    }

    #[test]
    fn the_ghost_of_a_box_is_its_plates_around_the_pointer() {
        let found = find_kind(&ExtensionSettings::default(), "curvyo.generators/box").expect("box");
        let (record, _) = new_record(&found).expect("defaults");
        let path = ghost_path(&record, Point::new(500.0, 300.0)).expect("outline");
        // Five plates: the first outline and four more, none of them the bounding box.
        assert_eq!(path.extra_subpaths.len(), 4);
        assert!(path.anchors.len() > 4, "the real outline has fingers");
        let xs: Vec<f64> = path.all_anchors().map(|anchor| anchor.point.x).collect();
        let (min, max) = (
            xs.iter().copied().fold(f64::MAX, f64::min),
            xs.iter().copied().fold(f64::MIN, f64::max),
        );
        assert!(
            (f64::midpoint(min, max) - 500.0).abs() < 1.0,
            "centred on the pointer"
        );
    }

    #[test]
    fn a_kinds_ghost_tile_is_path_data_from_the_origin() {
        let found =
            find_kind(&ExtensionSettings::default(), "curvyo.generators/gear").expect("gear");
        let record = crate::instance::new_ghost_record(&found).expect("ghost");
        let tile = ghost_tile(&record).expect("tile");
        assert!(
            tile.d.starts_with('M') && tile.d.contains('Z'),
            "{}",
            tile.d
        );
        assert!(tile.width > 1.0 && tile.height > 1.0);
        // Every number lies in the box, so a viewBox of the size shows all of it.
        let numbers: Vec<f64> = tile
            .d
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|n| n.parse().ok())
            .collect();
        assert!(
            numbers.iter().all(
                |n| *n > -tile.width.max(tile.height) && *n < 2.0 * tile.width.max(tile.height)
            )
        );
    }
}

#[cfg(test)]
mod paint_tests {
    use super::*;
    use curvyo_document_core::{Color, PartPaint};

    fn square() -> Vec<f64> {
        vec![
            0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 4.0, 0.0, 4.0, 0.0, 4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 0.0,
            4.0, 0.0, 4.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0,
        ]
    }

    fn painted() -> GeneratedRecord {
        let paint = PartPaint {
            fill: Color::WHITE,
            job: false,
        };
        GeneratedRecord {
            kind: "curvyo.codes/qr".into(),
            seed: 1,
            params: serde_json::Map::new(),
            parts: vec![vec![square()], vec![square()]],
            part_keys: vec!["background".into(), "code".into()],
            part_paints: [("background".to_owned(), paint)].into(),
        }
    }

    #[test]
    fn a_preview_keeps_the_paint_of_its_parts_and_a_ghost_does_not() {
        let snapshot = GeneratedSnapshot {
            id: NodeId::NONE,
            record: painted(),
            frame: Affine::IDENTITY,
            series: None,
        };
        let preview = outline_path(&snapshot, Style::default()).unwrap();
        assert_eq!(preview.paint_runs.len(), 1);
        let ghost = ghost_path(&painted(), Point::new(0.0, 0.0)).unwrap();
        assert_eq!(ghost.paint_runs.len(), 0);
    }
}
