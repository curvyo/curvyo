//! The live outline of a Calligraphy or Marker stroke in progress and the Calligraphy nib marker
//! (`specs/0158-pen-display` slice 4 criterion 9, ADR 0095 amendment B6, design-system rows
//! "Outline brush preview" and "Calligraphy nib marker").
//!
//! A chunk's two sides are the nib's points farthest out on either side of the local direction
//! (a disc's for Marker, the rectangle's corners for Calligraphy, with the nib edge where the
//! farthest corner changes), drawn as the "Live preview outline" over a `--preview-fill` strip
//! between them; the ends are the nib itself. No union per frame: the inner lines of a stroke
//! that crosses itself show until the lift.

use curvyo_document_core::{AnchorSnapshot, NewAnchor, Point, Vec2, ViewTransform};

use crate::glyphs::{DrawList, Vertex};
use crate::pencil_preview::{PencilChunkDraw, cap, lines, normals, offset};
use crate::shape_preview::UNUSED_ANCHOR_ID;
use crate::stroke;
use crate::theme;

/// The nib marker is drawn as a line of this many screen px when the nib is shorter.
const MARKER_LINE_PX: f64 = 16.0;
/// The nib marker's least thickness on screen, px.
const MARKER_MIN_THICKNESS_PX: f64 = 2.0;

/// The nib a preview chunk is drawn with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreviewNib {
    /// A disc of the local width (Marker).
    Round,
    /// A rectangle the local width long along the unit `axis` and `thickness` × the width
    /// across it (Calligraphy).
    Flat {
        /// The nib's axis, a unit vector in document space.
        axis: Vec2,
        /// The thickness as a fraction of the length.
        thickness: f64,
    },
}

impl PreviewNib {
    /// The nib's corners at `point` with length `width`: four for a flat nib.
    fn corners(self, point: Point, width: f64) -> Option<[Point; 4]> {
        let Self::Flat { axis, thickness } = self else {
            return None;
        };
        let across = Vec2::new(-axis.y, axis.x);
        let (a, c) = (width / 2.0, width * thickness / 2.0);
        let at = |sa: f64, sc: f64| {
            Point::new(
                point.x + axis.x * a * sa + across.x * c * sc,
                point.y + axis.y * a * sa + across.y * c * sc,
            )
        };
        Some([at(1.0, 1.0), at(-1.0, 1.0), at(-1.0, -1.0), at(1.0, -1.0)])
    }
}

/// The sides and tint of one chunk through `samples` (document points, widths in mm), with the
/// start (half a disc, or the nib) when `start`.
#[must_use]
pub fn build_outline_chunk(
    samples: &[(Point, f64)],
    nib: PreviewNib,
    start: bool,
    view: ViewTransform,
) -> PencilChunkDraw {
    let points: Vec<Point> = samples.iter().map(|s| s.0).collect();
    if points.is_empty() {
        return PencilChunkDraw::default();
    }
    let normals = normals(&points);
    let Sides {
        left,
        right,
        strip_left,
        strip_right,
    } = sides(samples, &normals, nib);
    let mut polylines = vec![left, right];
    let mut fill = strip(&strip_left, &strip_right);
    if start {
        let (end_line, end_fill) = end_shape(samples[0], normals[0], nib, -1.0);
        polylines.push(end_line);
        fill.extend(end_fill);
    }
    let mut draw = lines(&polylines, view);
    draw.fill = fill;
    draw
}

/// The two sides of a chunk as drawn (with the nib's edge where its farthest corner changes) and
/// as tinted (one point per sample each).
struct Sides {
    left: Vec<Point>,
    right: Vec<Point>,
    strip_left: Vec<Point>,
    strip_right: Vec<Point>,
}

/// The sides of `samples` with `nib`, `normals` the left of travel at each sample.
fn sides(samples: &[(Point, f64)], normals: &[Vec2], nib: PreviewNib) -> Sides {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut strip_left, mut strip_right) = (Vec::new(), Vec::new());
    let mut last: Option<(usize, usize)> = None;
    for (i, &(point, width)) in samples.iter().enumerate() {
        let normal = normals[i];
        if let Some(corners) = nib.corners(point, width) {
            let side = |sign: f64| {
                (0..4)
                    .max_by(|&a, &b| {
                        let along = |k: usize| {
                            let c: Point = corners[k];
                            ((c.x - point.x) * normal.x + (c.y - point.y) * normal.y) * sign
                        };
                        along(a).total_cmp(&along(b))
                    })
                    .unwrap_or(0)
            };
            let (l, r) = (side(1.0), side(-1.0));
            // Where the farthest corner changes, the nib's edge between the two is drawn.
            if let Some((pl, pr)) = last {
                if pl != l {
                    left.push(corners[pl]);
                }
                if pr != r {
                    right.push(corners[pr]);
                }
            }
            last = Some((l, r));
            left.push(corners[l]);
            right.push(corners[r]);
            strip_left.push(corners[l]);
            strip_right.push(corners[r]);
        } else {
            let (l, r) = (
                offset(point, normal, width / 2.0),
                offset(point, normal, -width / 2.0),
            );
            left.push(l);
            right.push(r);
            strip_left.push(l);
            strip_right.push(r);
        }
    }
    Sides {
        left,
        right,
        strip_left,
        strip_right,
    }
}

/// The end after the last of `samples`: half a disc, or the nib.
#[must_use]
pub fn build_outline_end(
    samples: &[(Point, f64)],
    nib: PreviewNib,
    view: ViewTransform,
) -> PencilChunkDraw {
    let Some(&last) = samples.last() else {
        return PencilChunkDraw::default();
    };
    let points: Vec<Point> = samples.iter().map(|s| s.0).collect();
    let normal = normals(&points)[points.len() - 1];
    let (line, fill) = end_shape(last, normal, nib, 1.0);
    let mut draw = lines(&[line], view);
    draw.fill = fill;
    draw
}

/// The Calligraphy nib marker at `centre`: a hollow rectangle `width` long along `axis` and 0.15
/// of it (at least 2 px) across, or a 16 px line along `axis` when shorter on screen; 1 px
/// `--toolbar-icon` over the white casing.
#[must_use]
pub fn build_nib_marker(
    centre: Point,
    width: f64,
    axis: Vec2,
    thickness: f64,
    view: ViewTransform,
) -> DrawList {
    let px = 1.0 / view.scale();
    let length = width.max(0.0);
    let polyline: (Vec<Point>, bool) = if length < MARKER_LINE_PX * px {
        let half = MARKER_LINE_PX * px / 2.0;
        (
            vec![
                Point::new(centre.x - axis.x * half, centre.y - axis.y * half),
                Point::new(centre.x + axis.x * half, centre.y + axis.y * half),
            ],
            false,
        )
    } else {
        let across = (length * thickness).max(MARKER_MIN_THICKNESS_PX * px) / length;
        let nib = PreviewNib::Flat {
            axis,
            thickness: across,
        };
        (
            nib.corners(centre, length)
                .map_or_else(Vec::new, |c| c.to_vec()),
            true,
        )
    };
    let anchors: Vec<AnchorSnapshot> = polyline
        .0
        .iter()
        .map(|&p| NewAnchor::corner(UNUSED_ANCHOR_ID, p))
        .collect();
    let tolerance = theme::DISPLAY_TOLERANCE_PX * px;
    let mut list = stroke::path_stroke(
        &anchors,
        polyline.1,
        3.0 * px,
        theme::SELECTION_CASING,
        tolerance,
    );
    list.extend(stroke::path_stroke(
        &anchors,
        polyline.1,
        px,
        theme::OP_INK,
        tolerance,
    ));
    list
}

/// The outline and tint of the stroke's end at `sample`: half a disc bulging `ahead` (1 the end,
/// −1 the start), or the nib rectangle.
fn end_shape(
    (point, width): (Point, f64),
    normal: Vec2,
    nib: PreviewNib,
    ahead: f64,
) -> (Vec<Point>, DrawList) {
    if let Some(corners) = nib.corners(point, width) {
        let mut outline = corners.to_vec();
        outline.push(corners[0]);
        return (outline, fan(point, &corners));
    }
    let radius = width / 2.0;
    let mut outline = vec![offset(point, normal, radius * ahead)];
    cap(&mut outline, point, normal, radius, ahead);
    outline.push(offset(point, normal, -radius * ahead));
    let fill = fan(point, &outline);
    (outline, fill)
}

/// The `--preview-fill` quads between the two sides.
fn strip(left: &[Point], right: &[Point]) -> DrawList {
    let mut list = DrawList::default();
    for i in 1..left.len().min(right.len()) {
        triangle(&mut list, left[i - 1], left[i], right[i]);
        triangle(&mut list, left[i - 1], right[i], right[i - 1]);
    }
    list
}

/// The `--preview-fill` triangles from `centre` to each edge of `ring`.
fn fan(centre: Point, ring: &[Point]) -> DrawList {
    let mut list = DrawList::default();
    for i in 0..ring.len() {
        triangle(&mut list, centre, ring[i], ring[(i + 1) % ring.len()]);
    }
    list
}

fn triangle(list: &mut DrawList, a: Point, b: Point, c: Point) {
    for position in [a, b, c] {
        list.push_vertex(Vertex {
            position,
            color: theme::PREVIEW_FILL,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewTransform {
        ViewTransform::new(4.0, Point::new(0.0, 0.0))
    }

    fn line(n: usize, width: f64) -> Vec<(Point, f64)> {
        #[allow(clippy::cast_precision_loss)]
        (0..n)
            .map(|i| (Point::new(i as f64, 10.0), width))
            .collect()
    }

    #[test]
    fn an_outline_chunk_is_tinted_and_outlined() {
        for nib in [
            PreviewNib::Round,
            PreviewNib::Flat {
                axis: Vec2::new(0.0, -1.0),
                thickness: 0.15,
            },
        ] {
            let draw = build_outline_chunk(&line(20, 2.0), nib, true, view());
            assert!(draw.fill.triangle_count() > 0);
            assert!(draw.line.triangle_count() > 0);
            assert!(
                draw.fill
                    .triangles
                    .iter()
                    .all(|v| v.color == theme::PREVIEW_FILL)
            );
            assert!(
                build_outline_end(&line(20, 2.0), nib, view())
                    .fill
                    .triangle_count()
                    > 0
            );
        }
    }

    #[test]
    fn a_flat_nib_across_the_travel_is_its_length_wide() {
        // Travel along +x with a vertical nib: the sides lie 1 mm either side of the line.
        let nib = PreviewNib::Flat {
            axis: Vec2::new(0.0, -1.0),
            thickness: 0.15,
        };
        let corners = nib.corners(Point::new(0.0, 0.0), 2.0).unwrap();
        let ys: Vec<f64> = corners.iter().map(|c| c.y).collect();
        assert!(ys.iter().any(|y| (y - 1.0).abs() < 1e-12));
        assert!(ys.iter().any(|y| (y + 1.0).abs() < 1e-12));
    }

    #[test]
    fn the_nib_marker_is_a_line_when_small_and_a_rectangle_when_large() {
        let axis = Vec2::new(1.0, 0.0);
        let small = build_nib_marker(Point::new(0.0, 0.0), 0.5, axis, 0.15, view());
        let large = build_nib_marker(Point::new(0.0, 0.0), 10.0, axis, 0.15, view());
        assert!(small.triangle_count() > 0);
        assert!(large.triangle_count() > small.triangle_count());
        assert!(large.triangles.iter().any(|v| v.color == theme::OP_INK));
    }
}
