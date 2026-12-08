//! Planning a boolean operation on the selected objects: which objects take part, in which
//! order, what the kernel is asked, and why it was refused (`specs/0016-boolean-operations`).
//!
//! Pure: it reads snapshots and the selection and returns a plan or a refusal. The one write
//! (`Document::replace_with_path`) is the session's. Refusals carry codes, counts and the ids of
//! the offending objects; the sentences are the host's (`docs/design-system.md`, "Action
//! notice").

use std::collections::HashSet;

use curvyo_document_core::{
    NewAnchor, NodeId, ObjectSnapshot, Point, Tolerance, outline_of_rotated,
};
use curvyo_geometry_core::{
    BooleanError, BooleanOp as KernelOp, Outline, OutlineTriple, boolean as run_kernel,
    outline_has_area,
};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::object_selection::ObjectSelection;

/// The kernel tolerance: curves are flattened to straight segments that stay within 0.01 mm of
/// the true curve. Fixed, not a setting, and not the display tolerance (ADR 0003 §7).
pub(crate) const BOOLEAN_TOLERANCE: Tolerance = Tolerance::from_mm(0.01);

/// The five operations a maker can start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    /// Everything covered by at least one operand.
    Union,
    /// The bottom-most operand minus the others.
    Difference,
    /// Only what every operand covers.
    Intersection,
    /// What an odd number of operands cover.
    Exclusion,
    /// The top-most operand minus the others.
    ReverseDifference,
}

impl BooleanOp {
    /// The operation named by its code (`"union"`, `"difference"`, `"intersection"`,
    /// `"exclusion"`, `"reverse_difference"`), the host's name for it.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "union" => Self::Union,
            "difference" => Self::Difference,
            "intersection" => Self::Intersection,
            "exclusion" => Self::Exclusion,
            "reverse_difference" => Self::ReverseDifference,
            _ => return None,
        })
    }

    /// The label of the commit this operation writes; the undo slice maps it to display text.
    #[must_use]
    pub const fn commit_label(self) -> &'static str {
        match self {
            Self::Union => "boolean_union",
            Self::Difference => "boolean_difference",
            Self::Intersection => "boolean_intersection",
            Self::Exclusion => "boolean_exclusion",
            Self::ReverseDifference => "boolean_reverse_difference",
        }
    }
}

/// Whether the buttons can act on the current selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanAvailability {
    /// Fewer than two objects are selected: the buttons are dimmed.
    NeedsTwo,
    /// Two or more are selected and they hold `outlines` open outlines that enclose an area once
    /// closed: the buttons are enabled and an operation closes each with a straight line
    /// (`specs/0054-combine-open-paths` criteria 21, 23).
    ClosesOpen {
        /// How many open outlines of the selected objects enclose an area once closed.
        outlines: usize,
    },
    /// Two or more objects without an open outline are selected.
    Ready,
}

/// Which selected objects the document still holds, in stacking order (bottom first).
pub(crate) fn operands_in_order<'a>(
    objects: &'a [ObjectSnapshot],
    selection: &ObjectSelection,
) -> Vec<&'a ObjectSnapshot> {
    let selected: HashSet<NodeId> = selection.ids().iter().copied().collect();
    objects
        .iter()
        .filter(|object| selected.contains(&object.id()))
        .collect()
}

pub(crate) fn is_open(object: &ObjectSnapshot) -> bool {
    match object {
        ObjectSnapshot::Path(_) | ObjectSnapshot::Clone(_)
            if let Some(path) = object.drawn_path() =>
        {
            path.subpaths().any(|subpath| !subpath.closed)
        }
        // An open Arc (`specs/0021-ellipse-arcs-and-shaping/` criterion 60).
        // A text arrives as its glyphs' path (`text_convert::texts_as_paths`), never here as a
        // text: only an unconverted one, which the command refused first.
        ObjectSnapshot::Path(_)
        | ObjectSnapshot::Clone(_)
        | ObjectSnapshot::Sketch(_)
        | ObjectSnapshot::Text(_)
        | ObjectSnapshot::Image(_)
        | ObjectSnapshot::Dimension(_)
        | ObjectSnapshot::RegistrationMark(_) => false,
        ObjectSnapshot::Primitive(primitive) => {
            !outline_of_rotated(&primitive.shape, primitive.rotation).closed
        }
    }
}

/// What the buttons show for `selection`, counting only selected ids the document still holds.
/// The one rule the buttons and [`plan_boolean`] share, so a button and the command cannot
/// disagree. The caller passes an empty selection when the Select tool is not active.
#[must_use]
pub fn boolean_availability(
    objects: &[ObjectSnapshot],
    selection: &ObjectSelection,
) -> BooleanAvailability {
    let operands = operands_in_order(objects, selection);
    if operands.len() < 2 {
        return BooleanAvailability::NeedsTwo;
    }
    // The rule of the plan's `closed_open`, so the note and the notice say the same thing: an
    // open outline whose closed form encloses no area is not counted.
    let owned: Vec<Vec<(Vec<OutlineTriple>, bool)>> =
        operands.iter().map(|object| outlines_of(object)).collect();
    let (open, _) = open_counts(&owned);
    if open > 0 {
        BooleanAvailability::ClosesOpen { outlines: open }
    } else {
        BooleanAvailability::Ready
    }
}

/// Why an operation was refused. Nothing was changed in any of these cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BooleanRefusal {
    /// Editable curves or width profiles require explicit conversion before this operation.
    ExtendedPath {
        /// Paths that cannot be converted implicitly.
        offenders: Vec<NodeId>,
        /// Number of selected objects.
        of: usize,
    },
    /// Texts of the selection use a missing face or are not laid out yet: nothing is converted
    /// (`specs/0074-text-objects` criteria 24 and 29).
    Texts(crate::text_convert::TextRefusal),
    /// Fewer than two objects are selected.
    NeedsTwo,
    /// `offenders` of the `of` selected objects enclose no area.
    NoArea {
        /// The objects without area, to outline.
        offenders: Vec<NodeId>,
        /// How many objects are selected.
        of: usize,
    },
    /// `offenders` of the `of` selected objects have a coordinate the kernel cannot work with
    /// (not finite, or beyond 10 km from the origin).
    OutOfRange {
        /// The objects out of range, to outline.
        offenders: Vec<NodeId>,
        /// How many objects are selected.
        of: usize,
    },
    /// The selection holds a group; the operation does not look through groups
    /// (`specs/0023-groups` criterion 28). `offenders` are the leaves of the groups, to outline.
    Groups {
        /// The leaves of the selected groups, to outline.
        offenders: Vec<NodeId>,
    },
    /// The result region is empty.
    Empty,
}

/// What [`plan_boolean`] decided: the objects to replace, the base operand and the outlines of
/// the result, ready for `Document::replace_with_path`.
#[derive(Debug, Clone, PartialEq)]
pub struct BooleanPlan {
    /// The operands, bottom-most first.
    pub operands: Vec<NodeId>,
    /// The operand the result is made from (its style, its place): the bottom-most one, except for
    /// a reverse difference, where it is the top-most.
    pub base: NodeId,
    /// The result: corner-only closed outlines with fresh anchor ids, outer outlines first by
    /// the kernel's canonical order.
    pub outlines: Vec<(Vec<NewAnchor>, bool)>,
    /// Whether the result has several outlines (a compound path).
    pub compound: bool,
    /// How many open outlines of the operands were closed with a straight line and enclosed an
    /// area (`0054` criterion 21).
    pub closed_open: usize,
    /// How many open outlines of the operands enclosed no area once closed and were removed
    /// (`0054` criterion 22).
    pub removed_open: usize,
}

/// The outlines of one object as the kernel reads them: a path's own outlines, a primitive's
/// rotated outline.
pub(crate) fn outlines_of(object: &ObjectSnapshot) -> Vec<(Vec<OutlineTriple>, bool)> {
    match object {
        ObjectSnapshot::Path(_) | ObjectSnapshot::Clone(_)
            if let Some(path) = object.drawn_path() =>
        {
            path.subpaths()
                .map(|subpath| {
                    (
                        subpath
                            .anchors
                            .iter()
                            .map(|a| (a.point, a.handle_in, a.handle_out))
                            .collect(),
                        subpath.closed,
                    )
                })
                .collect()
        }
        // A text arrives as its glyphs' path (`text_convert::texts_as_paths`), never here as a
        // text: only an unconverted one, which the command refused first.
        ObjectSnapshot::Path(_)
        | ObjectSnapshot::Clone(_)
        | ObjectSnapshot::Sketch(_)
        | ObjectSnapshot::Text(_)
        | ObjectSnapshot::Image(_)
        | ObjectSnapshot::Dimension(_)
        | ObjectSnapshot::RegistrationMark(_) => Vec::new(),
        ObjectSnapshot::Primitive(primitive) => {
            let outline = outline_of_rotated(&primitive.shape, primitive.rotation);
            vec![(
                outline
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect(),
                outline.closed,
            )]
        }
    }
}

/// The operands in the order the kernel takes them, the kernel's operation, and the base operand
/// (its style and its place in the stacking order). The first operand is the base of a
/// difference; a reverse difference puts the top-most first, the rest keeping their stacking
/// order.
///
/// `operands` holds two or more objects, bottom first ([`plan_boolean`] checked).
fn kernel_order<'a>(
    op: BooleanOp,
    operands: &[&'a ObjectSnapshot],
) -> (Vec<&'a ObjectSnapshot>, KernelOp, &'a ObjectSnapshot) {
    let mut order = operands.to_vec();
    let bottom = operands[0];
    match op {
        BooleanOp::Union => (order, KernelOp::Union, bottom),
        BooleanOp::Difference => (order, KernelOp::Difference, bottom),
        BooleanOp::Intersection => (order, KernelOp::Intersection, bottom),
        BooleanOp::Exclusion => (order, KernelOp::Exclusion, bottom),
        BooleanOp::ReverseDifference => {
            let top = order.pop().unwrap_or(bottom);
            order.insert(0, top);
            (order, KernelOp::Difference, top)
        }
    }
}

/// The refusal the kernel's `error` stands for. `order` is the operand order the kernel was
/// given (its indices name operands in it); `of` is how many objects are selected.
pub(crate) fn refusal_of(
    error: BooleanError,
    order: &[&ObjectSnapshot],
    of: usize,
) -> BooleanRefusal {
    let ids_at =
        |indices: &[usize]| -> Vec<NodeId> { indices.iter().map(|&i| order[i].id()).collect() };
    match error {
        BooleanError::EmptyOperands(indices) => BooleanRefusal::NoArea {
            offenders: ids_at(&indices),
            of,
        },
        BooleanError::OutOfRange(indices) => BooleanRefusal::OutOfRange {
            offenders: ids_at(&indices),
            of,
        },
        BooleanError::EmptyResult => BooleanRefusal::Empty,
        BooleanError::NoOperands | BooleanError::ToleranceTooSmall => {
            // invariant: the plans pass two or more operands and a constant tolerance above two
            // grid pitches. Shown as "empty" if a change ever makes them reachable,
            // after failing every test that gets here.
            debug_assert!(false, "unreachable kernel refusal: {error:?}");
            BooleanRefusal::Empty
        }
    }
}

/// Plans `op` over the selected objects.
///
/// The stacking order decides which operand is which, never the order of the selection
/// (criterion 9). An open outline is closed with a straight line (`0054` criterion 21); one that
/// encloses no area then adds nothing and is counted as removed (criterion 22).
///
/// # Errors
/// A [`BooleanRefusal`] with the objects to outline.
pub fn plan_boolean(
    objects: &[ObjectSnapshot],
    selection: &ObjectSelection,
    op: BooleanOp,
    minter: &mut AnchorIdMinter,
) -> Result<BooleanPlan, BooleanRefusal> {
    plan_boolean_grouped(objects, selection, op, &[], minter)
}

/// [`plan_boolean`] where each of `groups` (the leaves of one selected group) is **one operand**:
/// the union of its leaves. Used by Intersection and Exclusion, where a group of disjoint shapes
/// must not intersect to nothing (`specs/0016-boolean-operations`, addendum "Booleans on
/// groups"). The result is made from, and placed like, the bottom-most leaf. With one group and
/// nothing else, its leaves are the operands.
///
/// # Errors
/// As [`plan_boolean`].
pub fn plan_boolean_grouped(
    objects: &[ObjectSnapshot],
    selection: &ObjectSelection,
    op: BooleanOp,
    groups: &[Vec<NodeId>],
    minter: &mut AnchorIdMinter,
) -> Result<BooleanPlan, BooleanRefusal> {
    if let Some(refusal) = crate::text_convert::area_refusal(objects, selection.ids()) {
        return Err(BooleanRefusal::Texts(refusal));
    }
    let converted = crate::text_convert::texts_as_paths(objects);
    let objects: &[ObjectSnapshot] = &converted;
    let operands = operands_in_order(objects, selection);
    let of = operands.len();
    let offenders: Vec<NodeId> = operands
        .iter()
        .filter(|object| {
            object.drawn_path().is_some_and(|path| {
                path.curve_kind != curvyo_document_core::CurveKind::Bezier
                    || !path.width_points.is_empty()
            })
        })
        .map(|object| object.id())
        .collect();
    if !offenders.is_empty() {
        return Err(BooleanRefusal::ExtendedPath { offenders, of });
    }
    if boolean_availability(objects, selection) == BooleanAvailability::NeedsTwo {
        return Err(BooleanRefusal::NeedsTwo);
    }
    let units = operand_units(&operands, groups);
    let reps: Vec<&ObjectSnapshot> = units.iter().map(|unit| unit[0]).collect();
    let (order, kernel_op, base) = kernel_order(op, &reps);
    let mut unit_outlines = Vec::with_capacity(units.len());
    for unit in &units {
        unit_outlines.push(unit_region(unit, of)?);
    }
    let owned: Vec<Vec<(Vec<OutlineTriple>, bool)>> = order
        .iter()
        .map(|rep| {
            let at = reps.iter().position(|r| r.id() == rep.id()).unwrap_or(0);
            unit_outlines[at].clone()
        })
        .collect();
    let borrowed: Vec<Vec<Outline<'_>>> = owned
        .iter()
        .map(|outlines| {
            outlines
                .iter()
                .map(|(anchors, closed)| Outline::new(anchors, *closed))
                .collect()
        })
        .collect();
    let slices: Vec<&[Outline<'_>]> = borrowed.iter().map(Vec::as_slice).collect();
    let result = run_kernel(kernel_op, &slices, BOOLEAN_TOLERANCE)
        .map_err(|error| expand_unit_offenders(refusal_of(error, &order, of), &units))?;
    let outlines: Vec<(Vec<NewAnchor>, bool)> = result
        .into_outlines()
        .into_iter()
        .map(|points| (corner_anchors(&points, minter), true))
        .collect();
    let leaf_outlines: Vec<Vec<(Vec<OutlineTriple>, bool)>> =
        operands.iter().map(|object| outlines_of(object)).collect();
    let (closed_open, removed_open) = open_counts(&leaf_outlines);
    Ok(BooleanPlan {
        operands: operands.iter().map(|object| object.id()).collect(),
        base: base.id(),
        compound: outlines.len() > 1,
        outlines,
        closed_open,
        removed_open,
    })
}

/// The operands as units, bottom-most first: a group's members sit together at the place of its
/// lowest member. One group and nothing else falls apart into its leaves.
fn operand_units<'a>(
    operands: &[&'a ObjectSnapshot],
    groups: &[Vec<NodeId>],
) -> Vec<Vec<&'a ObjectSnapshot>> {
    let mut units: Vec<Vec<&ObjectSnapshot>> = Vec::new();
    let mut placed: HashSet<usize> = HashSet::new();
    for object in operands {
        let group = groups.iter().position(|g| g.contains(&object.id()));
        match group {
            Some(g) if placed.insert(g) => units.push(
                operands
                    .iter()
                    .copied()
                    .filter(|o| groups[g].contains(&o.id()))
                    .collect(),
            ),
            Some(_) => {}
            None => units.push(vec![object]),
        }
    }
    if units.len() < 2 {
        return operands.iter().map(|object| vec![*object]).collect();
    }
    units
}

/// The outlines of one unit: a lone object's own, a group's merged into the union of its leaves.
fn unit_region(
    unit: &[&ObjectSnapshot],
    of: usize,
) -> Result<Vec<(Vec<OutlineTriple>, bool)>, BooleanRefusal> {
    if unit.len() == 1 {
        return Ok(outlines_of(unit[0]));
    }
    let owned: Vec<Vec<(Vec<OutlineTriple>, bool)>> =
        unit.iter().map(|object| outlines_of(object)).collect();
    let borrowed: Vec<Vec<Outline<'_>>> = owned
        .iter()
        .map(|outlines| {
            outlines
                .iter()
                .map(|(anchors, closed)| Outline::new(anchors, *closed))
                .collect()
        })
        .collect();
    let slices: Vec<&[Outline<'_>]> = borrowed.iter().map(Vec::as_slice).collect();
    let merged = run_kernel(KernelOp::Union, &slices, BOOLEAN_TOLERANCE)
        .map_err(|error| refusal_of(error, unit, of))?;
    Ok(merged
        .into_outlines()
        .into_iter()
        .map(|points| {
            let anchors = points
                .into_iter()
                .map(|point| {
                    (
                        point,
                        curvyo_document_core::Vec2::ZERO,
                        curvyo_document_core::Vec2::ZERO,
                    )
                })
                .collect();
            (anchors, true)
        })
        .collect())
}

/// A refusal that names a unit's representative names all the unit's leaves.
fn expand_unit_offenders(
    refusal: BooleanRefusal,
    units: &[Vec<&ObjectSnapshot>],
) -> BooleanRefusal {
    let expand = |offenders: Vec<NodeId>| -> Vec<NodeId> {
        offenders
            .into_iter()
            .flat_map(|id| {
                units
                    .iter()
                    .find(|unit| unit[0].id() == id)
                    .map_or_else(|| vec![id], |unit| unit.iter().map(|o| o.id()).collect())
            })
            .collect()
    };
    match refusal {
        BooleanRefusal::NoArea { offenders, of } => BooleanRefusal::NoArea {
            offenders: expand(offenders),
            of,
        },
        BooleanRefusal::OutOfRange { offenders, of } => BooleanRefusal::OutOfRange {
            offenders: expand(offenders),
            of,
        },
        other => other,
    }
}

/// How many open outlines of two or more nodes enclose an area once closed by their straight
/// closing line, and how many do not.
pub(crate) fn open_counts(operands: &[Vec<(Vec<OutlineTriple>, bool)>]) -> (usize, usize) {
    let mut with_area = 0;
    let mut without = 0;
    for (anchors, _) in operands
        .iter()
        .flatten()
        .filter(|(anchors, closed)| !closed && anchors.len() >= 2)
    {
        if outline_has_area(&Outline::new(anchors, false)) {
            with_area += 1;
        } else {
            without += 1;
        }
    }
    (with_area, without)
}

/// A closed outline of corner anchors with no handles and fresh ids.
pub(crate) fn corner_anchors(points: &[Point], minter: &mut AnchorIdMinter) -> Vec<NewAnchor> {
    points
        .iter()
        .map(|&point| NewAnchor::corner(minter.mint(), point))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::{AnchorId, Document, Length, RectBounds};

    fn rect(document: &Document, x: f64, y: f64, side: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, y),
            width: Length::from_mm(side),
            height: Length::from_mm(side),
        })
    }

    fn selection_of(ids: &[NodeId]) -> ObjectSelection {
        let mut selection = ObjectSelection::new();
        for &id in ids {
            selection.add(id);
        }
        selection
    }

    fn objects(document: &Document) -> Vec<ObjectSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.object(id))
            .collect()
    }

    #[test]
    fn the_availability_counts_only_selected_objects_the_document_still_holds() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let b = rect(&document, 5.0, 5.0, 10.0);
        let gone = rect(&document, 50.0, 0.0, 10.0);
        document.delete_objects(&[gone]).unwrap();
        let all = objects(&document);
        assert_eq!(
            boolean_availability(&all, &selection_of(&[a])),
            BooleanAvailability::NeedsTwo
        );
        assert_eq!(
            boolean_availability(&all, &selection_of(&[a, gone])),
            BooleanAvailability::NeedsTwo
        );
        assert_eq!(
            boolean_availability(&all, &selection_of(&[a, b])),
            BooleanAvailability::Ready
        );
        assert_eq!(
            boolean_availability(&all, &ObjectSelection::new()),
            BooleanAvailability::NeedsTwo
        );
    }

    /// `0054` criteria 21 to 23: an open path is an operand; the buttons count its open outline,
    /// the plan closes it with a straight line and counts it.
    #[test]
    fn an_open_path_is_closed_and_counted() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let open = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(5.0, 5.0)),
                NewAnchor::corner(AnchorId::new(1, 3), Point::new(9.0, 0.0)),
            ],
            false,
        );
        let b = rect(&document, 20.0, 0.0, 10.0);
        let all = objects(&document);
        assert_eq!(
            boolean_availability(&all, &selection_of(&[a, open, b])),
            BooleanAvailability::ClosesOpen { outlines: 1 }
        );
        let mut minter = AnchorIdMinter::new(5);
        let plan = plan_boolean(
            &all,
            &selection_of(&[a, open, b]),
            BooleanOp::Union,
            &mut minter,
        )
        .unwrap();
        assert_eq!((plan.closed_open, plan.removed_open), (1, 0));
    }

    #[test]
    fn stacking_order_decides_and_the_selection_order_does_not() {
        let document = Document::new(1);
        let low = rect(&document, 0.0, 0.0, 20.0);
        let high = rect(&document, 10.0, 10.0, 20.0);
        let all = objects(&document);
        let mut minter = AnchorIdMinter::new(5);
        let a = plan_boolean(
            &all,
            &selection_of(&[low, high]),
            BooleanOp::Difference,
            &mut minter,
        )
        .unwrap();
        let b = plan_boolean(
            &all,
            &selection_of(&[high, low]),
            BooleanOp::Difference,
            &mut AnchorIdMinter::new(5),
        )
        .unwrap();
        assert_eq!(a, b, "the same objects give the same plan");
        assert_eq!(a.operands, vec![low, high]);
        assert_eq!(a.base, low);
        let reverse = plan_boolean(
            &all,
            &selection_of(&[low, high]),
            BooleanOp::ReverseDifference,
            &mut AnchorIdMinter::new(5),
        )
        .unwrap();
        assert_eq!(
            reverse.base, high,
            "the base of a reverse difference is the top"
        );
        assert_ne!(reverse.outlines[0].0[0].point, a.outlines[0].0[0].point);
    }

    #[test]
    fn a_ring_is_a_compound_plan_and_an_empty_result_is_refused() {
        let document = Document::new(1);
        let outer = rect(&document, 0.0, 0.0, 40.0);
        let inner = rect(&document, 10.0, 10.0, 20.0);
        let all = objects(&document);
        let mut minter = AnchorIdMinter::new(5);
        let ring = plan_boolean(
            &all,
            &selection_of(&[outer, inner]),
            BooleanOp::Difference,
            &mut minter,
        )
        .unwrap();
        assert!(ring.compound);
        assert_eq!(ring.outlines.len(), 2);
        // The top object is covered by the bottom one completely: nothing is left of it.
        assert_eq!(
            plan_boolean(
                &all,
                &selection_of(&[outer, inner]),
                BooleanOp::ReverseDifference,
                &mut minter,
            ),
            Err(BooleanRefusal::Empty)
        );
        let far = rect(&document, 100.0, 0.0, 10.0);
        let all = objects(&document);
        assert_eq!(
            plan_boolean(
                &all,
                &selection_of(&[outer, far]),
                BooleanOp::Intersection,
                &mut minter,
            ),
            Err(BooleanRefusal::Empty)
        );
    }
}
