//! Clip groups as the maker meets them (`specs/0067-clipping` slice 1, ADR 0109 §5): when Set clip
//! and Release clip act and what their tooltips and refusals say, which part of a clipped leaf a
//! press hits, and the visible region a clip group's box and outputs read. The writes are
//! `Document::set_clip` and `Document::release_clip`; the session calls them.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{
    AnchorId, Angle, ClipError, CurveKind, Document, FillPaint, NewAnchor, NodeId, ObjectSnapshot,
    PathSnapshot, Point, Style, SubpathSnapshot, Vec2, outline_of_rotated,
};
use curvyo_geometry_core::{
    CLIP_TOLERANCE, ClipArea, Outline, OutlineTriple, clip_closed, clip_open,
    contains_point_in_outlines,
};

use crate::clip_visible::{Counted, GroupVisible, LeafBox};
use crate::object_selection::ObjectSelection;
use crate::units::Units;

/// The refusal of a top object that cannot clip (criteria 3, 3c).
pub const NOT_A_CLIP_NOTICE: &str =
    "Set clip needs a closed shape or a text on top. Nothing was changed.";

/// The outlines a clip leaf clips by, every one read as closed (its nonzero fill area): a
/// primitive's turned outline, a path's or clone's outlines, a text's laid-out glyphs (none
/// before it is laid out).
#[must_use]
pub fn clip_outlines(object: &ObjectSnapshot) -> Vec<Vec<OutlineTriple>> {
    if let ObjectSnapshot::Primitive(primitive) = object {
        let outline = outline_of_rotated(&primitive.shape, primitive.rotation);
        return vec![
            outline
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect(),
        ];
    }
    object.drawn_path().map_or_else(Vec::new, |path| {
        path.subpaths()
            .map(|subpath| {
                subpath
                    .anchors
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect()
            })
            .collect()
    })
}

/// The area the clips `chain` leave visible (their intersection); empty when one has no area.
#[must_use]
pub fn clip_area_of(chain: &[&ObjectSnapshot]) -> ClipArea {
    let outlines: Vec<Vec<Vec<OutlineTriple>>> = chain.iter().map(|c| clip_outlines(c)).collect();
    let operands: Vec<Vec<Outline<'_>>> = outlines
        .iter()
        .map(|clip| clip.iter().map(|o| Outline::new(o, true)).collect())
        .collect();
    let refs: Vec<&[Outline<'_>]> = operands.iter().map(Vec::as_slice).collect();
    ClipArea::of_chain(&refs, CLIP_TOLERANCE).unwrap_or_default()
}

/// The outlines a content leaf shows, each with whether it is closed: a text's laid-out glyphs, a
/// picture's frame, a shape's or path's outlines; a kind without outlines (a dimension, a mark, a
/// sketch) by its box as one closed rectangle.
pub(crate) fn leaf_outlines(leaf: &ObjectSnapshot) -> Vec<(Vec<OutlineTriple>, bool)> {
    let outlines = match leaf {
        ObjectSnapshot::Text(_) => {
            return clip_outlines(leaf)
                .into_iter()
                .map(|anchors| (anchors, true))
                .collect();
        }
        ObjectSnapshot::Image(image) => crate::image_frame::frame_outline(image),
        _ => crate::boolean::outlines_of(leaf),
    };
    if !outlines.is_empty() {
        return outlines;
    }
    let (min, max) = crate::object_bounds::object_outline_bounds(leaf);
    let corner = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
    vec![(
        vec![
            corner(min.x, min.y),
            corner(max.x, min.y),
            corner(max.x, max.y),
            corner(min.x, max.y),
        ],
        true,
    )]
}

/// The visible region of `leaves` inside `area` as closed outlines and open pieces: the closed
/// outlines of each leaf cut by the area, its open outlines trimmed (criteria 18, 19).
#[must_use]
pub fn visible_pieces(leaves: &[&ObjectSnapshot], area: &ClipArea) -> Vec<Vec<Point>> {
    leaves
        .iter()
        .flat_map(|leaf| visible_pieces_of(leaf, area).0)
        .collect()
}

/// The visible region of `leaf` inside `area`, its closed outlines first, with their count.
pub(crate) fn visible_pieces_of(
    leaf: &ObjectSnapshot,
    area: &ClipArea,
) -> (Vec<Vec<Point>>, usize) {
    let outlines = leaf_outlines(leaf);
    let closed: Vec<Outline<'_>> = outlines
        .iter()
        .filter(|(_, c)| *c)
        .map(|(a, _)| Outline::new(a, true))
        .collect();
    let open: Vec<Outline<'_>> = outlines
        .iter()
        .filter(|(_, c)| !*c)
        .map(|(a, _)| Outline::new(a, false))
        .collect();
    let mut pieces = Vec::new();
    if !closed.is_empty() {
        pieces.extend(clip_closed(&closed, area, CLIP_TOLERANCE).unwrap_or_default());
    }
    let count = pieces.len();
    if !open.is_empty() {
        pieces.extend(clip_open(&open, area, CLIP_TOLERANCE).unwrap_or_default());
    }
    (pieces, count)
}

/// Whether a clip group clips `leaf` by geometry (criterion 8, ADR 0109 §4): the visible region
/// of its outlines is what is filled and stroked, so the stroke runs along the cut and is not
/// cut off. True for a path, shape, clone or laid-out text with a plain fill and a uniform stroke;
/// a picture, a gradient or pattern fill and a variable-width stroke stay clipped by pixels.
#[must_use]
pub fn clip_follows_geometry(leaf: &ObjectSnapshot) -> bool {
    let vector = match leaf {
        ObjectSnapshot::Path(_) | ObjectSnapshot::Primitive(_) => true,
        ObjectSnapshot::Clone(clone) => !clone.is_picture(),
        ObjectSnapshot::Text(text) => text.outline.is_some(),
        _ => false,
    };
    let fill = &leaf.style().fill;
    vector
        && !(fill.enabled && fill.paint != FillPaint::Colour)
        && leaf
            .drawn_path()
            .is_none_or(|path| path.width_points.is_empty())
}

/// `outlines` (each with whether it is closed) as one path with the id `id` and the style
/// `style`; `None` when there is none.
#[must_use]
pub fn pieces_path(
    id: NodeId,
    style: Style,
    outlines: Vec<(Vec<Point>, bool)>,
) -> Option<ObjectSnapshot> {
    let mut serial = 0;
    let mut subpaths = outlines
        .into_iter()
        .map(|(points, closed)| SubpathSnapshot {
            closed,
            anchors: points
                .into_iter()
                .map(|point| {
                    serial += 1;
                    NewAnchor::corner(AnchorId::new(0, serial), point)
                })
                .collect(),
        });
    let first = subpaths.next()?;
    Some(ObjectSnapshot::Path(PathSnapshot {
        id,
        closed: first.closed,
        style,
        anchors: first.anchors,
        extra_subpaths: subpaths.collect(),
        curve_kind: CurveKind::Bezier,
        spiro_transform: None,
        width_points: Vec::new(),
        rotation: Angle::from_radians(0.0),
        paint_runs: Vec::new(),
        series_extent: None,
    }))
}

/// The box of `pieces`, `None` when there is none (an empty visible region, criterion 20).
#[must_use]
pub fn pieces_box(pieces: &[Vec<Point>]) -> Option<(Point, Point)> {
    let mut points = pieces.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(min, max), p| {
        (
            Point::new(min.x.min(p.x), min.y.min(p.y)),
            Point::new(max.x.max(p.x), max.y.max(p.y)),
        )
    }))
}

/// The clip groups that are not entered at one context (ADR 0109 §5, criterion 9): a leaf inside
/// one is hit only where the point lies inside every clip of its chain, such a clip leaf is never
/// hit, and each leaf counts by the box of its visible part.
#[derive(Debug, Clone, Default)]
pub struct ClipMask {
    chains: HashMap<NodeId, Vec<Arc<Vec<Vec<OutlineTriple>>>>>,
    clips: HashSet<NodeId>,
    /// For each clip leaf and member, the visible boxes of its outermost clip group.
    boxes: HashMap<NodeId, Arc<GroupVisible>>,
}

impl PartialEq for ClipMask {
    fn eq(&self, other: &Self) -> bool {
        self.clips == other.clips
            && self.chains.len() == other.chains.len()
            && self.chains.keys().all(|k| other.chains.contains_key(k))
            && self.boxes.len() == other.boxes.len()
            && self
                .boxes
                .iter()
                .all(|(k, v)| other.boxes.get(k).is_some_and(|o| Arc::ptr_eq(v, o)))
    }
}

impl Eq for ClipMask {}

impl ClipMask {
    /// Adds a clip group that is not entered: its clip leaf, the leaves it clips and their
    /// visible boxes. Groups are added outermost first, so each leaf counts by the box of its
    /// outermost clip group.
    pub fn add_group(
        &mut self,
        clip: &ObjectSnapshot,
        members: &[NodeId],
        visible: &Arc<GroupVisible>,
    ) {
        let outlines = Arc::new(clip_outlines(clip));
        self.clips.insert(clip.id());
        for &leaf in members.iter().chain(std::iter::once(&clip.id())) {
            self.boxes
                .entry(leaf)
                .or_insert_with(|| Arc::clone(visible));
        }
        for &member in members {
            self.chains
                .entry(member)
                .or_default()
                .push(Arc::clone(&outlines));
        }
    }

    /// The box `leaf` counts by in a selection box, an alignment, a snap target, a page's
    /// ownership and the marquee: the visible box of its outermost clip group that is not
    /// entered, else `own(leaf)` (`None` keeps its "artwork not ready" meaning).
    pub fn counted_box(
        &self,
        leaf: &ObjectSnapshot,
        own: impl FnOnce(&ObjectSnapshot) -> Option<(Point, Point)>,
    ) -> Option<LeafBox> {
        match self
            .boxes
            .get(&leaf.id())
            .and_then(|visible| visible.counted(leaf))
        {
            None | Some(Counted::Own) => own(leaf).map(|(min, max)| LeafBox::Box(min, max)),
            Some(_) => self.boxes[&leaf.id()].leaf_box(leaf),
        }
    }

    /// Whether `leaf` is a member or the clip of a clip group that is not entered.
    #[must_use]
    pub fn is_masked(&self, leaf: NodeId) -> bool {
        self.boxes.contains_key(&leaf)
    }

    /// The outlines of the visible part of `leaf` as read, each with whether it is closed (the
    /// drag ghost, UX notes 3.1): `None` when it is not masked or counts by its own box, empty for
    /// a clip or a leaf wholly hidden.
    #[must_use]
    pub fn visible_outlines(&self, leaf: &ObjectSnapshot) -> Option<Vec<(Vec<Point>, bool)>> {
        if self.clips.contains(&leaf.id()) {
            return match self.boxes.get(&leaf.id())?.counted(leaf)? {
                Counted::Own => None,
                _ => Some(Vec::new()),
            };
        }
        self.boxes.get(&leaf.id())?.visible_outlines(leaf)
    }

    /// The outlines of the visible part of the content leaf `leaf` as drawn now (a live drag
    /// mapped), each with whether it is closed: what the canvas fills and strokes in place of the
    /// leaf (criterion 8). `None` when it is not masked, counts by its own box or was changed
    /// otherwise; empty for a clip or a leaf wholly hidden.
    #[must_use]
    pub fn shown_outlines(&self, leaf: &ObjectSnapshot) -> Option<Vec<(Vec<Point>, bool)>> {
        if self.clips.contains(&leaf.id()) {
            return self.visible_outlines(leaf);
        }
        self.boxes.get(&leaf.id())?.shown_outlines(leaf)
    }

    /// Whether nothing is masked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Whether `leaf` is a clip of a group that is not entered.
    #[must_use]
    pub fn is_clip(&self, leaf: NodeId) -> bool {
        self.clips.contains(&leaf)
    }

    /// Whether `point` is on the visible part of `leaf`.
    #[must_use]
    pub fn shows(&self, leaf: NodeId, point: Point) -> bool {
        if self.clips.contains(&leaf) {
            return false;
        }
        self.chains.get(&leaf).is_none_or(|chain| {
            chain.iter().all(|clip| {
                let outlines: Vec<Outline<'_>> =
                    clip.iter().map(|o| Outline::new(o, true)).collect();
                contains_point_in_outlines(&outlines, point)
            })
        })
    }

    /// `objects` without the clip leaves and the leaves whose visible part `point` misses.
    #[must_use]
    pub fn visible_at<'a>(
        &self,
        objects: &'a [ObjectSnapshot],
        point: Point,
    ) -> Cow<'a, [ObjectSnapshot]> {
        if self.is_empty() {
            return Cow::Borrowed(objects);
        }
        Cow::Owned(
            objects
                .iter()
                .filter(|object| self.shows(object.id(), point))
                .cloned()
                .collect(),
        )
    }
}

/// What the tooltip's muted line says of Set clip (UX notes 2.3), first match wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetClipNote {
    /// Fewer than two objects selected: the button is dimmed.
    SelectTwo,
    /// The top object is neither a closed shape nor a text: a press refuses.
    NeedsShapeOrText,
    /// A text on top: it stays editable.
    TextStaysEditable,
    /// Set clip acts.
    NothingDeleted,
}

impl SetClipNote {
    /// The line itself.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::SelectTwo => "Select two or more objects.",
            Self::NeedsShapeOrText => "Needs a closed shape or a text on top.",
            Self::TextStaysEditable => "The text stays editable.",
            Self::NothingDeleted => "Nothing is deleted.",
        }
    }
}

/// What the Clip group of the Select bar shows (criterion 1, UX notes 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipAvailability {
    /// Two or more objects of the context are selected: Set clip is lit (a press may still
    /// refuse, as the note says).
    pub set_clip: bool,
    /// A clip group is selected: Release clip acts.
    pub release_clip: bool,
    /// Set clip's muted tooltip line.
    pub note: SetClipNote,
    /// The selection holds a clip group: the Boolean, Path and Offset refusals name Release clip.
    pub holds_clip_group: bool,
}

/// The Clip group's state for `selection` among `units` of `document`.
#[must_use]
pub fn clip_availability(
    document: &Document,
    units: &Units,
    selection: &ObjectSelection,
) -> ClipAvailability {
    let selected = units.selected(selection.ids());
    let holds_clip_group = selected
        .iter()
        .any(|unit| unit.is_group && document.is_clip_group(unit.id));
    let set_clip = selected.len() >= 2;
    let note = if set_clip {
        set_clip_note(document, &selected)
    } else {
        SetClipNote::SelectTwo
    };
    ClipAvailability {
        set_clip,
        release_clip: holds_clip_group,
        note,
        holds_clip_group,
    }
}

fn set_clip_note(document: &Document, selected: &[crate::units::SelectedUnit]) -> SetClipNote {
    let ids: Vec<NodeId> = selected.iter().map(|unit| unit.id).collect();
    let top = ids
        .iter()
        .copied()
        .max_by_key(|&id| {
            let parent = document.parent_node(id);
            document.children(parent).iter().position(|&c| c == id)
        })
        .unwrap_or(ids[0]);
    match document.set_clip_check(&ids) {
        Err(ClipError::NotAClip(_)) => SetClipNote::NeedsShapeOrText,
        _ if matches!(document.object(top), Some(ObjectSnapshot::Text(_))) => {
            SetClipNote::TextStaysEditable
        }
        _ => SetClipNote::NothingDeleted,
    }
}

/// The refusal of a Boolean, Path or Offset command on a selection that holds a clip group
/// (criterion 17): "Union does not work on groups. Release the clip or Ungroup first. Nothing was
/// changed."
#[must_use]
pub fn clip_groups_refusal_notice(operation: &str) -> String {
    format!(
        "{operation} does not work on groups. Release the clip or Ungroup first. Nothing was changed."
    )
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Length, RectBounds};

    use super::*;

    fn rect(document: &Document, x: f64, size: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(size),
            height: Length::from_mm(size),
        })
    }

    #[test]
    fn the_hidden_part_and_the_clip_hit_nothing() {
        // Criterion 9.
        let document = Document::new(1);
        let (content, clip) = (rect(&document, 0.0, 100.0), rect(&document, 30.0, 40.0));
        document.set_clip(&[content, clip]).unwrap();
        let mut mask = ClipMask::default();
        let visible = Arc::new(GroupVisible::new(
            document.object(clip).unwrap(),
            vec![crate::clip_visible::VisibleMember {
                leaf: document.object(content).unwrap(),
                chain: vec![document.object(clip).unwrap()],
                is_clip: false,
            }],
        ));
        mask.add_group(&document.object(clip).unwrap(), &[content], &visible);
        assert!(
            mask.shows(content, Point::new(50.0, 20.0)),
            "inside the clip"
        );
        assert!(
            !mask.shows(content, Point::new(5.0, 5.0)),
            "the hidden part"
        );
        assert!(!mask.shows(clip, Point::new(50.0, 20.0)), "the clip itself");
        let objects = document.read_objects().objects;
        let ids: Vec<NodeId> = mask
            .visible_at(&objects, Point::new(50.0, 20.0))
            .iter()
            .map(ObjectSnapshot::id)
            .collect();
        assert_eq!(ids, vec![content]);
    }

    #[test]
    fn the_visible_region_is_the_content_inside_the_clip() {
        // Criteria 9, 19, 20.
        let document = Document::new(1);
        let (content, clip, far) = (
            rect(&document, 0.0, 100.0),
            rect(&document, 30.0, 40.0),
            rect(&document, 500.0, 10.0),
        );
        let area = clip_area_of(&[&document.object(clip).unwrap()]);
        let pieces = visible_pieces(&[&document.object(content).unwrap()], &area);
        let (min, max) = pieces_box(&pieces).unwrap();
        assert!((min.x - 30.0).abs() < 0.01 && (max.x - 70.0).abs() < 0.01);
        assert!((max.y - 40.0).abs() < 0.01);
        let none = visible_pieces(&[&document.object(far).unwrap()], &area);
        assert_eq!(pieces_box(&none), None);
    }

    #[test]
    fn availability_follows_the_selection() {
        // Criterion 1 and UX notes 2.3.
        let document = Document::new(1);
        let (a, b) = (rect(&document, 0.0, 10.0), rect(&document, 5.0, 10.0));
        let units = Units::build(&document, None);
        let mut selection = ObjectSelection::default();
        selection.set(&[a]);
        let one = clip_availability(&document, &units, &selection);
        assert!(!one.set_clip && !one.release_clip);
        assert_eq!(one.note, SetClipNote::SelectTwo);
        selection.set(&[a, b]);
        let two = clip_availability(&document, &units, &selection);
        assert!(two.set_clip && !two.release_clip);
        assert_eq!(two.note, SetClipNote::NothingDeleted);
        let group = document.set_clip(&[a, b]).unwrap();
        let units = Units::build(&document, None);
        selection.set(&document.leaves_of(group));
        let clipped = clip_availability(&document, &units, &selection);
        assert!(!clipped.set_clip && clipped.release_clip && clipped.holds_clip_group);
    }

    #[test]
    fn the_refusal_for_groups_names_release_clip() {
        assert_eq!(
            clip_groups_refusal_notice("Union"),
            "Union does not work on groups. Release the clip or Ungroup first. Nothing was changed."
        );
    }
}
