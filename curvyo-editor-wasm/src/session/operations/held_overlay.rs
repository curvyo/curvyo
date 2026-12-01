//! What a frame draws over its looked artwork: a family page's held effect lists, appended by
//! reference with a live edit's ranges patched, then the rest of the overlay.

use std::ops::Range;
use std::sync::Arc;

use curvyo_document_core::Vec2;
use curvyo_render_core::{DrawList, Vertex};

/// What a live edit does to a range of a held list.
#[derive(Debug)]
pub(in crate::session) enum Patch {
    /// A move drag carries it by this far.
    Move(Vec2),
    /// An edited item's layer drawn afresh takes its place.
    Splice(Vec<Vertex>),
}

/// Per held list, the vertex ranges of it a live edit patches, in list order per list.
pub(in crate::session) type Patches = Vec<(usize, Range<usize>, Patch)>;

/// A family page's effects as a frame draws them: the held lists, by reference, with the ranges
/// a live edit patches replaced as they are appended.
#[derive(Debug)]
pub(in crate::session) struct HeldEffects {
    /// The held lists in drawing order.
    pub(in crate::session) lists: Vec<Arc<DrawList>>,
    /// The ranges of them a live edit patches.
    pub(in crate::session) patches: Patches,
}

/// What a frame draws over its looked artwork: a family page's held effects, then its own list.
#[derive(Debug)]
pub(in crate::session) struct LookedOverlay {
    /// The held effects, `None` on a laser page.
    pub(in crate::session) effects: Option<HeldEffects>,
    /// The rest: the chips, a laser page's hatch and chips, or a Toolpath view.
    pub(in crate::session) rest: DrawList,
}

impl LookedOverlay {
    /// An overlay of `rest` only.
    pub(in crate::session) const fn own(rest: DrawList) -> Self {
        Self {
            effects: None,
            rest,
        }
    }

    /// Appends the overlay to `list`, the held effects copied once with no list in between.
    pub(in crate::session) fn append_to(self, list: &mut DrawList) {
        if let Some(effects) = &self.effects {
            let total: usize = effects.lists.iter().map(|l| l.triangles.len()).sum();
            // The decorations that follow add little: room for them keeps the list from moving.
            list.triangles
                .reserve(total + self.rest.triangles.len() + DECORATION_ROOM);
            let mut patches = effects.patches.iter().peekable();
            for (at, held) in effects.lists.iter().enumerate() {
                // Overlay triangles only, so appending them as such keeps the layers.
                debug_assert!(held.layers().is_empty() && held.images.is_empty());
                let mut from = 0;
                while let Some((_, range, patch)) = patches.next_if(|(on, _, _)| *on == at) {
                    list.triangles
                        .extend_from_slice(&held.triangles[from..range.start]);
                    match patch {
                        Patch::Move(by) => {
                            list.triangles
                                .extend(held.triangles[range.clone()].iter().map(|v| Vertex {
                                    position: v.position.translated(*by),
                                    color: v.color,
                                }));
                        }
                        Patch::Splice(vertices) => list.triangles.extend_from_slice(vertices),
                    }
                    from = range.end;
                }
                list.triangles.extend_from_slice(&held.triangles[from..]);
            }
        }
        list.extend(self.rest);
    }

    /// The overlay as one list.
    #[cfg(test)]
    pub(in crate::session) fn into_list(self) -> DrawList {
        let mut list = DrawList::default();
        self.append_to(&mut list);
        list
    }
}

/// Vertices reserved past a held overlay for the decorations a frame draws after it.
const DECORATION_ROOM: usize = 1 << 16;
