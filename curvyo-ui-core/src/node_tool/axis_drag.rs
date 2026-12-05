//! The axis lock of a node or handle drag: the displacement from the press, limited to one axis
//! while Shift is held after the drag threshold (`0172` criteria 1 to 5, 7).

use curvyo_document_core::{Point, Tolerance, Vec2};

use crate::axis_lock::{Axis, lock_axis};
use crate::transform_drag::DragOrigin;

/// A net displacement shorter than this (millimetres) writes nothing (`0172` criterion 7).
pub(super) const NO_DISPLACEMENT_MM: f64 = 1e-9;

/// What the Node tool's live readout, origin axes and Lock badge need of a node or handle drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveNodeMove {
    /// Where the dragged node (or handle end) was at the press: the origin axes pass through it.
    pub origin: Point,
    /// The displacement the drag would commit now, snapping included.
    pub offset: Vec2,
    /// The axis in force, `None` when no lock is.
    pub axis: Option<Axis>,
}

/// The press point, the drag threshold and the last locked axis of a node or handle drag.
#[derive(Debug, Clone, Copy)]
pub(super) struct DragLock {
    origin: DragOrigin,
    last_axis: Option<Axis>,
}

impl DragLock {
    /// A drag pressed at `down_at` whose lock arms once the pointer is farther than `threshold`.
    pub(super) const fn new(down_at: Point, threshold: Tolerance) -> Self {
        Self {
            origin: DragOrigin::new(down_at, threshold.as_mm(), false),
            last_axis: None,
        }
    }

    /// Records a pointer position: the threshold, once left, stays left, and the axis of a lock
    /// is remembered to break an exact tie.
    pub(super) fn note(&mut self, point: Point, shift: bool) {
        self.origin.note(point);
        if shift && self.origin.is_active_at(point) {
            let raw = self.origin.down_at.vector_to(point);
            self.last_axis = Some(lock_axis(raw, self.last_axis).1);
        }
    }

    /// The displacement from the press at the raw pointer `raw`: locked to one axis with Shift
    /// after the threshold, free otherwise. `snap_offset` is added after the lock, its locked
    /// component dropped (a target never pulls the locked coordinate).
    pub(super) fn displacement(
        &self,
        raw: Point,
        shift: bool,
        snap_offset: Vec2,
    ) -> (Vec2, Option<Axis>) {
        let free = self.origin.down_at.vector_to(raw);
        if !(shift && self.origin.is_active_at(raw)) {
            return (free + snap_offset, None);
        }
        let (locked, axis) = lock_axis(free, self.last_axis);
        let correction = match axis {
            Axis::X => Vec2::new(snap_offset.x, 0.0),
            Axis::Y => Vec2::new(0.0, snap_offset.y),
        };
        (locked + correction, Some(axis))
    }

    /// Whether the pointer has left the drag threshold (now or earlier).
    pub(super) fn armed_at(&self, raw: Point) -> bool {
        self.origin.is_active_at(raw)
    }

    /// The press point.
    pub(super) const fn down_at(&self) -> Point {
        self.origin.down_at
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, AnchorKind, Document, NewAnchor};

    use super::*;
    use crate::Modifiers;
    use crate::node_tool::{HitTolerances, NodeTool, PointerUpOutcome};

    fn lock() -> DragLock {
        DragLock::new(Point::new(50.0, 50.0), Tolerance::from_mm(0.5))
    }

    #[test]
    fn the_axis_is_chosen_again_on_every_move() {
        let mut lock = lock();
        let a = Point::new(80.0, 53.0);
        lock.note(a, true);
        assert_eq!(
            lock.displacement(a, true, Vec2::ZERO),
            (Vec2::new(30.0, 0.0), Some(Axis::X))
        );
        let b = Point::new(82.0, 90.0);
        lock.note(b, true);
        assert_eq!(
            lock.displacement(b, true, Vec2::ZERO),
            (Vec2::new(0.0, 40.0), Some(Axis::Y))
        );
    }

    #[test]
    fn shift_inside_the_threshold_or_not_held_does_not_lock() {
        let lock = lock();
        let inside = Point::new(50.2, 50.1);
        assert_eq!(lock.displacement(inside, true, Vec2::ZERO).1, None);
        let far = Point::new(80.0, 53.0);
        assert_eq!(
            lock.displacement(far, false, Vec2::ZERO),
            (Vec2::new(30.0, 3.0), None)
        );
    }

    #[test]
    fn a_snap_pull_on_the_locked_coordinate_is_dropped() {
        let mut lock = lock();
        let at = Point::new(80.0, 53.0);
        lock.note(at, true);
        let (offset, axis) = lock.displacement(at, true, Vec2::new(0.25, -0.3));
        assert_eq!(axis, Some(Axis::X));
        assert_eq!(offset, Vec2::new(30.25, 0.0));
    }

    #[test]
    fn an_exact_tie_keeps_the_previous_axis() {
        let mut lock = lock();
        let first = Point::new(50.0, 70.0);
        lock.note(first, true);
        let tie = Point::new(70.0, 70.0);
        lock.note(tie, true);
        assert_eq!(lock.displacement(tie, true, Vec2::ZERO).1, Some(Axis::Y));
    }

    const TOLERANCES: HitTolerances = HitTolerances {
        point: Tolerance::from_mm(2.0),
        handle: Tolerance::from_mm(4.0),
        segment: Tolerance::from_mm(1.0),
        drag_threshold: Tolerance::from_mm(0.5),
    };
    const SHIFT: Modifiers = Modifiers::new(true, false);

    /// A path of nodes at (50,50), (100,50) and (100,100), all with handles (+-3, 0).
    fn three_nodes() -> (Document, curvyo_document_core::NodeId, [AnchorId; 3]) {
        let document = Document::new(1);
        let ids = [
            AnchorId::new(1, 1),
            AnchorId::new(1, 2),
            AnchorId::new(1, 3),
        ];
        let at = [(50.0, 50.0), (100.0, 50.0), (100.0, 100.0)];
        let anchors: Vec<_> = ids
            .iter()
            .zip(at)
            .map(|(&id, (x, y))| NewAnchor {
                id,
                point: Point::new(x, y),
                handle_in: Vec2::new(-3.0, 0.0),
                handle_out: Vec2::new(3.0, 0.0),
                kind: AnchorKind::Corner,
            })
            .collect();
        let path = document.create_path(&anchors, false);
        (document, path, ids)
    }

    fn select_first(tool: &mut NodeTool, document: &Document, path: curvyo_document_core::NodeId) {
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(50.0, 50.0), TOLERANCES, false);
        tool.pointer_up(document, Point::new(50.0, 50.0), Modifiers::NONE);
    }

    fn drag_to(
        tool: &mut NodeTool,
        document: &Document,
        path: curvyo_document_core::NodeId,
        to: Point,
        shift: bool,
    ) {
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_moved(&paths, to, shift, TOLERANCES.drag_threshold);
    }

    /// AC 1: 50,50 to 80,53 gives 80,50; on to 82,90 gives 50,90 (axis chosen again).
    #[test]
    fn ac1_a_shift_drag_moves_on_the_axis_of_the_larger_displacement() {
        let (document, path, ids) = three_nodes();
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(50.0, 50.0), TOLERANCES, false);
        let first = Point::new(80.0, 53.0);
        drag_to(&mut tool, &document, path, first, true);
        let live = tool.live_drag(first, true).expect("a drag");
        assert_eq!(
            live,
            crate::LiveNodeDrag::Nodes {
                positions: vec![(path, ids[0], Point::new(80.0, 50.0))]
            }
        );
        let second = Point::new(82.0, 90.0);
        drag_to(&mut tool, &document, path, second, true);
        let live = tool.live_drag(second, true).expect("a drag");
        assert_eq!(
            live,
            crate::LiveNodeDrag::Nodes {
                positions: vec![(path, ids[0], Point::new(50.0, 90.0))]
            }
        );
        let outcome = tool.pointer_up(&document, second, SHIFT);
        assert_eq!(outcome, PointerUpOutcome::NodesMoved);
        let anchors = document.path(path).expect("exists").anchors;
        assert_eq!(anchors[0].point, Point::new(50.0, 90.0));
    }

    /// AC 2: every selected node moves by the locked displacement, handles and other nodes stay.
    #[test]
    fn ac2_all_selected_nodes_move_by_the_locked_displacement() {
        let (document, path, _) = three_nodes();
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let paths = vec![document.path(path).expect("exists")];
        // A Shift press adds the second node (the "add to selection" meaning); then drag it.
        tool.pointer_down(&paths, Point::new(100.0, 50.0), TOLERANCES, true);
        let to = Point::new(112.0, 60.0);
        drag_to(&mut tool, &document, path, to, true);
        tool.pointer_up(&document, to, SHIFT);
        let anchors = document.path(path).expect("exists").anchors;
        assert_eq!(anchors[0].point, Point::new(62.0, 50.0));
        assert_eq!(anchors[1].point, Point::new(112.0, 50.0));
        assert_eq!(anchors[2].point, Point::new(100.0, 100.0));
        for anchor in &anchors {
            assert_eq!(anchor.handle_out, Vec2::new(3.0, 0.0));
            assert_eq!(anchor.handle_in, Vec2::new(-3.0, 0.0));
        }
    }

    /// AC 3: Shift at the press only adds to the selection; the lock starts on a later move.
    #[test]
    fn ac3_shift_at_the_press_does_not_lock_and_shift_released_unlocks() {
        let (document, path, ids) = three_nodes();
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(50.0, 50.0), TOLERANCES, false);
        // Inside the drag threshold even Shift on the move locks nothing.
        let near = Point::new(50.2, 50.1);
        drag_to(&mut tool, &document, path, near, true);
        assert_eq!(tool.live_node_move(near, true, Vec2::ZERO), None);
        let far = Point::new(80.0, 53.0);
        drag_to(&mut tool, &document, path, far, false);
        let free = crate::LiveNodeDrag::Nodes {
            positions: vec![(path, ids[0], far)],
        };
        assert_eq!(tool.live_drag(far, false), Some(free));
        drag_to(&mut tool, &document, path, far, true);
        let live = tool.live_node_move(far, true, Vec2::ZERO).expect("armed");
        assert_eq!(
            (live.offset, live.axis),
            (Vec2::new(30.0, 0.0), Some(Axis::X))
        );
        drag_to(&mut tool, &document, path, far, false);
        assert_eq!(
            tool.live_node_move(far, false, Vec2::ZERO)
                .expect("armed")
                .axis,
            None
        );
    }

    /// AC 5: a snap offset on the locked coordinate is ignored, the free axis keeps its pull.
    #[test]
    fn ac5_snapping_acts_only_on_the_free_axis() {
        let (document, path, ids) = three_nodes();
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(50.0, 50.0), TOLERANCES, false);
        let to = Point::new(80.0, 53.0);
        drag_to(&mut tool, &document, path, to, true);
        let live = tool.live_drag_snapped(to, true, Vec2::new(0.2, -0.3));
        assert_eq!(
            live,
            Some(crate::LiveNodeDrag::Nodes {
                positions: vec![(path, ids[0], Point::new(80.2, 50.0))]
            })
        );
        tool.pointer_up_snapped(&document, to, Vec2::new(0.2, -0.3), SHIFT);
        assert_eq!(
            document.path(path).expect("exists").anchors[0].point,
            Point::new(80.2, 50.0)
        );
    }

    /// AC 7: a locked drag whose net displacement is under 1e-9 mm writes nothing.
    #[test]
    fn ac7_a_net_displacement_under_a_nanometre_writes_nothing() {
        let (document, path, _) = three_nodes();
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let before = document.version();
        let paths = vec![document.path(path).expect("exists")];
        tool.pointer_down(&paths, Point::new(50.0, 50.0), TOLERANCES, false);
        drag_to(&mut tool, &document, path, Point::new(80.0, 50.0), true);
        let back = Point::new(50.0 + 1e-10, 50.0 + 5e-11);
        drag_to(&mut tool, &document, path, back, true);
        assert_eq!(
            tool.pointer_up(&document, back, SHIFT),
            PointerUpOutcome::NoOp
        );
        assert_eq!(document.version(), before);
    }

    /// AC 4: a Symmetric node whose out handle is (+10,+10), dragged with Shift to (+25,+12),
    /// ends with out (+25,+10) and in (-25,-10).
    #[test]
    fn ac4_a_shift_handle_drag_locks_the_handle_end_and_the_pair_follows() {
        let document = Document::new(1);
        let a = AnchorId::new(1, 1);
        let path = document.create_path(
            &[
                NewAnchor {
                    id: a,
                    point: Point::new(50.0, 50.0),
                    handle_in: Vec2::new(-10.0, -10.0),
                    handle_out: Vec2::new(10.0, 10.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(200.0, 50.0)),
            ],
            false,
        );
        let mut tool = NodeTool::new();
        select_first(&mut tool, &document, path);
        let paths = vec![document.path(path).expect("exists")];
        let down = tool.pointer_down(&paths, Point::new(60.0, 60.0), TOLERANCES, false);
        assert_eq!(down, crate::NodePointerDownOutcome::Handle);
        let to = Point::new(75.0, 62.0);
        drag_to(&mut tool, &document, path, to, true);
        let Some(crate::LiveNodeDrag::Handle {
            handle_in,
            handle_out,
            ..
        }) = tool.live_drag(to, true)
        else {
            panic!("a handle drag");
        };
        assert_eq!(
            (handle_out, handle_in),
            (Vec2::new(25.0, 10.0), Vec2::new(-25.0, -10.0))
        );
        tool.pointer_up(&document, to, SHIFT);
        let anchor = document.path(path).expect("exists").anchors[0].clone();
        assert_eq!(
            (anchor.handle_out, anchor.handle_in),
            (Vec2::new(25.0, 10.0), Vec2::new(-25.0, -10.0))
        );
    }
}
