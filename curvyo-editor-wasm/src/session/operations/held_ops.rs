//! A family page's running operations drawn once and held between frames, each list with where
//! its items lie in it, so a live edit patches ranges of it instead of drawing it again (lead
//! decision 2026-11-29).

use std::ops::Range;
use std::sync::Arc;

use curvyo_document_core::{NodeId, Vec2};
use curvyo_render_core::{DrawList, Vertex};

use super::family_effects::PlacedEffect;
use super::held_overlay::{Patch, Patches};

/// What draws one edited item's layers afresh, in the list's layer order.
pub(in crate::session) type ItemLayers<'a, E> = dyn Fn(&PlacedEffect<E>) -> Vec<Vec<Vertex>> + 'a;

/// What an operation's list was drawn for: the operation, its look (a family's own bits, such as
/// a kind), the px size and the page origin's bits.
pub(in crate::session) type OpKey = (NodeId, u64, u64, u64, u64);

/// Where one item's effect lies in an operation's list: the effect and its layers' vertex
/// ranges.
#[derive(Debug)]
pub(in crate::session) struct ItemSpan<E> {
    /// The effect drawn.
    pub(in crate::session) effect: Arc<E>,
    /// Its vertex ranges in the list, one per layer.
    pub(in crate::session) ranges: Vec<Range<usize>>,
}

/// One running operation's drawn list, what it was drawn for and where each item lies in it.
#[derive(Debug)]
pub(in crate::session) struct HeldOp<E> {
    key: OpKey,
    list: Arc<DrawList>,
    spans: Arc<[ItemSpan<E>]>,
}

impl<E> HeldOp<E> {
    /// The list `list` drawn for `key` with its items at `spans`.
    pub(in crate::session) fn new(key: OpKey, list: DrawList, spans: Vec<ItemSpan<E>>) -> Self {
        Self {
            key,
            list: Arc::new(list),
            spans: spans.into(),
        }
    }

    /// The drawn list.
    pub(in crate::session) fn list(&self) -> Arc<DrawList> {
        Arc::clone(&self.list)
    }

    /// The ranges of the list a frame of `placed` patches, in list order, when it draws the same
    /// items in the same order: a moved one's ranges carried by its shift, and with `item` an
    /// edited one's ranges replaced by its layers drawn afresh; else `None`.
    fn patches(
        &self,
        placed: &[&PlacedEffect<E>],
        item: Option<&ItemLayers<'_, E>>,
    ) -> Option<Vec<(Range<usize>, Patch)>> {
        if self.spans.len() != placed.len() {
            return None;
        }
        let mut patches = Vec::new();
        for (span, p) in self.spans.iter().zip(placed) {
            if Arc::ptr_eq(&span.effect, &p.effect) {
                if p.shift != Vec2::ZERO {
                    patches.extend(
                        span.ranges
                            .iter()
                            .map(|r| (r.clone(), Patch::Move(p.shift))),
                    );
                }
                continue;
            }
            let layers = item?(p);
            patches.extend(
                span.ranges
                    .iter()
                    .zip(layers)
                    .map(|(r, layer)| (r.clone(), Patch::Splice(layer))),
            );
        }
        patches.sort_by_key(|(r, _)| r.start);
        Some(patches)
    }
}

/// The lists a frame draws of a family page's running operations, kept from the last held look
/// where they draw the same items, and the ranges of them a live edit patches.
#[derive(Debug)]
pub(in crate::session) struct OpLists<'a, E> {
    held: &'a [HeldOp<E>],
    live: bool,
    lists: Vec<HeldOp<E>>,
    patches: Patches,
}

impl<'a, E> OpLists<'a, E> {
    /// No lists yet, keeping those of `held` that still hold; a `live` frame (one that is not
    /// held) also keeps a list with edited items, patching them in.
    pub(in crate::session) const fn keeping(held: &'a [HeldOp<E>], live: bool) -> Self {
        Self {
            held,
            live,
            lists: Vec::new(),
            patches: Vec::new(),
        }
    }

    /// Adds the list of the operation `key` with `placed` effects: the held one when it drew the
    /// same items for the same key, its moved items' ranges carried and on a live frame its edited
    /// items' ranges replaced by `item`'s layers; else `draw`'s.
    pub(in crate::session) fn push(
        &mut self,
        key: OpKey,
        placed: &[&PlacedEffect<E>],
        item: &ItemLayers<'_, E>,
        draw: impl FnOnce() -> HeldOp<E>,
    ) {
        let item = self.live.then_some(item);
        let kept = self
            .held
            .iter()
            .filter(|d| d.key == key)
            .find_map(|d| Some((d, d.patches(placed, item)?)));
        let op = if let Some((d, by)) = kept {
            let at = self.lists.len();
            self.patches
                .extend(by.into_iter().map(|(r, patch)| (at, r, patch)));
            HeldOp {
                key,
                list: Arc::clone(&d.list),
                spans: Arc::clone(&d.spans),
            }
        } else {
            draw()
        };
        self.lists.push(op);
    }

    /// Adds `op`, drawn afresh this frame: a list that follows every item of its operation, such
    /// as the plotter's weeding (`0159` criterion 107), is never kept.
    pub(in crate::session) fn push_drawn(&mut self, op: HeldOp<E>) {
        self.lists.push(op);
    }

    /// The lists in drawing order and the ranges patched.
    pub(in crate::session) fn finish(self) -> (Vec<HeldOp<E>>, Patches) {
        (self.lists, self.patches)
    }
}

/// A held look's lists per running operation, of the family page it was drawn for.
#[derive(Debug, Default)]
pub(in crate::session) enum FamilyOps {
    /// None held (an embroidery page, or nothing drawn yet).
    #[default]
    None,
    /// A plotter page's lists per operation.
    Plotter(Vec<HeldOp<Vec<curvyo_cutter_core::ItemPath>>>),
    /// A CNC page's lists per Profile.
    Cnc(Vec<HeldOp<super::super::cnc::effect::CutEffect>>),
}

impl FamilyOps {
    /// The lists as drawing order, by reference.
    pub(in crate::session) fn lists(&self) -> Vec<Arc<DrawList>> {
        match self {
            Self::None => Vec::new(),
            Self::Plotter(ops) => ops.iter().map(HeldOp::list).collect(),
            Self::Cnc(ops) => ops.iter().map(HeldOp::list).collect(),
        }
    }

    /// The plotter lists held, none on another page.
    pub(in crate::session) fn plotter(&self) -> &[HeldOp<Vec<curvyo_cutter_core::ItemPath>>] {
        match self {
            Self::Plotter(ops) => ops,
            _ => &[],
        }
    }

    /// The CNC lists held, none on another page.
    pub(in crate::session) fn cnc(&self) -> &[HeldOp<super::super::cnc::effect::CutEffect>] {
        match self {
            Self::Cnc(ops) => ops,
            _ => &[],
        }
    }
}
