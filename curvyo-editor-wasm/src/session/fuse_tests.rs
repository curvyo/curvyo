//! Bridge in the session (`specs/0156-fused-lettering` criteria 1, 2, 4, 11, 14, 18 and 20): the
//! laser-page gate, the one-page refusal, the result group in one step that undo takes back, the
//! Outline's operations, the refusal under an assigned group, run-twice determinism and
//! save-and-reopen.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds, unpack};
use curvyo_ui_core::{FuseMode, FuseSettings};

use curvyo_laser_core::operations::{ChainScope, OperationList};

use super::fuse::{FuseAvailability, FuseOutcome, FuseSessionRefusal};
use super::{Session, Tool};

const LETTERING: FuseSettings = FuseSettings {
    mode: FuseMode::Lettering,
    width_mm: 1.0,
    reach_mm: 5.0,
    join_all: false,
    bridges_per_island: 2.0,
};

/// Two bars 3 mm apart drawn on the laser page; returns them.
fn bars(s: &mut Session) -> (NodeId, NodeId) {
    let o = s
        .document
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap()
        .origin;
    let bar = |x: f64| {
        RectBounds::from_corners(
            Point::new(o.x + x, o.y + 10.0),
            Point::new(o.x + x + 2.0, o.y + 20.0),
        )
    };
    s.recording_unguarded(|this| {
        (
            this.document.create_rect(bar(10.0)),
            this.document.create_rect(bar(15.0)),
        )
    })
}

/// A laser page made active and two bars 3 mm apart drawn on it, both selected; returns them.
fn laser_with_bars(seed: u64) -> (Session, NodeId, NodeId) {
    let mut s = Session::new(seed);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let (a, b) = bars(&mut s);
    s.set_tool(Tool::Select);
    s.selection.set(&[a, b]);
    (s, a, b)
}

/// The Bridge result: the one selected unit, a group.
fn result(s: &Session) -> NodeId {
    let units = s.units().selected(s.selection.ids());
    assert_eq!(units.len(), 1, "one result selected");
    units[0].id
}

fn name(s: &Session, id: NodeId) -> Option<String> {
    s.document.node_registers(id).and_then(|r| r.name)
}

/// Criteria 1 and 2: Bridge exists on a laser page only; dimmed without a selection.
#[test]
fn bridge_is_present_on_a_laser_page_only() {
    let mut s = Session::new(310_001);
    assert_eq!(s.fuse_availability(), FuseAvailability::Absent);
    assert_eq!(s.apply_fuse(LETTERING), FuseOutcome::Ignored);
    let (mut s, _, _) = laser_with_bars(310_002);
    assert_eq!(s.fuse_availability(), FuseAvailability::Ready);
    s.selection.set(&[]);
    assert_eq!(s.fuse_availability(), FuseAvailability::NeedsOne);
    s.activate_page(curvyo_document_core::FIRST_PAGE_ID);
    assert_eq!(s.fuse_availability(), FuseAvailability::Absent);
}

/// Criteria 11 and 18: one step "Bridge", the group selected, Outline above Bridges, the names;
/// undo restores the operands.
#[test]
fn bridge_writes_one_group_in_one_step_and_undo_restores() {
    let (mut s, a, b) = laser_with_bars(310_003);
    let steps = s.document.own_step_count();
    assert_eq!(s.apply_fuse(LETTERING), FuseOutcome::Applied { bridges: 1 });
    assert_eq!(s.document.own_step_count(), steps + 1);
    let group = result(&s);
    assert_eq!(name(&s, group).as_deref(), Some("Bridged lettering"));
    let children = s.document.children(Some(group));
    assert_eq!(children.len(), 2);
    assert_eq!(name(&s, children[1]).as_deref(), Some("Outline"));
    assert_eq!(name(&s, children[0]).as_deref(), Some("Bridges"));
    let bridges = s.document.children(Some(children[0]));
    assert_eq!(name(&s, bridges[0]).as_deref(), Some("Bridge 1"));
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Bridge")
    );
    s.undo();
    assert!(s.document.object(a).is_some() && s.document.object(b).is_some());
}

/// Criterion 4: a selection with a leaf off the laser page is refused.
#[test]
fn a_leaf_off_the_laser_page_refuses() {
    let (mut s, a, _) = laser_with_bars(310_004);
    let far = s.recording_unguarded(|this| {
        this.document.create_rect(RectBounds::from_corners(
            Point::new(-5_000.0, -5_000.0),
            Point::new(-4_990.0, -4_990.0),
        ))
    });
    s.selection.set(&[a, far]);
    assert_eq!(
        s.apply_fuse(LETTERING),
        FuseOutcome::Refused(FuseSessionRefusal::OnePage)
    );
}

/// Criterion 14: the Outline carries the bottom operand's operation, the Bridges none of their
/// own; under an assigned layer Bridge runs and the Bridges inherit the layer's operation by the
/// nearest rule (Frage 404 A).
#[test]
fn the_outline_takes_the_operation_and_the_bridges_inherit_the_layer() {
    let (mut s, a, b) = laser_with_bars(310_005);
    s.selection.set(&[a]);
    let cut = s.add_test_operation("cut").unwrap();
    s.selection.set(&[a, b]);
    assert!(matches!(
        s.apply_fuse(LETTERING),
        FuseOutcome::Applied { .. }
    ));
    let group = result(&s);
    let outline = s.document.children(Some(group))[1];
    let manufacturing = s.active_manufacturing().unwrap().id;
    let op = s
        .document
        .operations(manufacturing)
        .unwrap()
        .into_iter()
        .find(|op| op.id == cut)
        .unwrap();
    assert_eq!(op.members, vec![vec![outline]]);

    let mut s = Session::new(310_006);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let layer = s.recording_unguarded(|this| this.document.new_layer(None));
    let manufacturing = s.active_manufacturing().unwrap().id;
    s.recording_unguarded(|this| {
        this.document
            .add_operation(
                manufacturing,
                &curvyo_document_core::NewOperation {
                    kind: "cut",
                    name: "Cut 1",
                    settings: None,
                },
                0,
                &[vec![layer]],
            )
            .unwrap()
    });
    s.document.set_draw_parent(Some(layer));
    let (a, b) = bars(&mut s);
    s.set_tool(Tool::Select);
    s.selection.set(&[a, b]);
    assert_eq!(s.apply_fuse(LETTERING), FuseOutcome::Applied { bridges: 1 });
    let group = result(&s);
    let parts = s.document.children(Some(group))[0];
    let bridge = s.document.children(Some(parts))[0];
    let active = s.active_operations().unwrap();
    let layer_cut = active.operations[0].id;
    assert!(
        active.operations[0]
            .members
            .iter()
            .all(|m| m != &vec![bridge]),
        "the Bridge has no assignment of its own"
    );
    let list = OperationList::new(&active.operations, active.cuts_last);
    let inherited = list
        .nearest(&s.document.key_chain(&[bridge]), ChainScope::Whole)
        .unwrap();
    assert_eq!(inherited.target, vec![layer]);
    assert_eq!(active.operations[inherited.operations[0]].id, layer_cut);
}

/// Criteria 18 and 20: two runs give the same bytes; save and reopen keeps the group.
#[test]
fn bridge_is_deterministic_and_survives_save_and_reopen() {
    let run = || {
        let (mut s, _, _) = laser_with_bars(310_007);
        s.apply_fuse(LETTERING);
        let group = result(&s);
        (s, group)
    };
    let (first, group) = run();
    let (second, _) = run();
    assert_eq!(first.objects(), second.objects());
    assert_eq!(
        first.document.children(Some(group)),
        second.document.children(Some(group))
    );
    let reopened = unpack(5, &first.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(reopened.children(Some(group)).len(), 2);
    let outline = reopened.children(Some(group))[1];
    assert_eq!(reopened.object(outline), first.document.object(outline));
}

/// The bounds of every leaf in `ids` (and their descendants), as one box.
fn bounds_of(s: &Session, ids: &[NodeId]) -> (Point, Point) {
    let mut leaves: Vec<NodeId> = Vec::new();
    let mut stack = ids.to_vec();
    while let Some(id) = stack.pop() {
        let children = s.document.children(Some(id));
        if children.is_empty() {
            leaves.push(id);
        } else {
            stack.extend(children);
        }
    }
    let boxes: Vec<(Point, Point)> = s
        .objects()
        .iter()
        .filter(|o| leaves.contains(&o.id()))
        .map(curvyo_ui_core::object_bounds)
        .collect();
    assert!(!boxes.is_empty(), "no drawn leaf under {ids:?}");
    boxes.iter().fold(boxes[0], |(lo, hi), &(a, b)| {
        (
            Point::new(lo.x.min(a.x), lo.y.min(a.y)),
            Point::new(hi.x.max(b.x), hi.y.max(b.y)),
        )
    })
}

/// A 10 mm text `word` on the active laser page, selected under the Select tool.
fn laser_text(word: &str) -> (Session, NodeId) {
    let mut s = super::text_tests::session();
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let o = s
        .document
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap()
        .origin;
    s.set_tool(Tool::Text);
    let at = Point::new(o.x + 20.0, o.y + 30.0);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    for c in word.chars() {
        s.text_input(curvyo_ui_core::TextInput::Insert(c.to_string()));
    }
    s.escape();
    super::text_tests::load_wanted(&mut s);
    let text = super::text_tests::texts(&s)[0].id;
    s.set_tool(Tool::Select);
    s.selection.set(&[text]);
    s.set_text_size(10.0);
    super::text_tests::load_wanted(&mut s);
    s.selection.set(&[text]);
    (s, text)
}

/// `specs/0165-laser-page-polish` criterion 1: Bridge on a 10 mm text gives the size and place
/// of Object to path within 0.01 mm, and Undo restores the text node byte for byte.
#[test]
fn bridge_on_a_text_keeps_its_size_and_undo_restores_it() {
    // "Hi" has no counter for Stencil to hold.
    for (word, mode) in [
        ("Hi", FuseMode::Lettering),
        ("Curvyo", FuseMode::Lettering),
        ("Curvyo", FuseMode::Stencil),
    ] {
        bridge_text_matches_its_outlines(word, FuseSettings { mode, ..LETTERING });
    }
}

fn bridge_text_matches_its_outlines(word: &str, settings: FuseSettings) {
    let (mut converted, text) = laser_text(word);
    assert_eq!(
        converted.object_to_path(),
        super::text_path::ObjectToPathOutcome::Converted
    );
    let expected = bounds_of(&converted, converted.selection.ids());

    let (mut s, text_b) = laser_text(word);
    assert_eq!(text, text_b);
    let before = super::text_tests::texts(&s)[0].clone();
    assert!((before.size.as_mm() - 10.0).abs() < 1e-9);
    let before_bounds = bounds_of(&s, &[text]);
    let node_before = s.document.object(text);
    assert!(
        matches!(s.apply_fuse(settings), FuseOutcome::Applied { .. }),
        "{word} bridged"
    );
    let group = result(&s);
    let outline = s.document.children(Some(group))[1];
    let got = bounds_of(&s, &[outline]);
    for (g, e) in [
        (got.0.x, expected.0.x),
        (got.0.y, expected.0.y),
        (got.1.x, expected.1.x),
        (got.1.y, expected.1.y),
    ] {
        assert!(
            (g - e).abs() < 0.01,
            "{word}: bridged {got:?} vs outlines {expected:?}"
        );
    }

    s.undo();
    super::text_tests::load_wanted(&mut s);
    let after = super::text_tests::texts(&s);
    assert_eq!(after.len(), 1, "the text is back");
    let after = &after[0];
    assert_eq!(after.size, before.size);
    assert_eq!(after.font, before.font);
    assert_eq!(after.placement, before.placement);
    assert_eq!(
        s.document.object(text),
        node_before,
        "the text node byte for byte"
    );
    let after_bounds = bounds_of(&s, &[text]);
    assert!((after_bounds.0.x - before_bounds.0.x).abs() < 1e-9);
    assert!((after_bounds.1.y - before_bounds.1.y).abs() < 1e-9);
}

/// Found on the way of `specs/0165`: the result is selected as a group is (its leaves), so the
/// selection frame and its handles are drawn at once, not only after a click.
#[test]
fn the_bridged_group_shows_its_selection_frame_at_once() {
    let (mut s, _, _) = laser_with_bars(310_009);
    assert_eq!(s.apply_fuse(LETTERING), FuseOutcome::Applied { bridges: 1 });
    let group = result(&s);
    let leaves = s.document.leaves_of(group);
    let selected = s.selection.ids();
    assert!(
        selected.len() == leaves.len() && leaves.iter().all(|l| selected.contains(l)),
        "the group is selected by its leaves"
    );
    let objects = s.objects();
    assert!(
        !s.select_transform_decoration_input_in(&objects)
            .handles
            .is_empty(),
        "the frame's handles are drawn"
    );
}

/// Found on the way of `specs/0165`: a linked clone of a text is refused by its cause (as Weld,
/// the kernel reads no outline from it), outlined; nothing written.
#[test]
fn a_linked_clone_of_a_text_is_refused_as_a_linked_clone() {
    let mut s = super::text_tests::with_text("Hello");
    let text = super::text_tests::texts(&s)[0].id;
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let origin = s.active_page().origin;
    let clones = s
        .recording_unguarded(|this| {
            this.document.place_linked_clones(
                &[text],
                curvyo_document_core::Vec2::new(origin.x + 40.0, origin.y + 40.0),
            )
        })
        .unwrap();
    super::text_tests::load_wanted(&mut s);
    s.set_tool(Tool::Select);
    s.selection.set(&clones);
    let steps = s.document.own_step_count();
    assert_eq!(
        s.apply_fuse(LETTERING),
        FuseOutcome::Refused(FuseSessionRefusal::LinkedClones(clones.clone()))
    );
    assert_eq!(s.document.own_step_count(), steps);
    assert!(s.command_refusal.is_some(), "the clone is outlined");
}

/// Found on the way of `specs/0165`: a placed page is refused as a placed page, not as an image.
#[test]
fn a_placed_page_is_refused_as_a_placed_page() {
    let mut s = Session::new(310_010);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(s.place_page_on_active(curvyo_document_core::FIRST_PAGE_ID));
    s.set_tool(Tool::Select);
    assert!(!s.selection.is_empty());
    assert_eq!(
        s.apply_fuse(LETTERING),
        FuseOutcome::Refused(FuseSessionRefusal::PlacedPage)
    );
}

/// `specs/0067-clipping` criterion 17 (architect review R1): Bridge flattens the selection into
/// its leaves, so a clip group's clip would be bridged as artwork; it is refused with the groups
/// hint, the clip group outlined, nothing written.
#[test]
fn a_clip_group_is_refused_as_a_group() {
    let (mut s, a, b) = laser_with_bars(310_011);
    let group = s
        .recording_unguarded(|this| this.document.set_clip(&[a, b]))
        .unwrap();
    s.selection.set(&s.document.leaves_of(group));
    let steps = s.document.own_step_count();
    assert_eq!(
        s.apply_fuse(LETTERING),
        FuseOutcome::Refused(FuseSessionRefusal::ClipGroups(vec![group]))
    );
    assert_eq!(s.document.own_step_count(), steps);
    assert!(s.command_refusal.is_some(), "the clip group is outlined");
    assert!(s.document.is_clip_group(group));
}
