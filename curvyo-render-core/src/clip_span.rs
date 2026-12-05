//! Clip groups on the canvas (ADR 0109 §4, `specs/0067-clipping` criteria 6, 8, 10, 15, 20): which
//! leaves a clip group's clip limits, and the clip spans of the artwork that a host with a stencil
//! buffer draws them through. The clip leaf itself is never drawn as artwork.

use std::collections::{HashMap, HashSet};

use curvyo_document_core::{
    NodeId, ObjectSnapshot, Opacity, ViewTransform, drawing_outline_of_rotated,
};

use crate::color::RgbaColor;
use crate::glyphs::DrawList;
use crate::shape_preview::outline_to_anchors;
use crate::stroke::{OutlineRef, build_fill_path};

/// One end of a clip group in the artwork: the triangles of its clip's fill (the nonzero region)
/// and the nesting depth it opens or closes. A host increments the stencil inside the clip at an
/// opening mark (where it equals `depth - 1`), draws the layers that follow where it equals
/// `depth`, and decrements it again at the closing mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipMark {
    /// The vertex range of the clip's fill triangles, an artwork layer the host never paints.
    pub clip: std::ops::Range<usize>,
    /// The nesting depth, 1 for the outermost clip group.
    pub depth: u32,
    /// Whether this mark opens the clip group (else it closes it).
    pub open: bool,
    /// The number of artwork layers before the mark: images of later layers come after it.
    pub layers_before: usize,
}

impl ClipMark {
    pub(crate) fn shifted(mut self, vertices: usize, layers: usize) -> Self {
        self.clip = self.clip.start + vertices..self.clip.end + vertices;
        self.layers_before += layers;
        self
    }
}

/// The clip groups of a frame: each clip group's clip leaf and each content leaf's chain of clip
/// groups, the outermost first. Built by the session from the document (`Document::clip_groups`).
#[derive(Debug, Clone, Default)]
pub struct ClipPlan {
    clips: HashMap<NodeId, ObjectSnapshot>,
    chains: HashMap<NodeId, Vec<NodeId>>,
    hidden: HashSet<NodeId>,
    entered: HashSet<NodeId>,
}

impl ClipPlan {
    /// Adds the clip group `group` whose clip is `clip` (as the session laid it out); `members` are
    /// the leaves it clips, in any order. Groups are added outermost first, so a leaf's chain
    /// reads from the outside in. The clip leaf is not drawn as artwork.
    pub fn add_group(&mut self, group: NodeId, clip: ObjectSnapshot, members: &[NodeId]) {
        self.hidden.insert(clip.id());
        self.clips.insert(group, clip);
        for &member in members {
            self.chains.entry(member).or_default().push(group);
        }
    }

    /// Marks `group` as entered (criterion 10): its content is drawn whole at the context dim
    /// first and then inside the clip, and its clip leaf is left to the caller (drawn as a
    /// marking-style line through the guides).
    pub fn enter(&mut self, group: NodeId) {
        self.entered.insert(group);
        if let Some(clip) = self.clips.get(&group) {
            self.hidden.remove(&clip.id());
        }
    }

    /// Draws `leaf` outside every clip span, because the caller replaced it by its clipped
    /// geometry (criterion 8: the stroke follows the clipped outline). Not done, and `false`,
    /// when one of its clip groups is entered: its dimmed whole and clipped copies stay.
    pub fn unclip(&mut self, leaf: NodeId) -> bool {
        if self
            .chains
            .get(&leaf)
            .is_some_and(|chain| chain.iter().any(|g| self.entered.contains(g)))
        {
            return false;
        }
        self.chains.remove(&leaf);
        true
    }

    /// Whether the plan holds no clip group.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Whether `leaf` is a clip that is not drawn as artwork.
    #[must_use]
    pub fn hides(&self, leaf: NodeId) -> bool {
        self.hidden.contains(&leaf)
    }

    fn chain(&self, leaf: NodeId) -> &[NodeId] {
        self.chains.get(&leaf).map_or(&[], Vec::as_slice)
    }
}

/// The fill tessellation of a clip leaf: its resolved outlines filled by the nonzero rule (a text
/// by its laid-out glyphs; a text not laid out yet clips everything away).
fn clip_fill(clip: &ObjectSnapshot, view: ViewTransform) -> DrawList {
    let tolerance_mm = crate::theme::DISPLAY_TOLERANCE_PX / view.scale();
    let fill_of = |outlines: &[OutlineRef<'_>]| {
        build_fill_path(outlines)
            .map(|path| crate::fill::fill(&path, RgbaColor::opaque(0, 0, 0), tolerance_mm))
            .unwrap_or_default()
    };
    if let ObjectSnapshot::Primitive(primitive) = clip {
        let drawn = drawing_outline_of_rotated(&primitive.shape, primitive.rotation);
        let anchors = outline_to_anchors(&drawn);
        return fill_of(&[OutlineRef {
            anchors: &anchors,
            closed: true,
        }]);
    }
    let Some(path) = clip.drawn_path() else {
        return DrawList::default();
    };
    let outlines: Vec<OutlineRef<'_>> = path
        .subpaths()
        .map(|subpath| OutlineRef {
            anchors: subpath.anchors,
            closed: true,
        })
        .collect();
    fill_of(&outlines)
}

/// One step of the clipped drawing: an object with the clip groups it is drawn inside.
pub(crate) struct ClipStep<'a> {
    pub(crate) object: std::borrow::Cow<'a, ObjectSnapshot>,
    pub(crate) chain: Vec<NodeId>,
}

/// The drawing sequence of `objects` under `plan`: each object with its chain, the hidden clips
/// left out, and the content of an entered clip group drawn twice: once whole at the context dim
/// outside its clip, then inside it at full strength (criterion 10, UX P11).
pub(crate) fn steps<'a>(objects: &'a [ObjectSnapshot], plan: &ClipPlan) -> Vec<ClipStep<'a>> {
    let mut out = Vec::with_capacity(objects.len());
    let mut index = 0;
    while index < objects.len() {
        let object = &objects[index];
        index += 1;
        if plan.hides(object.id()) {
            continue;
        }
        let chain = plan.chain(object.id());
        let Some(at) = chain.iter().position(|g| plan.entered.contains(g)) else {
            out.push(ClipStep {
                object: std::borrow::Cow::Borrowed(object),
                chain: chain.to_vec(),
            });
            continue;
        };
        // The run of objects inside the entered group: dimmed and unclipped by it first.
        let group = chain[at];
        let mut run = vec![object];
        while index < objects.len()
            && (plan.chain(objects[index].id()).contains(&group) || plan.hides(objects[index].id()))
        {
            if !plan.hides(objects[index].id()) {
                run.push(&objects[index]);
            }
            index += 1;
        }
        for member in &run {
            // Outside every entered clip group, not only the outermost: a nested entered clip
            // shows its hidden part dimmed too.
            let chain: Vec<NodeId> = plan
                .chain(member.id())
                .iter()
                .copied()
                .filter(|g| !plan.entered.contains(g))
                .collect();
            out.push(ClipStep {
                object: std::borrow::Cow::Owned(dimmed(member)),
                chain,
            });
        }
        for member in run {
            out.push(ClipStep {
                object: std::borrow::Cow::Borrowed(member),
                chain: plan.chain(member.id()).to_vec(),
            });
        }
    }
    out
}

/// `object` at the context dim: its fill and stroke, and a picture's opacity (criterion 10, UX
/// notes 3.2: the hidden part of a photo shows at 35 % too).
fn dimmed(object: &ObjectSnapshot) -> ObjectSnapshot {
    let mut shown =
        crate::context_dim::dim_outside(std::slice::from_ref(object), &|_| false).remove(0);
    if let ObjectSnapshot::Image(image) = &mut shown {
        let opacity = image.shown_opacity;
        image.shown_opacity =
            Opacity::new(opacity.get() * crate::context_dim::CONTEXT_DIM).unwrap_or(opacity);
    }
    shown
}

/// The clip spans open while drawing: each clip group with its clip triangles.
#[derive(Default)]
pub(crate) struct OpenSpans {
    open: Vec<(NodeId, std::ops::Range<usize>)>,
}

impl OpenSpans {
    /// Closes the spans `chain` does not continue and opens the ones it adds, before an object
    /// with that chain is drawn into `list`.
    pub(crate) fn enter(
        &mut self,
        list: &mut DrawList,
        chain: &[NodeId],
        plan: &ClipPlan,
        view: ViewTransform,
    ) {
        let keep = self
            .open
            .iter()
            .zip(chain)
            .take_while(|((open, _), wanted)| open == *wanted)
            .count();
        self.close_to(list, keep);
        for &group in &chain[keep..] {
            let fill = plan
                .clips
                .get(&group)
                .map(|clip| clip_fill(clip, view))
                .unwrap_or_default();
            #[allow(clippy::cast_possible_truncation)]
            let depth = (self.open.len() + 1) as u32;
            let range = list.mark_clip(Some(fill), depth, None);
            self.open.push((group, range));
        }
    }

    /// Closes every span above `keep`.
    pub(crate) fn close_to(&mut self, list: &mut DrawList, keep: usize) {
        while self.open.len() > keep {
            if let Some((_, range)) = self.open.pop() {
                #[allow(clippy::cast_possible_truncation)]
                let depth = (self.open.len() + 1) as u32;
                list.mark_clip(None, depth, Some(range));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, Length, Point, RectBounds};

    use super::*;

    fn rect(document: &Document, x: f64, size: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(size),
            height: Length::from_mm(size),
        })
    }

    fn view() -> ViewTransform {
        ViewTransform::identity()
    }

    #[test]
    fn a_clip_group_wraps_its_content_in_one_span_and_hides_its_clip() {
        // Criteria 6, 8.
        let document = Document::new(1);
        let (before, content, clip, after) = (
            rect(&document, -50.0, 10.0),
            rect(&document, 0.0, 100.0),
            rect(&document, 30.0, 40.0),
            rect(&document, 200.0, 10.0),
        );
        let group = document.set_clip(&[content, clip]).unwrap();
        let objects = document.read_objects().objects;
        let mut plan = ClipPlan::default();
        plan.add_group(group, document.object(clip).unwrap(), &[content]);
        let list = crate::artwork::build_artwork_clipped(
            &objects,
            &HashSet::new(),
            &|_| false,
            view(),
            &plan,
        );
        let marks = list.clip_marks();
        assert_eq!(marks.len(), 2, "one open and one close");
        assert!(marks[0].open && !marks[1].open);
        assert_eq!(
            marks[0].clip, marks[1].clip,
            "the close names the open's triangles"
        );
        assert_eq!((marks[0].depth, marks[1].depth), (1, 1));
        assert!(!marks[0].clip.is_empty(), "the clip's fill");
        assert!(
            marks[0].layers_before < marks[1].layers_before,
            "the content between"
        );
        let _ = (before, after);
        let unclipped = crate::artwork::build_artwork(&objects, view())
            .layers()
            .len();
        let own = crate::artwork::build_artwork(&[document.object(clip).unwrap()], view())
            .layers()
            .len();
        assert_eq!(
            list.layers().len(),
            unclipped - own + 1,
            "the clip leaf is not drawn; its fill is one never-painted layer"
        );
    }

    #[test]
    fn nested_clip_groups_open_two_depths() {
        // Criterion 15.
        let document = Document::new(1);
        let (content, circle, square) = (
            rect(&document, 0.0, 100.0),
            rect(&document, 30.0, 40.0),
            rect(&document, 40.0, 20.0),
        );
        let inner = document.set_clip(&[content, circle]).unwrap();
        let outer = document.set_clip(&[inner, square]).unwrap();
        let objects = document.read_objects().objects;
        let mut plan = ClipPlan::default();
        plan.add_group(outer, document.object(square).unwrap(), &[content, circle]);
        plan.add_group(inner, document.object(circle).unwrap(), &[content]);
        let list = crate::artwork::build_artwork_clipped(
            &objects,
            &HashSet::new(),
            &|_| false,
            view(),
            &plan,
        );
        let depths: Vec<(u32, bool)> = list
            .clip_marks()
            .iter()
            .map(|m| (m.depth, m.open))
            .collect();
        assert_eq!(depths, vec![(1, true), (2, true), (2, false), (1, false)]);
    }

    fn picture(document: &Document) -> NodeId {
        document
            .add_images(&[curvyo_document_core::NewImage {
                bytes: std::sync::Arc::from(&b"picture"[..]),
                placement: curvyo_document_core::Affine::new(100.0, 0.0, 0.0, 100.0, 0.0, 0.0),
                name: "p.png".to_owned(),
            }])
            .unwrap()[0]
    }

    #[test]
    fn the_hidden_part_of_a_picture_in_an_entered_clip_group_is_dimmed() {
        // Criterion 10, UX notes 3.2: drawn at 35 % outside the clip, whole inside.
        let document = Document::new(1);
        let (image, clip) = (picture(&document), rect(&document, 30.0, 40.0));
        let group = document.set_clip(&[image, clip]).unwrap();
        let objects = document.read_objects().objects;
        let mut plan = ClipPlan::default();
        plan.add_group(group, document.object(clip).unwrap(), &[image]);
        plan.enter(group);
        let drawn = steps(&objects, &plan);
        let opacity = |step: &ClipStep<'_>| match step.object.as_ref() {
            ObjectSnapshot::Image(image) => image.shown_opacity.get(),
            _ => panic!("a picture"),
        };
        assert!((opacity(&drawn[0]) - 0.35).abs() < 1e-9, "the dimmed copy");
        assert_eq!(drawn[0].chain, Vec::<NodeId>::new());
        assert!((opacity(&drawn[1]) - 1.0).abs() < 1e-9, "inside the clip");
        assert_eq!(drawn[1].chain, vec![group]);
    }

    #[test]
    fn a_nested_entered_clip_group_dims_its_hidden_part_unclipped() {
        // Criterion 10 with criterion 15: entered through the outer group, the inner group's
        // hidden part is drawn dimmed, not cut away by the inner clip.
        let document = Document::new(1);
        let (image, circle, square) = (
            picture(&document),
            rect(&document, 30.0, 40.0),
            rect(&document, 40.0, 20.0),
        );
        let inner = document.set_clip(&[image, circle]).unwrap();
        let outer = document.set_clip(&[inner, square]).unwrap();
        let objects = document.read_objects().objects;
        let mut plan = ClipPlan::default();
        plan.add_group(outer, document.object(square).unwrap(), &[image, circle]);
        plan.add_group(inner, document.object(circle).unwrap(), &[image]);
        plan.enter(outer);
        plan.enter(inner);
        let drawn = steps(&objects, &plan);
        let dimmed = drawn
            .iter()
            .find(|s| s.object.id() == image)
            .expect("the picture");
        assert_eq!(dimmed.chain, Vec::<NodeId>::new());
    }

    #[test]
    fn an_entered_clip_group_draws_its_content_twice() {
        // Criterion 10: dimmed outside, full inside.
        let document = Document::new(1);
        let (content, clip) = (rect(&document, 0.0, 100.0), rect(&document, 30.0, 40.0));
        let group = document.set_clip(&[content, clip]).unwrap();
        let objects = document.read_objects().objects;
        let mut plan = ClipPlan::default();
        plan.add_group(group, document.object(clip).unwrap(), &[content]);
        plan.enter(group);
        let drawn = steps(&objects, &plan);
        let ids: Vec<NodeId> = drawn.iter().map(|s| s.object.id()).collect();
        assert_eq!(ids, vec![content, content, clip]);
        assert!(drawn[0].chain.is_empty() && drawn[1].chain == vec![group]);
    }
}
