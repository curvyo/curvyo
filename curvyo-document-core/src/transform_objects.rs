//! `Document::transform_objects`: the one commit that writes the result of a
//! gesture on several objects at once (`specs/0019-multi-object-transform/`
//! criterion 31, `adrs.md` decision 1). Split out of [`crate::objects`], which
//! holds the commands whose arithmetic is the same for every object.

use loro::TreeID;

use crate::document::{Document, OBJECTS_TREE};
use crate::objects::ObjectEditError;
use crate::path_codec::{
    self, KEY_HANDLE_IN, KEY_HANDLE_OUT, anchor_map_at, leaf_exists, read_vec2, write_vec2,
};
use crate::path_model::{AnchorSnapshot, NewAnchor, PathSnapshot};
use crate::path_placement::{PathPlacement, read_point, write_point};
use crate::primitive_model::{ObjectSnapshot, Shape};
use crate::shape_codec;
use crate::shape_radii::checked;
use crate::shapes::write_stroke_width_if_changed;
use crate::style_codec::stroke_width_is_writable;
use crate::subpath_codec::anchor_positions;
use crate::units::Point;

/// The commit label of [`Document::transform_objects`] and of the gradient writes that join its
/// gesture's step.
pub(crate) const TRANSFORM_OBJECTS_COMMIT_LABEL: &str = "transform_objects";

/// One object of the call, resolved against the document before any write.
enum Planned<'a> {
    Sketch {
        meta: loro::LoroMap,
        result: &'a ObjectSnapshot,
    },
    /// An image: its placement.
    Image {
        meta: loro::LoroMap,
        placement: crate::affine::Affine,
    },
    /// A dimension: its kept and free points move (ADR 0027 §5); linked slots follow on read.
    Dimension {
        meta: loro::LoroMap,
        result: &'a ObjectSnapshot,
    },
    /// A registration mark: its centre moves, size and line stay (ADR 0081 §1).
    RegistrationMark {
        meta: loro::LoroMap,
        result: &'a ObjectSnapshot,
    },
    Primitive {
        meta: loro::LoroMap,
        current: Shape,
        result: &'a ObjectSnapshot,
    },
    Path {
        meta: loro::LoroMap,
        anchors: Vec<(loro::LoroMovableList, usize, &'a AnchorSnapshot)>,
        result: &'a ObjectSnapshot,
    },
    /// A generated object: only its frame is written, and only for a move, turn or flip
    /// (ADR 0080 §4; a resize goes through the generator and is not a transform).
    Generated {
        meta: loro::LoroMap,
        frame: crate::affine::Affine,
    },
    /// A clone whose result is a clone: only its link is written, with the origin it was
    /// computed for (`specs/0049-linked-clone` criterion 15).
    Clone {
        meta: loro::LoroMap,
        result: &'a ObjectSnapshot,
    },
    /// A text whose result is a text: its size and placement are written where they differ
    /// (`specs/0074-text-objects` criterion 26).
    Text {
        meta: loro::LoroMap,
        result: &'a ObjectSnapshot,
    },
    /// A clone whose result is a path: it is unlinked into that path, under the same id and tree
    /// position (`0049` criterion 16, the singular case).
    Unlink {
        meta: loro::LoroMap,
        path: &'a PathSnapshot,
        /// The style source's `opacity` register, which the path keeps (`0057` criterion 30).
        opacity: f64,
        result: &'a ObjectSnapshot,
    },
    /// A primitive whose result is a path: its shape keys go and the outline is
    /// written, under the same id and tree position.
    Convert {
        meta: loro::LoroMap,
        anchors: Vec<NewAnchor>,
        result: &'a ObjectSnapshot,
    },
}

/// Whether `a` and `b` are the same kind of shape.
fn same_kind(a: &Shape, b: &Shape) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Whether the frame register of `a` and of `b` hold the same numbers.
fn same_frame(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Rect { bounds: x, .. }, Shape::Rect { bounds: y, .. }) => x == y,
        (Shape::Ellipse { frame: x, .. }, Shape::Ellipse { frame: y, .. }) => x == y,
        (Shape::Polygon { frame: x, .. }, Shape::Polygon { frame: y, .. })
        | (Shape::Star { frame: x, .. }, Shape::Star { frame: y, .. }) => x == y,
        _ => false,
    }
}

impl Document {
    /// Writes the resolved results of a gesture on several objects in **one
    /// commit**: `results` are the objects as the gesture leaves them (the same
    /// snapshots the live preview drew). Per object only what differs from the
    /// stored value is written, so an unchanged register is never rewritten
    /// (a rewrite could beat a concurrent edit, ADR 0009 section 3): a primitive's
    /// frame, a rectangle's corner radii, `rotation`, a path's anchor points and
    /// handle vectors, and, with `write_stroke_width`, the stroke width. Nothing
    /// else is written, and nothing is committed when nothing differs.
    ///
    /// Every object, its kind and every anchor are resolved before the first
    /// write, so a stale id, a changed kind, a missing anchor or an invalid
    /// value refuses the whole call and writes nothing: no reader, saved file or
    /// peer sees some objects transformed and others not.
    ///
    /// # Errors
    /// [`ObjectEditError::NoSuchObject`] if an object or an anchor no longer
    /// exists, or an object is no longer of the kind its result says;
    /// [`ObjectEditError::InvalidStrokeWidth`] for a width that is not finite and
    /// above zero (only when `write_stroke_width`);
    /// [`ObjectEditError::InvalidRadius`] for a corner radius that is not finite;
    /// [`ObjectEditError::InvalidConversion`] for a path result of an object that is
    /// still a primitive (the conversion) that is not one outline (closed unless the
    /// primitive is an open Arc) of at
    /// least two anchors with different ids, or that takes an anchor id another path
    /// holds;
    /// [`ObjectEditError::NonFiniteGeometry`] for any other number of a result (a
    /// position, size, handle or rotation) that is not finite: a NaN or an
    /// infinity would be saved as `null`. The gesture layer already refuses such
    /// results; this is the second guard (`docs/technical-debt.md`: the older
    /// single-object writers have none);
    /// [`ObjectEditError::Shared`] for a Spiro path while the document is shared.
    #[allow(clippy::too_many_lines)] // Preflight and writes form one atomic operation.
    pub fn transform_objects(
        &self,
        results: &[ObjectSnapshot],
        write_stroke_width: bool,
    ) -> Result<(), ObjectEditError> {
        check_numbers(results, write_stroke_width)?;
        if self.extended_edits_blocked() && results.iter().any(|object| matches!(object, ObjectSnapshot::Path(path) if path.curve_kind == crate::CurveKind::Spiro)) {
            return Err(ObjectEditError::Shared);
        }
        // A placed page's frame object writes its link (`specs/0100` criterion 17).
        if let Some(done) = self.transform_with_placements(results, write_stroke_width) {
            return done;
        }
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let planned = results
            .iter()
            .map(|result| plan_one(&tree, result))
            .collect::<Result<Vec<_>, ObjectEditError>>()?;
        self.converted_ids_are_free(&tree, &planned)?;
        let links = self.clone_links();
        self.clone_limits_hold(&links, results)
            .map_err(ObjectEditError::CloneOutOfRange)?;
        let hold = self.hold_for_results(&links, results)?;
        if results.iter().any(
            |object| matches!(object, ObjectSnapshot::Path(path) if path.spiro_transform.is_some()),
        ) {
            self.ensure_current_format();
        }
        // A result that only moves a Bézier or B-spline path, as Align and Distribute write, is
        // recorded in its placement like any other move (ADR s5nn Decision 3, **(Proposal)**).
        let moves: Vec<Option<crate::units::Vec2>> = planned
            .iter()
            .map(|plan| match plan {
                Planned::Path { meta, anchors, .. }
                    if self.move_write() == crate::path_move::MoveWrite::Placement =>
                {
                    crate::path_move::pure_translation(meta, anchors)
                }
                _ => None,
            })
            .collect();
        if moves.iter().any(Option::is_some) {
            self.ensure_current_format();
        }
        let staying = self.staying_dimensions(
            &results
                .iter()
                .map(ObjectSnapshot::id)
                .collect::<std::collections::HashSet<_>>(),
        );
        for (plan, moved) in planned.iter().zip(&moves) {
            if let Planned::Dimension { result, .. } = plan
                && staying.contains(&result.id())
            {
                continue;
            }
            if write_frame_only(plan) {
                continue;
            }
            let (meta, result) = match plan {
                Planned::Sketch { meta, result } => {
                    write_sketch(meta, result)?;
                    (meta, result)
                }
                Planned::Clone { .. }
                | Planned::Dimension { .. }
                | Planned::RegistrationMark { .. }
                | Planned::Image { .. } => {
                    continue;
                }
                Planned::Generated { meta, frame } => {
                    if crate::generated_codec::read_frame(meta) != Some(*frame) {
                        crate::generated_codec::write_frame(meta, *frame);
                    }
                    continue;
                }
                Planned::Text { meta, result } => {
                    if let ObjectSnapshot::Text(text) = result {
                        crate::text_clone_commands::write_transformed(&tree, meta, text);
                    }
                    crate::gradient_codec::write_carried_geometry(
                        meta,
                        result.style().fill.gradient.as_ref(),
                    );
                    if write_stroke_width {
                        write_stroke_width_if_changed(meta, Some(result.style().stroke.width));
                    }
                    // A text has no rotation register: its turn is in the placement.
                    continue;
                }
                Planned::Unlink {
                    meta,
                    path,
                    opacity,
                    result,
                } => {
                    crate::clone_write::unlink_meta(meta, path, *opacity);
                    (meta, result)
                }
                Planned::Primitive {
                    meta,
                    current,
                    result,
                } => {
                    write_primitive(meta, current, result);
                    (meta, result)
                }
                Planned::Path {
                    meta,
                    anchors,
                    result,
                } => {
                    match moved {
                        Some(offset) => crate::path_move::translate_path(
                            meta,
                            *offset,
                            crate::path_move::MoveWrite::Placement,
                        ),
                        None => write_anchors(anchors, PathPlacement::of(meta)),
                    }
                    if let ObjectSnapshot::Path(path) = result
                        && path.curve_kind == crate::CurveKind::Spiro
                        && let Some(matrix) = path.spiro_transform.as_deref().copied()
                        && crate::path_placement::read(meta) != Some(Some(matrix))
                    {
                        crate::path_placement::write(meta, matrix);
                    }
                    (meta, result)
                }
                Planned::Convert {
                    meta,
                    anchors,
                    result,
                } => {
                    shape_codec::strip_primitive_keys(meta);
                    // The result is a path: an open Arc stays open.
                    let closed = match result {
                        ObjectSnapshot::Path(path) => path.closed,
                        ObjectSnapshot::Sketch(_)
                        | ObjectSnapshot::Primitive(_)
                        | ObjectSnapshot::Clone(_)
                        | ObjectSnapshot::Text(_)
                        | ObjectSnapshot::Image(_)
                        | ObjectSnapshot::Dimension(_)
                        | ObjectSnapshot::RegistrationMark(_) => true,
                    };
                    shape_codec::write_converted_path_fields(meta, anchors, closed);
                    (meta, result)
                }
            };
            if path_codec::read_rotation(meta) != result.rotation().normalized() {
                path_codec::write_rotation(meta, result.rotation());
            }
            // The image of its gradient (ADR 0066 §5), which the result builder mapped.
            crate::gradient_codec::write_carried_geometry(
                meta,
                result.style().fill.gradient.as_ref(),
            );
            if write_stroke_width {
                write_stroke_width_if_changed(meta, Some(result.style().stroke.width));
            }
        }
        self.write_hold(&tree, hold);
        self.commit_with_label(TRANSFORM_OBJECTS_COMMIT_LABEL);
        Ok(())
    }
}

/// Writes a plan whose kind has no rotation register and no stroke of its own: a clone's
/// matrix, an image's placement, a dimension's kept and free points. `false` for every other plan.
fn write_frame_only(plan: &Planned<'_>) -> bool {
    match plan {
        Planned::Clone { meta, result } => {
            if let ObjectSnapshot::Clone(clone) = result {
                crate::clone_write::write_matrix(meta, clone.chain.origin, clone.chain.matrix);
            }
            true
        }
        Planned::Dimension { meta, result } => {
            if let ObjectSnapshot::Dimension(dimension) = result {
                crate::dimension_codec::write_moved(meta, dimension);
            }
            true
        }
        Planned::RegistrationMark { meta, result } => {
            if let ObjectSnapshot::RegistrationMark(mark) = result {
                crate::registration_mark_codec::write_moved(meta, mark);
            }
            true
        }
        Planned::Image { meta, placement } => {
            if crate::image_codec::read_placement(meta) != Some(*placement) {
                crate::image_codec::write_placement(meta, *placement);
            }
            true
        }
        _ => false,
    }
}

/// The checks of the numbers of `results`, before anything else: the stroke widths
/// (when they are written) and the finiteness of every coordinate and angle.
pub(crate) fn check_numbers(
    results: &[ObjectSnapshot],
    write_stroke_width: bool,
) -> Result<(), ObjectEditError> {
    if write_stroke_width
        && !results
            .iter()
            .all(|r| stroke_width_is_writable(Some(r.style().stroke.width)))
    {
        return Err(ObjectEditError::InvalidStrokeWidth);
    }
    if !results.iter().all(is_finite) {
        return Err(ObjectEditError::NonFiniteGeometry);
    }
    Ok(())
}

impl Document {
    /// An anchor id names a node across the whole document (ADR 0002): a converted
    /// outline may not take one that another path already holds.
    fn converted_ids_are_free(
        &self,
        tree: &loro::LoroTree,
        planned: &[Planned],
    ) -> Result<(), ObjectEditError> {
        let converted: Vec<&NewAnchor> = planned
            .iter()
            .flat_map(|plan| -> Vec<&NewAnchor> {
                match plan {
                    Planned::Convert { anchors, .. } => anchors.iter().collect(),
                    Planned::Unlink { path, .. } => path.all_anchors().collect(),
                    _ => Vec::new(),
                }
            })
            .collect();
        if converted.is_empty() {
            return Ok(());
        }
        for id in self.object_ids() {
            let Ok(meta) = tree.get_meta(TreeID::new(id.peer, id.counter)) else {
                continue;
            };
            if shape_codec::read_shape_tag(&meta).is_some() {
                continue;
            }
            let held = anchor_positions(&meta);
            if converted.iter().any(|anchor| held.contains(anchor.id)) {
                return Err(ObjectEditError::InvalidConversion);
            }
        }
        Ok(())
    }
}

/// The plan for a dimension or a registration mark, `None` for every other leaf.
fn plan_mark_or_dimension<'a>(
    meta: &loro::LoroMap,
    result: &'a ObjectSnapshot,
) -> Option<Result<Planned<'a>, ObjectEditError>> {
    let meta = meta.clone();
    if crate::dimension_codec::is_dimension_meta(&meta) {
        return Some(match result {
            ObjectSnapshot::Dimension(_) => Ok(Planned::Dimension { meta, result }),
            _ => Err(ObjectEditError::NoSuchObject),
        });
    }
    crate::registration_mark_codec::is_registration_mark_meta(&meta).then(|| match result {
        ObjectSnapshot::RegistrationMark(_) => Ok(Planned::RegistrationMark { meta, result }),
        _ => Err(ObjectEditError::NoSuchObject),
    })
}

/// The plan for one result, resolved against the document before any write.
#[allow(clippy::too_many_lines)] // One dispatch over every leaf kind.
fn plan_one<'a>(
    tree: &loro::LoroTree,
    result: &'a ObjectSnapshot,
) -> Result<Planned<'a>, ObjectEditError> {
    let tree_id = TreeID::new(result.id().peer, result.id().counter);
    if !leaf_exists(tree, tree_id) {
        return Err(ObjectEditError::NoSuchObject);
    }
    let meta = tree
        .get_meta(tree_id)
        .map_err(|_| ObjectEditError::NoSuchObject)?;
    if shape_codec::read_shape_tag(&meta).as_deref() == Some("sketch") {
        let ObjectSnapshot::Sketch(sketch) = result else {
            return Err(ObjectEditError::InvalidConversion);
        };
        let (graph, _, _) =
            crate::sketch_codec::read(&meta).map_err(|_| ObjectEditError::NoSuchObject)?;
        if graph != sketch.graph || !crate::sketch_codec::rigid(sketch.placement) {
            return Err(ObjectEditError::InvalidConversion);
        }
        return Ok(Planned::Sketch { meta, result });
    }
    if crate::clone_codec::is_clone_meta(&meta) {
        return plan_clone(tree, meta, result);
    }
    if crate::generated_codec::is_generated_meta(&meta) {
        return plan_generated(meta, result);
    }
    if let Some(planned) = plan_mark_or_dimension(&meta, result) {
        return planned;
    }
    if crate::image_codec::is_image_meta(&meta) {
        return match result {
            ObjectSnapshot::Image(image) if image.placement.is_within_limit() => {
                Ok(Planned::Image {
                    meta,
                    placement: image.placement,
                })
            }
            ObjectSnapshot::Image(_) => Err(ObjectEditError::NonFiniteGeometry),
            _ => Err(ObjectEditError::NoSuchObject),
        };
    }
    if crate::text_codec::is_text_meta(&meta) {
        return match result {
            ObjectSnapshot::Text(text)
                if (text.placement.is_within_limit()
                    && text.placement.determinant().abs()
                        > crate::affine::SINGULAR_DETERMINANT)
                    && crate::text_model::clamp_text_size(text.size) == text.size =>
            {
                Ok(Planned::Text { meta, result })
            }
            ObjectSnapshot::Text(_) => Err(ObjectEditError::NonFiniteGeometry),
            _ => Err(ObjectEditError::NoSuchObject),
        };
    }
    match (result, shape_codec::read_shape_tag(&meta)) {
        (ObjectSnapshot::Primitive(primitive), Some(tag)) => {
            let current = shape_codec::read_shape(&meta, &tag)
                .filter(|current| same_kind(current, &primitive.shape))
                .ok_or(ObjectEditError::NoSuchObject)?;
            if let Shape::Rect { corner_radii, .. } = primitive.shape {
                checked(corner_radii).map_err(|_| ObjectEditError::InvalidRadius)?;
            }
            Ok(Planned::Primitive {
                meta,
                current,
                result,
            })
        }
        (ObjectSnapshot::Path(path), Some(tag)) => {
            // The conversion of `0019` criterion 53; an open Arc becomes an open path
            // (`specs/0021-ellipse-arcs-and-shaping/` criterion 56).
            let closed = shape_codec::read_shape(&meta, &tag)
                .is_none_or(|current| crate::outline_of(&current).closed);
            Ok(Planned::Convert {
                anchors: converted_outline(path, closed)?,
                meta,
                result,
            })
        }
        (ObjectSnapshot::Path(path), None) => {
            if crate::curve_kind::read(&meta) != Some(path.curve_kind) {
                return Err(ObjectEditError::NoSuchObject);
            }
            let positions = anchor_positions(&meta);
            let anchors = path
                .all_anchors()
                .map(|anchor| {
                    positions
                        .get(anchor.id)
                        .map(|(list, index)| (list, index, anchor))
                        .ok_or(ObjectEditError::NoSuchObject)
                })
                .collect::<Result<_, _>>()?;
            Ok(Planned::Path {
                meta,
                anchors,
                result,
            })
        }
        _ => Err(ObjectEditError::NoSuchObject),
    }
}

/// The plan for a generated node: the result is its outline moved by a rigid map, which the new
/// frame carries. A result that is not such a map (a resize, a skew, a node edit) is refused.
fn plan_generated(
    meta: loro::LoroMap,
    result: &ObjectSnapshot,
) -> Result<Planned<'_>, ObjectEditError> {
    let ObjectSnapshot::Path(path) = result else {
        return Err(ObjectEditError::NoSuchObject);
    };
    let snapshot = crate::generated_codec::read_snapshot(path.id, &meta)
        .ok_or(ObjectEditError::NoSuchObject)?;
    let current =
        crate::generated_outline::outline(&snapshot, crate::style_codec::read_style(&meta));
    if current.all_anchors().count() != path.all_anchors().count() {
        return Err(ObjectEditError::GeneratedNotRigid);
    }
    let map = crate::outline_map::outline_map(&current, path)
        .ok_or(ObjectEditError::GeneratedNotRigid)?;
    // A resize is the generator's business (it changes parameters, not a hidden transform).
    let unit = |x: f64, y: f64| (x * x + y * y - 1.0).abs() <= 1e-6;
    if !unit(map.a, map.b) || !unit(map.c, map.d) || (map.a * map.c + map.b * map.d).abs() > 1e-6 {
        return Err(ObjectEditError::GeneratedNotRigid);
    }
    let frame = crate::generated_codec::orthonormalised(map.compose(snapshot.frame));
    if !crate::generated_codec::frame_is_valid(frame) {
        return Err(ObjectEditError::NonFiniteGeometry);
    }
    // The frame stays as stored when the turn is nothing but rounding.
    let frame = if frame.approx_eq(snapshot.frame, 1e-12) {
        snapshot.frame
    } else {
        frame
    };
    Ok(Planned::Generated { meta, frame })
}

/// The plan for a clone node: a clone result keeps the link (refused when a peer re-pointed the
/// clone since the read), a path result unlinks it (refused unless its anchor ids are all
/// different).
fn plan_clone<'a>(
    tree: &loro::LoroTree,
    meta: loro::LoroMap,
    result: &'a ObjectSnapshot,
) -> Result<Planned<'a>, ObjectEditError> {
    match result {
        ObjectSnapshot::Clone(clone) => {
            match crate::clone_codec::read_clone_link(&meta) {
                Some(link) if link.origin == clone.chain.origin => {}
                _ => return Err(ObjectEditError::NoSuchObject),
            }
            Ok(Planned::Clone { meta, result })
        }
        ObjectSnapshot::Path(path) => {
            let mut ids = std::collections::HashSet::new();
            if path.anchors.is_empty() || !path.all_anchors().all(|a| ids.insert(a.id)) {
                return Err(ObjectEditError::InvalidConversion);
            }
            let opacity = crate::object_read::read_one_clone(tree, result.id())
                .map_or(1.0, |clone| {
                    crate::clone_write::source_opacity(tree, &clone)
                });
            Ok(Planned::Unlink {
                meta,
                path,
                opacity,
                result,
            })
        }
        ObjectSnapshot::Sketch(_)
        | ObjectSnapshot::Primitive(_)
        | ObjectSnapshot::Text(_)
        | ObjectSnapshot::Image(_)
        | ObjectSnapshot::Dimension(_)
        | ObjectSnapshot::RegistrationMark(_) => Err(ObjectEditError::NoSuchObject),
    }
}

/// The anchors of the outline a converted primitive becomes, or
/// [`ObjectEditError::InvalidConversion`] unless it is one outline, closed as the
/// primitive's own outline is (`closed`; open only for an open Arc), of at least two
/// anchors with different ids.
fn converted_outline(path: &PathSnapshot, closed: bool) -> Result<Vec<NewAnchor>, ObjectEditError> {
    let mut ids = std::collections::HashSet::new();
    if path.closed != closed
        || !path.extra_subpaths.is_empty()
        || path.anchors.len() < 2
        || !path.anchors.iter().all(|a| ids.insert(a.id))
    {
        return Err(ObjectEditError::InvalidConversion);
    }
    Ok(path
        .anchors
        .iter()
        .map(|a| NewAnchor {
            id: a.id,
            point: a.point,
            handle_in: a.handle_in,
            handle_out: a.handle_out,
            kind: a.kind,
        })
        .collect())
}

/// Whether every number of `object`'s geometry (shape, rotation, anchors and
/// handles; not the corner radii) is finite.
fn is_finite(object: &ObjectSnapshot) -> bool {
    let point = |p: Point| p.x.is_finite() && p.y.is_finite();
    let rotation = object.rotation().as_radians().is_finite();
    match object {
        ObjectSnapshot::Primitive(primitive) => {
            rotation
                && match &primitive.shape {
                    // The corner radii have their own refusal (`InvalidRadius`).
                    Shape::Rect { bounds, .. } => {
                        point(bounds.origin)
                            && bounds.width.as_mm().is_finite()
                            && bounds.height.as_mm().is_finite()
                    }
                    Shape::Ellipse { frame, .. } => {
                        point(frame.center)
                            && frame.rx.as_mm().is_finite()
                            && frame.ry.as_mm().is_finite()
                    }
                    Shape::Polygon { frame, .. } | Shape::Star { frame, .. } => {
                        point(frame.center)
                            && frame.radius.as_mm().is_finite()
                            && frame.angle.as_radians().is_finite()
                    }
                }
        }
        ObjectSnapshot::Clone(clone) => rotation && clone.chain.matrix.is_finite(),
        ObjectSnapshot::Text(text) => text.placement.is_finite() && text.size.as_mm().is_finite(),
        ObjectSnapshot::Image(image) => image.placement.is_finite(),
        ObjectSnapshot::Dimension(dimension) => dimension.kept.is_finite(),
        ObjectSnapshot::RegistrationMark(mark) => point(mark.centre),
        ObjectSnapshot::Sketch(sketch) => sketch.placement.is_finite(),
        ObjectSnapshot::Path(path) => {
            rotation
                && path.spiro_transform.as_deref().is_none_or(|matrix| {
                    matrix.is_finite() && matrix.inverse_representable().is_some()
                })
                && (path.spiro_transform.is_none() || path.curve_kind == crate::CurveKind::Spiro)
                && path.all_anchors().all(|a| {
                    point(a.point)
                        && a.handle_in.x.is_finite()
                        && a.handle_in.y.is_finite()
                        && a.handle_out.x.is_finite()
                        && a.handle_out.y.is_finite()
                })
        }
    }
}

/// Writes a primitive's frame and corner radii where they differ.
fn write_primitive(meta: &loro::LoroMap, current: &Shape, result: &ObjectSnapshot) {
    let ObjectSnapshot::Primitive(primitive) = result else {
        return;
    };
    if !same_frame(current, &primitive.shape) {
        shape_codec::write_shape_frame(meta, &primitive.shape);
    }
    if let Shape::Rect { corner_radii, .. } = primitive.shape
        && let Ok(radii) = checked(corner_radii)
    {
        crate::corner_radii_codec::write_corner_radii_if_changed(meta, radii);
    }
    // A mirror or a stretch moves an arc's angles (`specs/0021-ellipse-arcs-and-shaping/`
    // criteria 54 and 56).
    if let (Shape::Ellipse { arc: old, .. }, Shape::Ellipse { arc, .. }) =
        (current, &primitive.shape)
        && old != arc
    {
        crate::shape_arc_codec::write_arc_if_changed(meta, *arc);
    }
}

/// Writes every anchor point and handle vector that differs, points compared in the local frame
/// of `placement`.
fn write_anchors(
    anchors: &[(loro::LoroMovableList, usize, &AnchorSnapshot)],
    placement: PathPlacement,
) {
    for (list, index, anchor) in anchors {
        let map = anchor_map_at(list, *index);
        let point = placement.to_local(anchor.point);
        if read_point(&map) != point {
            write_point(&map, point);
        }
        if read_vec2(&map, KEY_HANDLE_IN) != anchor.handle_in {
            write_vec2(&map, KEY_HANDLE_IN, anchor.handle_in);
        }
        if read_vec2(&map, KEY_HANDLE_OUT) != anchor.handle_out {
            write_vec2(&map, KEY_HANDLE_OUT, anchor.handle_out);
        }
    }
}

fn write_sketch(meta: &loro::LoroMap, result: &ObjectSnapshot) -> Result<(), ObjectEditError> {
    if let ObjectSnapshot::Sketch(sketch) = result {
        crate::sketch_codec::write(
            meta,
            crate::sketch_codec::KEYS[4],
            &sketch.placement.to_array(),
        )
        .map_err(|_| ObjectEditError::NonFiniteGeometry)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_model::{AnchorId, NewAnchor};
    use crate::primitive_model::{PrimitiveSnapshot, RectBounds};
    use crate::units::{Angle, Length, Point, Vec2};

    fn rect(document: &Document) -> crate::path_model::NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(10.0),
        })
    }

    fn ops(document: &Document) -> usize {
        document.loro().len_ops()
    }

    /// ADR 0009 section 3: only the registers that differ are written. A move
    /// writes the frame alone; a turn about the centre writes `rotation` alone;
    /// the stroke width and the radii stay out of both.
    #[test]
    fn only_the_registers_that_differ_are_written() {
        let document = Document::new(1);
        let id = rect(&document);
        let object = document.object(id).expect("exists");
        let before = ops(&document);
        document
            .transform_objects(&[object.translated(Vec2::new(4.0, 0.0))], true)
            .expect("moves");
        assert_eq!(ops(&document) - before, 1, "the frame register only");
        let object = document.object(id).expect("exists");
        let centre = Point::new(9.0, 5.0);
        let before = ops(&document);
        document
            .transform_objects(&[object.rotated(centre, Angle::from_radians(0.5))], true)
            .expect("turns");
        assert_eq!(ops(&document) - before, 1, "the rotation register only");
        let before = ops(&document);
        let same = document.object(id).expect("exists");
        document
            .transform_objects(&[same], true)
            .expect("no change");
        assert_eq!(ops(&document), before, "an equal result writes nothing");
    }

    /// The same for a path: an anchor whose point does not change is not
    /// rewritten, and handle vectors that do not change stay.
    #[test]
    fn a_path_writes_only_the_anchors_that_changed() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
            ],
            false,
        );
        let ObjectSnapshot::Path(mut path) = document.object(id).expect("exists") else {
            panic!("a path");
        };
        path.anchors[1].point = Point::new(12.0, 0.0);
        let before = ops(&document);
        document
            .transform_objects(&[ObjectSnapshot::Path(path)], false)
            .expect("writes");
        assert_eq!(ops(&document) - before, 1, "one anchor point");
    }

    /// A non-finite corner radius refuses the call before any write.
    #[test]
    fn a_non_finite_radius_is_refused() {
        let document = Document::new(1);
        let id = rect(&document);
        let ObjectSnapshot::Primitive(mut primitive) = document.object(id).expect("exists") else {
            panic!("a primitive");
        };
        if let Shape::Rect { corner_radii, .. } = &mut primitive.shape {
            corner_radii.tl = Length::from_mm(f64::NAN);
        }
        let before = ops(&document);
        assert_eq!(
            document.transform_objects(
                &[ObjectSnapshot::Primitive(PrimitiveSnapshot { ..primitive })],
                false
            ),
            Err(ObjectEditError::InvalidRadius)
        );
        assert_eq!(ops(&document), before);
    }
}
