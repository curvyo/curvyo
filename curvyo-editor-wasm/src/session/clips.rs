//! The Set clip and Release clip commands of the session with their notices, and the clip groups
//! of a frame: the canvas plan, the hit mask and the cached visible boxes (`specs/0067-clipping`
//! slice 1, ADR 0109 §4, §5).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{ClipError, NodeId, ObjectSnapshot, Point, Style};
use curvyo_render_core::ClipPlan;
use curvyo_ui_core::{
    ClipAvailability, ClipMask, GroupVisible, LeafBox, NOT_A_CLIP_NOTICE, SetClipNote,
    VisibleMember, clip_availability,
};

use super::object_cache::{ClipGroupRead, DocumentRead};
use super::refusal::RefusalMarks;
use super::{Session, Tool};

/// What a Set clip or Release clip did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    /// Nothing: not available (another tool, a drag, too few objects, no clip group).
    Ignored,
    /// A clip group was made.
    Clipped,
    /// Clip groups were released.
    Released,
    /// Refused; nothing was changed.
    Refused,
}

/// The outcome of Set clip or Release clip, with the one-line notice of a refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipResult {
    /// What happened.
    pub kind: ClipKind,
    /// The refusal's sentence; empty otherwise (no success notice, customer rule of 2026-10-31).
    pub notice: String,
}

impl Default for ClipResult {
    fn default() -> Self {
        Self::of(ClipKind::Ignored)
    }
}

impl ClipResult {
    fn of(kind: ClipKind) -> Self {
        Self {
            kind,
            notice: String::new(),
        }
    }

    /// The code the host keys on: `"ignored"`, `"clipped"`, `"released"` or `"refused"`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self.kind {
            ClipKind::Ignored => "ignored",
            ClipKind::Clipped => "clipped",
            ClipKind::Released => "released",
            ClipKind::Refused => "refused",
        }
    }
}

/// The visible boxes of every clip group of one document read (ADR 0109 §5): refreshed with each
/// new read, each entry reused while its outlines stay put or only translate.
#[derive(Debug, Default)]
pub(super) struct ClipBoxCache {
    /// The read the entries belong to.
    read: Option<Arc<[ObjectSnapshot]>>,
    groups: HashMap<NodeId, Arc<GroupVisible>>,
}

/// The inputs of the clip group at `index` of `clips`: each member with its chain from its
/// innermost clip group up to this one, and whether it is a nested group's clip.
fn group_inputs(
    clips: &[ClipGroupRead],
    index: usize,
    by_id: &HashMap<NodeId, &ObjectSnapshot>,
) -> Option<GroupVisible> {
    let group = &clips[index];
    let clip = group.clip.clone()?;
    // Clip groups are read outermost first, so those after `index` that hold a member are nested
    // in this one.
    let outer: HashSet<NodeId> = group.members.iter().copied().collect();
    let nested: Vec<(HashSet<NodeId>, Option<&ObjectSnapshot>)> = clips[index + 1..]
        .iter()
        .filter(|inner| inner_of(&outer, inner))
        .map(|inner| (inner.members.iter().copied().collect(), inner.clip.as_ref()))
        .collect();
    let nested_clips: HashSet<NodeId> = nested
        .iter()
        .filter_map(|(_, clip)| clip.map(ObjectSnapshot::id))
        .collect();
    let members = group
        .members
        .iter()
        .filter_map(|id| by_id.get(id))
        .map(|&leaf| {
            let mut chain: Vec<ObjectSnapshot> = nested
                .iter()
                .rev()
                .filter(|(members, _)| members.contains(&leaf.id()))
                .filter_map(|(_, clip)| clip.cloned())
                .collect();
            chain.push(clip.clone());
            VisibleMember {
                leaf: leaf.clone(),
                chain,
                is_clip: nested_clips.contains(&leaf.id()),
            }
        })
        .collect();
    Some(GroupVisible::new(clip, members))
}

/// Whether `inner` lies inside the clip group of the members `outer`: its clip or one of its
/// members is one of them.
fn inner_of(outer: &HashSet<NodeId>, inner: &ClipGroupRead) -> bool {
    inner
        .clip
        .as_ref()
        .map(ObjectSnapshot::id)
        .into_iter()
        .chain(inner.members.iter().copied())
        .any(|leaf| outer.contains(&leaf))
}

/// `outlines` (each with whether it is closed) as one unstyled path with the id `id`; `None` when
/// there is none.
pub(super) fn pieces_path(id: NodeId, outlines: Vec<(Vec<Point>, bool)>) -> Option<ObjectSnapshot> {
    curvyo_ui_core::pieces_path(id, Style::default(), outlines)
}

/// The groups entered at `context` and above it.
fn entered(session: &Session, context: Option<NodeId>) -> HashSet<NodeId> {
    context
        .map(|group| {
            let mut all = session.document.ancestor_groups(group);
            all.push(group);
            all.into_iter().collect()
        })
        .unwrap_or_default()
}

impl Session {
    /// The hit mask of the clip groups that are not entered at `context` (criterion 9).
    pub(super) fn clip_mask(&self, read: &DocumentRead, context: Option<NodeId>) -> Arc<ClipMask> {
        if read.clips.is_empty() {
            return Arc::default();
        }
        let entered = entered(self, context);
        let boxes = self.clip_boxes(read);
        let mut mask = ClipMask::default();
        for group in read.clips.iter().filter(|g| !entered.contains(&g.group)) {
            if let (Some(clip), Some(visible)) = (&group.clip, boxes.get(&group.group)) {
                mask.add_group(clip, &group.members, visible);
            }
        }
        Arc::new(mask)
    }

    /// The visible boxes of every clip group of `read`, from the cache when it holds this read;
    /// else rebuilt, each entry reused from the last read where it can (ADR 0109 §5).
    pub(super) fn clip_boxes(&self, read: &DocumentRead) -> HashMap<NodeId, Arc<GroupVisible>> {
        let mut cache = self.clip_boxes.borrow_mut();
        if cache
            .read
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, &read.leaves))
        {
            return cache.groups.clone();
        }
        let by_id: HashMap<NodeId, &ObjectSnapshot> =
            read.leaves.iter().map(|leaf| (leaf.id(), leaf)).collect();
        let mut groups = HashMap::with_capacity(read.clips.len());
        for (index, group) in read.clips.iter().enumerate() {
            let Some(next) = group_inputs(&read.clips, index, &by_id) else {
                continue;
            };
            let visible = match cache.groups.get(&group.group) {
                Some(old) => GroupVisible::reuse(old, next),
                None => Arc::new(next),
            };
            groups.insert(group.group, visible);
        }
        cache.read = Some(Arc::clone(&read.leaves));
        cache.groups = groups;
        cache.groups.clone()
    }

    /// The canvas plan of the clip groups and the clips drawn as marking-style lines: those of the
    /// entered clip groups (criterion 10). Each clip is taken from `live` (the objects this frame
    /// draws, a drag's live geometry substituted) when it is there, so the visible region follows
    /// a move, rotate or node drag every frame (criteria 9, 10, ux-notes 3.2, 3.3); else as read.
    pub(super) fn clip_plan(&self, live: &[ObjectSnapshot]) -> (ClipPlan, Vec<NodeId>) {
        let read = self.document_read();
        let mut plan = ClipPlan::default();
        if read.clips.is_empty() {
            return (plan, Vec::new());
        }
        let mut entered = entered(self, self.context_group());
        // The Node tool on a whole selected clip group shows the entered look, so a node outside
        // the clip is never an invisible target (UX notes 3.3, P13).
        if self.tool == Tool::Node {
            let selected: HashSet<NodeId> = self.selection.ids().iter().copied().collect();
            entered.extend(
                read.clips
                    .iter()
                    .filter(|g| {
                        !g.members.is_empty() && g.members.iter().all(|m| selected.contains(m))
                    })
                    .map(|g| g.group),
            );
        }
        let clip_ids: HashSet<NodeId> = read
            .clips
            .iter()
            .filter_map(|g| g.clip.as_ref().map(ObjectSnapshot::id))
            .collect();
        let drawn: HashMap<NodeId, &ObjectSnapshot> = live
            .iter()
            .filter(|object| clip_ids.contains(&object.id()))
            .map(|object| (object.id(), object))
            .collect();
        let mut marked = Vec::new();
        for group in read.clips.iter() {
            let Some(clip) = &group.clip else {
                continue;
            };
            let clip = drawn.get(&clip.id()).map_or(clip, |&live| live);
            plan.add_group(group.group, clip.clone(), &group.members);
            if entered.contains(&group.group) {
                plan.enter(group.group);
                marked.push(clip.id());
            }
        }
        (plan, marked)
    }

    /// `objects` with each vector leaf of a clip group that is not entered replaced by its clipped
    /// geometry in its own style, so the stroke is drawn around the cut shape and not cut off
    /// (criterion 8, ADR 0109 §4); a leaf with nothing showing is left out. Such a leaf leaves
    /// its clip spans in `plan`; pictures, gradients and entered groups keep the stencil. Read
    /// from the cached visible pieces, no kernel per frame.
    pub(super) fn clipped_geometry<'o>(
        &self,
        objects: &'o [ObjectSnapshot],
        plan: &mut ClipPlan,
    ) -> std::borrow::Cow<'o, [ObjectSnapshot]> {
        if plan.is_empty() {
            return std::borrow::Cow::Borrowed(objects);
        }
        let units = self.units();
        let mask = units.clip_mask();
        let mut replaced: Vec<(usize, Option<ObjectSnapshot>)> = Vec::new();
        for (at, object) in objects.iter().enumerate() {
            let id = object.id();
            if !mask.is_masked(id)
                || mask.is_clip(id)
                || !curvyo_ui_core::clip_follows_geometry(object)
            {
                continue;
            }
            let Some(outlines) = mask.shown_outlines(object) else {
                continue;
            };
            if plan.unclip(id) {
                replaced.push((
                    at,
                    curvyo_ui_core::pieces_path(id, object.style().clone(), outlines),
                ));
            }
        }
        if replaced.is_empty() {
            return std::borrow::Cow::Borrowed(objects);
        }
        let mut shown = objects.to_vec();
        let mut gone = Vec::new();
        for (at, path) in replaced {
            match path {
                Some(path) => shown[at] = path,
                None => gone.push(at),
            }
        }
        for at in gone.into_iter().rev() {
            shown.remove(at);
        }
        std::borrow::Cow::Owned(shown)
    }

    /// The corners `object` adds to a box drawn on the canvas (hover, member boxes): the box of
    /// its visible part inside a clip group that is not entered (criterion 9, K9; a live drag's
    /// leaf by the affine fit of [`GroupVisible::leaf_box`]), nothing when none of it shows, else
    /// its own oriented box.
    pub(super) fn shown_corners(
        &self,
        mask: &ClipMask,
        object: &ObjectSnapshot,
    ) -> Option<[Point; 4]> {
        if !mask.is_masked(object.id()) {
            return self
                .cached_oriented_bounds(object)
                .map(|bounds| bounds.document_corners());
        }
        match mask.counted_box(object, |o| Some(curvyo_ui_core::object_outline_bounds(o))) {
            Some(LeafBox::Box(min, max)) => {
                Some([min, Point::new(max.x, min.y), max, Point::new(min.x, max.y)])
            }
            _ => None,
        }
    }

    /// `old`, the committed objects a drag leaves its ghost of, as the ghost draws them: a leaf of
    /// a clip group that is not entered as the outlines of its visible part, a clip left out
    /// (criterion 9, UX notes 3.1). Read from the cached visible boxes, no kernel per frame.
    pub(super) fn ghost_shown(&self, old: Vec<ObjectSnapshot>) -> Vec<ObjectSnapshot> {
        let units = self.units();
        let mask = units.clip_mask();
        if mask.is_empty() {
            return old;
        }
        let mut shown = Vec::with_capacity(old.len());
        for object in old {
            match mask.visible_outlines(&object) {
                None => shown.push(object),
                Some(outlines) => shown.extend(pieces_path(object.id(), outlines)),
            }
        }
        shown
    }

    /// The chain of clip leaves of `leaf` as laid out, the nearest first (ADR 0109 §3).
    pub(super) fn clip_chain_of(&self, leaf: NodeId) -> Vec<ObjectSnapshot> {
        let read = self.document_read();
        if read.clips.is_empty() {
            return Vec::new();
        }
        read.clips
            .iter()
            .rev()
            .filter(|group| group.members.contains(&leaf))
            .filter_map(|group| group.clip.clone())
            .collect()
    }

    /// The clip area of `leaf` mapped by `map` (document mm to page mm), `None` when it is not
    /// clipped: what the laser job cuts it by (ADR 0109 §7, criteria 18, 3d).
    pub(super) fn clip_area_mapped(
        &self,
        leaf: NodeId,
        map: curvyo_document_core::Affine,
    ) -> Option<curvyo_geometry_core::ClipArea> {
        let chain = self.clip_chain_of(leaf);
        if chain.is_empty() {
            return None;
        }
        let mapped: Vec<Vec<Vec<curvyo_geometry_core::OutlineTriple>>> = chain
            .iter()
            .map(|clip| {
                curvyo_ui_core::clip_outlines(clip)
                    .into_iter()
                    .map(|outline| {
                        outline
                            .into_iter()
                            .map(|(p, a, b)| {
                                (map.apply_point(p), map.apply_vector(a), map.apply_vector(b))
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        let operands: Vec<Vec<curvyo_geometry_core::Outline<'_>>> = mapped
            .iter()
            .map(|clip| {
                clip.iter()
                    .map(|o| curvyo_geometry_core::Outline::new(o, true))
                    .collect()
            })
            .collect();
        let refs: Vec<&[curvyo_geometry_core::Outline<'_>]> =
            operands.iter().map(Vec::as_slice).collect();
        Some(
            curvyo_geometry_core::ClipArea::of_chain(&refs, curvyo_geometry_core::CLIP_TOLERANCE)
                .unwrap_or_default(),
        )
    }

    /// The clip area of `leaf` in document mm (tests and the drawing page).
    #[cfg(test)]
    pub(super) fn clip_area_for(&self, leaf: NodeId) -> Option<curvyo_geometry_core::ClipArea> {
        self.clip_area_mapped(leaf, curvyo_document_core::Affine::IDENTITY)
    }

    /// For each entered level, outermost first, whether it is a clip group: the crumb word of
    /// "Open groups" is "Clip group" there (UX notes 3.2).
    #[must_use]
    pub fn context_clip_levels(&self) -> Vec<bool> {
        self.context_chain()
            .into_iter()
            .map(|group| self.document.is_clip_group(group))
            .collect()
    }

    /// The panel's subject line of a selection of clip groups only (UX notes 2.8, P9): "Clip
    /// group" or "2 clip groups"; `None` for any other selection.
    pub(super) fn clip_group_subject(&self) -> Option<String> {
        let selected = self.units().selected(self.selection.ids());
        let all_clips = !selected.is_empty()
            && selected
                .iter()
                .all(|unit| unit.is_group && self.document.is_clip_group(unit.id));
        all_clips.then(|| match selected.len() {
            1 => "Clip group".to_owned(),
            count => format!("{count} clip groups"),
        })
    }

    /// Whether the document holds a clip group (UX notes 5.1).
    #[must_use]
    pub fn document_has_clip_groups(&self) -> bool {
        !self.document_read().clips.is_empty()
    }

    /// What the Clip group of the Select bar shows (criterion 1, UX notes 2.3): both dimmed
    /// outside the Select tool.
    #[must_use]
    pub fn clip_availability(&self) -> ClipAvailability {
        if self.tool != Tool::Select {
            return ClipAvailability {
                set_clip: false,
                release_clip: false,
                note: SetClipNote::SelectTwo,
                holds_clip_group: false,
            };
        }
        clip_availability(&self.document, &self.units(), &self.selection)
    }

    /// Whether a text on top has no glyph outlines in this session (a missing face or no area,
    /// criterion 3c): the document's check passes, the layout says otherwise.
    fn text_clip_without_outline(&self, clip: NodeId) -> bool {
        self.document_read().leaves.iter().any(|leaf| {
            leaf.id() == clip
                && matches!(leaf, ObjectSnapshot::Text(text)
                    if text.outline.as_ref().is_none_or(|o| o.glyphs.subpaths().next().is_none()))
        })
    }

    /// Makes the topmost selected object the clip of the others in one commit labelled
    /// `set_clip` and selects the clip group (criteria 1 to 4). A refusal outlines the offenders
    /// in red and says why; nothing is written.
    pub fn set_clip_selection(&mut self) -> ClipResult {
        self.recording(|this| {
            if !this.rail_command_ready() || !this.clip_availability().set_clip {
                return ClipResult::default();
            }
            this.flush_select_bar_preview();
            this.end_colour_pick();
            let ids: Vec<NodeId> = this
                .units()
                .selected(this.selection.ids())
                .iter()
                .map(|unit| unit.id)
                .collect();
            let checked = this.document.set_clip_check(&ids).and_then(|clip| {
                if this.text_clip_without_outline(clip) {
                    Err(ClipError::NotAClip(clip))
                } else {
                    Ok(clip)
                }
            });
            let result = checked.and_then(|_| this.document.set_clip(&ids));
            match result {
                Ok(group) => {
                    this.command_refusal = None;
                    this.node.clear_selection();
                    let leaves = this.document.leaves_of(group);
                    this.selection.set(&leaves);
                    this.hovered_object = None;
                    ClipResult::of(ClipKind::Clipped)
                }
                Err(error) => {
                    let (offenders, notice) = match error {
                        ClipError::NotAClip(top) => {
                            (this.document.leaves_of(top), NOT_A_CLIP_NOTICE)
                        }
                        _ => return ClipResult::default(),
                    };
                    this.command_refusal = Some(RefusalMarks::new(offenders, &this.selection));
                    ClipResult {
                        kind: ClipKind::Refused,
                        notice: notice.to_owned(),
                    }
                }
            }
        })
    }

    /// Releases every selected clip group into its content and its clip in one commit labelled
    /// `release_clip`; they are selected with the other selected objects (criterion 5).
    pub fn release_clip_selection(&mut self) -> ClipResult {
        self.recording(|this| {
            if !this.rail_command_ready() || !this.clip_availability().release_clip {
                return ClipResult::default();
            }
            this.flush_select_bar_preview();
            this.end_colour_pick();
            let selected = this.units().selected(this.selection.ids());
            let (groups, others): (Vec<_>, Vec<_>) = selected
                .iter()
                .partition(|unit| unit.is_group && this.document.is_clip_group(unit.id));
            let groups: Vec<NodeId> = groups.iter().map(|unit| unit.id).collect();
            let Ok(released) = this.document.release_clip(&groups) else {
                return ClipResult::default();
            };
            this.command_refusal = None;
            this.node.clear_selection();
            let mut now: Vec<NodeId> = others
                .iter()
                .flat_map(|unit| unit.leaves.iter().copied())
                .collect();
            for child in &released {
                now.extend(this.document.leaves_of(*child));
            }
            this.selection.set(&now);
            this.hovered_object = None;
            ClipResult::of(ClipKind::Released)
        })
    }
}

#[cfg(test)]
#[path = "clips_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "clips_view_tests.rs"]
mod view_tests;
