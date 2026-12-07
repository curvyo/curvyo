//! The Select lasso as a closed area (`specs/s4h2-select-lasso-area/` criteria 15 to 17): the
//! combine keys over five rectangles, a lasso that selects nothing and the units in flight.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use curvyo_document_core::{
    Document, Length, NodeId, ObjectSnapshot, Point, RectBounds, Tolerance,
};
use curvyo_ui_core::{
    AnchorIdMinter, GestureShape, Modifiers, ObjectSelection, SelectTool,
    TransformHandleTolerances, Units,
};

const ALT: Modifiers = Modifiers::NONE.with_alt(true);
const ALT_SHIFT: Modifiers = Modifiers::new(true, false).with_alt(true);
const ALT_CTRL: Modifiers = Modifiers::new(false, true).with_alt(true);
const ALT_BOTH: Modifiers = Modifiers::new(true, true).with_alt(true);

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

struct Rig {
    document: Document,
    selection: ObjectSelection,
    tool: SelectTool,
    minter: AnchorIdMinter,
    ids: Vec<NodeId>,
}

impl Rig {
    /// Five 10 mm squares at x = 0, 20, 40, 60, 80 with 1 to 3 selected.
    fn new() -> Self {
        let document = Document::new(1);
        let ids: Vec<NodeId> = (0..5)
            .map(|i| {
                document.create_rect(RectBounds {
                    origin: pt(f64::from(i) * 20.0, 0.0),
                    width: Length::from_mm(10.0),
                    height: Length::from_mm(10.0),
                })
            })
            .collect();
        let mut tool = SelectTool::new();
        tool.set_units(Arc::new(Units::build(&document, None)));
        let mut selection = ObjectSelection::new();
        selection.set(&ids[..3]);
        Self {
            document,
            selection,
            tool,
            minter: AnchorIdMinter::new(9),
            ids,
        }
    }

    fn objects(&self) -> Vec<ObjectSnapshot> {
        self.document
            .object_ids()
            .into_iter()
            .filter_map(|id| self.document.object(id))
            .collect()
    }

    fn press(&mut self, at: Point, modifiers: Modifiers) {
        let objects = self.objects();
        self.tool.pointer_down(
            &objects,
            &mut self.selection,
            at,
            Tolerance::from_mm(2.0),
            TransformHandleTolerances::at_scale(4.0),
            modifiers,
        );
    }

    /// A rectangular lasso from the press to `corner`, and the release there.
    fn lasso(&mut self, press_with: Modifiers, release_with: Modifiers, around: [f64; 4]) {
        let [x0, y0, x1, y1] = around;
        self.press(pt(x0, y0), press_with);
        for to in [pt(x1, y0), pt(x1, y1), pt(x0, y1)] {
            self.tool
                .pointer_moved(to, release_with, &mut self.selection);
        }
        let objects = self.objects();
        self.tool.pointer_up(
            &self.document,
            &objects,
            &mut self.selection,
            pt(x0, y1),
            release_with,
            &mut self.minter,
        );
    }

    fn selected(&self) -> Vec<usize> {
        self.ids
            .iter()
            .enumerate()
            .filter(|(_, id)| self.selection.ids().contains(id))
            .map(|(i, _)| i)
            .collect()
    }
}

/// Around squares 2 and 3 (index 1 and 2), clear of the rest.
const AROUND_TWO_AND_THREE: [f64; 4] = [15.0, -5.0, 55.0, 15.0];

#[test]
fn plain_replaces_shift_adds_and_ctrl_removes_strictly() {
    let mut rig = Rig::new();
    assert_eq!(rig.selected(), vec![0, 1, 2]);
    rig.lasso(ALT, ALT, AROUND_TWO_AND_THREE);
    assert_eq!(rig.selected(), vec![1, 2], "replace");
    let mut rig = Rig::new();
    rig.lasso(ALT_SHIFT, ALT_SHIFT, [55.0, -5.0, 95.0, 15.0]);
    assert_eq!(rig.selected(), vec![0, 1, 2, 3, 4], "add");
    let mut rig = Rig::new();
    rig.lasso(ALT_CTRL, ALT_CTRL, AROUND_TWO_AND_THREE);
    assert_eq!(rig.selected(), vec![0], "remove exactly those");
    let mut rig = Rig::new();
    rig.lasso(ALT_CTRL, ALT_CTRL, [55.0, -5.0, 95.0, 15.0]);
    assert_eq!(rig.selected(), vec![0, 1, 2], "Ctrl never adds");
    let mut rig = Rig::new();
    rig.lasso(ALT_BOTH, ALT_BOTH, AROUND_TWO_AND_THREE);
    assert_eq!(rig.selected(), vec![0], "Ctrl wins over Shift");
}

#[test]
fn nothing_hit_clears_on_plain_and_keeps_on_shift_or_ctrl() {
    for (modifiers, expected) in [
        (ALT, vec![]),
        (ALT_SHIFT, vec![0, 1, 2]),
        (ALT_CTRL, vec![0, 1, 2]),
    ] {
        let mut rig = Rig::new();
        rig.lasso(modifiers, modifiers, [200.0, 200.0, 240.0, 240.0]);
        assert_eq!(rig.selected(), expected);
    }
}

#[test]
fn the_units_in_flight_are_read_until_the_gesture_ends() {
    let mut rig = Rig::new();
    rig.press(pt(15.0, -5.0), ALT);
    assert_eq!(rig.tool.lasso_inside(), &[] as &[NodeId]);
    for to in [pt(55.0, -5.0), pt(55.0, 15.0), pt(15.0, 15.0)] {
        rig.tool.pointer_moved(to, ALT, &mut rig.selection);
    }
    assert_eq!(rig.tool.lasso_inside(), &rig.ids[1..3]);
    let live = rig.tool.live_gesture(pt(15.0, 15.0), ALT).unwrap();
    assert!(matches!(live.shape, GestureShape::Area(ref points) if points.len() >= 4));
    assert_eq!(
        rig.selected(),
        vec![0, 1, 2],
        "nothing changes before the release"
    );
    rig.tool.cancel_gesture();
    assert_eq!(rig.tool.lasso_inside(), &[] as &[NodeId]);
    assert_eq!(rig.selected(), vec![0, 1, 2]);
}
