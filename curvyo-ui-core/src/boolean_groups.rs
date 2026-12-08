//! Planning a Difference or Reverse difference whose selection holds groups: every group is read
//! as its leaves, the cut unit (bottom-most, or top-most for the reverse) is cut leaf by leaf by
//! all other units (`specs/0016-boolean-operations`, addendum "Booleans on groups").

use curvyo_document_core::{NewAnchor, NodeId, ObjectSnapshot};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::boolean::{BooleanOp, BooleanRefusal, plan_boolean};
use crate::object_selection::ObjectSelection;

/// The outlines of one result: `(anchors, closed)` each.
type Outlines = Vec<(Vec<NewAnchor>, bool)>;

/// What [`plan_difference_on_units`] decided.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitDifferencePlan {
    /// Every leaf of the cut unit with what is left of it, bottom-most first: the outlines that
    /// replace it in place, or `None` when nothing is left and it goes away.
    pub minuend: Vec<(NodeId, Option<Outlines>)>,
    /// The leaves of all other units: what was subtracted, removed afterwards.
    pub subtrahend: Vec<NodeId>,
    /// Whether one result has several outlines (a compound path).
    pub compound: bool,
}

/// Plans `op` (Difference or Reverse difference) over the selected `units` (each the leaves of one object or group).
///
/// The stacking order decides, never the order of `units`: the unit whose first leaf lies lowest
/// in `objects` is cut (the highest for the reverse), each of its leaves by the union of the leaves of all other units. With
/// one unit only (a single group) its leaves are the operands and the bottom-most one is cut.
///
/// # Errors
/// [`BooleanRefusal::NeedsTwo`] below two leaves, [`BooleanRefusal::Empty`] when nothing is left
/// of any cut leaf, otherwise the refusal of the kernel plan.
pub fn plan_difference_on_units(
    objects: &[ObjectSnapshot],
    op: BooleanOp,
    units: &[Vec<NodeId>],
    minter: &mut AnchorIdMinter,
) -> Result<UnitDifferencePlan, BooleanRefusal> {
    let rank = |id: &NodeId| objects.iter().position(|o| o.id() == *id);
    let mut ordered: Vec<Vec<NodeId>> = units
        .iter()
        .map(|leaves| {
            let mut leaves = leaves.clone();
            leaves.sort_by_key(rank);
            leaves
        })
        .filter(|leaves| !leaves.is_empty())
        .collect();
    ordered.sort_by_key(|leaves| rank(&leaves[0]));
    if ordered.len() == 1 {
        // One group: its leaves are the operands, the bottom-most is cut.
        ordered = ordered
            .remove(0)
            .into_iter()
            .map(|leaf| vec![leaf])
            .collect();
    }
    if ordered.len() < 2 {
        return Err(BooleanRefusal::NeedsTwo);
    }
    let cut = if op == BooleanOp::ReverseDifference {
        ordered.pop().unwrap_or_default()
    } else {
        ordered.remove(0)
    };
    let subtrahend: Vec<NodeId> = ordered.into_iter().flatten().collect();
    let mut minuend = Vec::with_capacity(cut.len());
    let mut compound = false;
    for leaf in cut {
        let mut selection = ObjectSelection::new();
        selection.add(leaf);
        for &id in &subtrahend {
            selection.add(id);
        }
        match plan_boolean(objects, &selection, op, minter) {
            Ok(plan) => {
                compound |= plan.compound;
                minuend.push((leaf, Some(plan.outlines)));
            }
            Err(BooleanRefusal::Empty) => minuend.push((leaf, None)),
            Err(other) => return Err(other),
        }
    }
    if minuend.iter().all(|(_, outlines)| outlines.is_none()) {
        return Err(BooleanRefusal::Empty);
    }
    Ok(UnitDifferencePlan {
        minuend,
        subtrahend,
        compound,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::{Document, Length, Point, RectBounds};

    fn rect(document: &Document, x: f64, y: f64, side: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, y),
            width: Length::from_mm(side),
            height: Length::from_mm(side),
        })
    }

    fn objects(document: &Document) -> Vec<ObjectSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.object(id))
            .collect()
    }

    fn plan(
        document: &Document,
        units: &[Vec<NodeId>],
    ) -> Result<UnitDifferencePlan, BooleanRefusal> {
        plan_difference_on_units(
            &objects(document),
            BooleanOp::Difference,
            units,
            &mut AnchorIdMinter::new(9),
        )
    }

    #[test]
    fn a_path_minus_a_group_subtracts_everything_in_the_group() {
        let document = Document::new(1);
        let big = rect(&document, 0.0, 0.0, 40.0);
        let a = rect(&document, 5.0, 5.0, 10.0);
        let b = rect(&document, 25.0, 25.0, 10.0);
        let got = plan(&document, &[vec![a, b], vec![big]]).unwrap();
        assert_eq!(got.subtrahend, vec![a, b]);
        assert_eq!(got.minuend.len(), 1);
        assert_eq!(got.minuend[0].0, big);
        assert_eq!(
            got.minuend[0].1.as_ref().unwrap().len(),
            3,
            "outer plus two holes"
        );
        assert!(got.compound);
    }

    #[test]
    fn a_group_minus_a_path_cuts_each_leaf_and_drops_a_covered_one() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 20.0);
        let b = rect(&document, 100.0, 0.0, 10.0);
        let cover = rect(&document, 95.0, -5.0, 30.0);
        let got = plan(&document, &[vec![cover], vec![a, b]]).unwrap();
        assert_eq!(got.subtrahend, vec![cover]);
        assert_eq!(
            got.minuend.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![a, b]
        );
        assert!(
            got.minuend[0].1.is_some(),
            "a is untouched but still planned"
        );
        assert!(got.minuend[1].1.is_none(), "b is covered completely");
    }

    #[test]
    fn a_single_group_cuts_its_bottom_leaf_by_the_rest() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 20.0);
        let b = rect(&document, 10.0, 10.0, 20.0);
        let got = plan(&document, &[vec![b, a]]).unwrap();
        assert_eq!(got.minuend.len(), 1);
        assert_eq!(got.minuend[0].0, a);
        assert_eq!(got.subtrahend, vec![b]);
    }

    #[test]
    fn a_reverse_difference_cuts_the_top_unit_by_the_rest() {
        let document = Document::new(1);
        let low = rect(&document, 0.0, 0.0, 40.0);
        let a = rect(&document, 5.0, 5.0, 10.0);
        let b = rect(&document, 25.0, 25.0, 10.0);
        let got = plan_difference_on_units(
            &objects(&document),
            BooleanOp::ReverseDifference,
            &[vec![low], vec![a, b]],
            &mut AnchorIdMinter::new(9),
        );
        // The top group lies inside the bottom rectangle: nothing is left of any of its leaves.
        assert_eq!(got, Err(BooleanRefusal::Empty));
        let far = rect(&document, 100.0, 0.0, 10.0);
        let got = plan_difference_on_units(
            &objects(&document),
            BooleanOp::ReverseDifference,
            &[vec![low], vec![far]],
            &mut AnchorIdMinter::new(9),
        )
        .unwrap();
        assert_eq!(
            got.minuend.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![far]
        );
        assert_eq!(got.subtrahend, vec![low]);
    }

    #[test]
    fn fewer_than_two_leaves_and_a_fully_covered_cut_are_refused() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let big = rect(&document, -5.0, -5.0, 30.0);
        assert_eq!(plan(&document, &[vec![a]]), Err(BooleanRefusal::NeedsTwo));
        assert_eq!(
            plan(&document, &[vec![a], vec![big]]),
            Err(BooleanRefusal::Empty)
        );
    }

    // Intersection and Exclusion read a group as ONE unit, the union of its leaves.

    fn grouped(
        document: &Document,
        op: BooleanOp,
        ids: &[NodeId],
        groups: &[Vec<NodeId>],
    ) -> Result<crate::boolean::BooleanPlan, BooleanRefusal> {
        let mut selection = ObjectSelection::new();
        selection.set(ids);
        crate::boolean::plan_boolean_grouped(
            &objects(document),
            &selection,
            op,
            groups,
            &mut AnchorIdMinter::new(9),
        )
    }

    #[test]
    fn a_group_of_disjoint_shapes_intersected_with_a_bar_gives_two_pieces() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let b = rect(&document, 30.0, 0.0, 10.0);
        let bar = document.create_rect(RectBounds {
            origin: Point::new(-5.0, 2.0),
            width: Length::from_mm(60.0),
            height: Length::from_mm(4.0),
        });
        let plan = grouped(
            &document,
            BooleanOp::Intersection,
            &[a, b, bar],
            &[vec![a, b]],
        )
        .unwrap();
        assert_eq!(plan.outlines.len(), 2, "one piece per leaf of the group");
        assert_eq!(plan.operands.len(), 3);
    }

    #[test]
    fn leaves_as_separate_operands_would_intersect_to_nothing() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let b = rect(&document, 30.0, 0.0, 10.0);
        let bar = rect(&document, -5.0, 2.0, 60.0);
        assert_eq!(
            grouped(&document, BooleanOp::Intersection, &[a, b, bar], &[]).unwrap_err(),
            BooleanRefusal::Empty
        );
    }

    #[test]
    fn group_intersected_with_group_uses_both_unions() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let b = rect(&document, 30.0, 0.0, 10.0);
        let c = rect(&document, 5.0, 5.0, 10.0);
        let d = rect(&document, 35.0, 5.0, 10.0);
        let plan = grouped(
            &document,
            BooleanOp::Intersection,
            &[a, b, c, d],
            &[vec![a, b], vec![c, d]],
        )
        .unwrap();
        assert_eq!(plan.outlines.len(), 2, "5 x 5 overlap at each end");
    }

    #[test]
    fn exclusion_takes_the_group_as_one_unit() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0);
        let b = rect(&document, 5.0, 0.0, 10.0);
        let c = rect(&document, 5.0, 0.0, 10.0);
        // a and b overlap inside the group: that overlap is covered once by the unit, so c
        // (which equals b) leaves only a's left strip.
        let plan = grouped(&document, BooleanOp::Exclusion, &[a, b, c], &[vec![a, b]]).unwrap();
        assert_eq!(plan.outlines.len(), 1);
    }
}
