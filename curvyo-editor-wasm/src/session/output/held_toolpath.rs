//! A family page's Toolpath view drawn once per job and view scale and held between frames, so a
//! still, panned or playing frame copies parts of it instead of drawing every move (lead decision
//! 2026-11-30).

use std::any::Any;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use curvyo_document_core::{NodeId, Point, ViewTransform};
use curvyo_render_core::{
    DrawList, ToolpathHead, ToolpathLook, ToolpathSegment, build_toolpath, toolpath_segments,
};

use super::super::Session;

/// Which of a layer's moves a frame draws, by the head (the first move not done in full).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Shows {
    /// The whole layer, wherever the head is (rings, arrowheads, the tool band).
    Whole,
    /// The moves before the head, all of them without one.
    Before,
    /// The moves after the head, none without one (the pale look).
    After,
}

/// One drawn layer of the view with where each move's vertices end in it.
#[derive(Debug)]
pub(in crate::session) struct HeldLayer {
    list: DrawList,
    /// Per drawn move, ascending: its index in the job and where its vertices end.
    ends: Vec<(usize, usize)>,
    shows: Shows,
}

impl HeldLayer {
    /// A layer drawn whole on every frame.
    pub(in crate::session) fn whole(list: DrawList) -> Self {
        Self {
            list,
            ends: Vec::new(),
            shows: Shows::Whole,
        }
    }

    /// `segments` drawn in `view` at full weight (before the head) or `faded` (after it).
    pub(in crate::session) fn segments(
        segments: &[ToolpathSegment],
        view: ViewTransform,
        faded: bool,
    ) -> Self {
        let (list, ends) = toolpath_segments(segments, view, faded);
        let ends = segments.iter().map(|s| s.index).zip(ends).collect();
        Self {
            list,
            ends,
            shows: if faded { Shows::After } else { Shows::Before },
        }
    }

    /// `list` with its moves' `ends` (job index, vertex end; ascending), shown as `shows`.
    pub(in crate::session) const fn cut(
        list: DrawList,
        ends: Vec<(usize, usize)>,
        shows: Shows,
    ) -> Self {
        Self { list, ends, shows }
    }

    /// Where the vertices of the moves before `index` end.
    fn end_before(&self, index: usize) -> usize {
        let k = self.ends.partition_point(|&(i, _)| i < index);
        k.checked_sub(1).map_or(0, |k| self.ends[k].1)
    }

    /// The vertex range a frame with the head at `head` draws.
    fn range(&self, head: Option<usize>) -> std::ops::Range<usize> {
        let all = self.list.triangles.len();
        match (self.shows, head) {
            (Shows::Whole, _) | (Shows::Before, None) => 0..all,
            (Shows::After, None) => 0..0,
            (Shows::Before, Some(h)) => 0..self.end_before(h),
            (Shows::After, Some(h)) => self.end_before(h.saturating_add(1))..all,
        }
    }
}

/// What a held view was drawn for: the page, the job (by identity), the view's scale, whether
/// it holds the pale look, and the family's own bits (origin, device px, run order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) struct HeldKey {
    page: NodeId,
    job: usize,
    scale: u64,
    faded: bool,
    own: u64,
}

impl HeldKey {
    /// The key of `job` on `page` in `view`, `faded` when a head is shown, with `own` bits
    /// hashed.
    pub(in crate::session) fn new<T: ?Sized>(
        page: NodeId,
        job: &Arc<T>,
        view: ViewTransform,
        faded: bool,
        own: impl Hash,
    ) -> Self {
        let mut hasher = DefaultHasher::new();
        own.hash(&mut hasher);
        Self {
            page,
            job: Arc::as_ptr(job).cast::<()>() as usize,
            scale: view.scale().to_bits(),
            faded,
            own: hasher.finish(),
        }
    }
}

/// The bits of a point, for a key.
pub(in crate::session) const fn point_bits(p: Point) -> (u64, u64) {
    (p.x.to_bits(), p.y.to_bits())
}

/// A family page's Toolpath view as held: its layers in drawing order, the moves it drew (for
/// the head's own move) and the run rings' digits.
#[derive(Debug)]
pub(in crate::session) struct HeldToolpath {
    key: HeldKey,
    /// The job it was drawn from, kept alive so its address in the key stays its own.
    _job: Arc<dyn Any + Send + Sync>,
    layers: Vec<HeldLayer>,
    /// The drawn moves, ascending by index.
    segments: Vec<ToolpathSegment>,
    /// Each run ring and its row's digit.
    pub(in crate::session) labels: Vec<(Point, u32)>,
}

/// What a family's builder hands over: the layers, the drawn moves and the ring labels.
pub(in crate::session) type HeldParts = (Vec<HeldLayer>, Vec<ToolpathSegment>, Vec<(Point, u32)>);

impl HeldToolpath {
    /// Appends the layers to `list` as a frame with the head at `head` draws them.
    pub(in crate::session) fn append_to(&self, head: Option<usize>, list: &mut DrawList) {
        let total: usize = self.layers.iter().map(|l| l.range(head).len()).sum();
        list.triangles.reserve(total);
        for layer in &self.layers {
            list.triangles
                .extend_from_slice(&layer.list.triangles[layer.range(head)]);
        }
    }

    /// The head's own move, done up to the head and pale after it, and the head's ring.
    pub(in crate::session) fn head_piece(
        &self,
        head: ToolpathHead,
        view: ViewTransform,
    ) -> DrawList {
        let k = self.segments.partition_point(|s| s.index < head.index);
        let look = ToolpathLook {
            segments: self
                .segments
                .get(k)
                .filter(|s| s.index == head.index)
                .copied()
                .into_iter()
                .collect(),
            ..ToolpathLook::default()
        };
        build_toolpath(&look, Some(head), view)
    }
}

impl Session {
    /// The held Toolpath view for `key`, drawn by `build` when the held one was drawn for
    /// another job, view scale or look.
    pub(in crate::session) fn held_toolpath<J: Any + Send + Sync>(
        &self,
        key: HeldKey,
        job: &Arc<J>,
        build: impl FnOnce() -> HeldParts,
    ) -> Arc<HeldToolpath> {
        let cell = &self.output.held_toolpath;
        if let Some(kept) = cell.borrow().as_ref()
            && kept.key == key
        {
            return Arc::clone(kept);
        }
        let (layers, segments, labels) = build();
        let job: Arc<dyn Any + Send + Sync> = Arc::clone(job) as _;
        let kept = Arc::new(HeldToolpath {
            key,
            _job: job,
            layers,
            segments,
            labels,
        });
        *cell.borrow_mut() = Some(Arc::clone(&kept));
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_render_core::{RgbaColor, ToolpathStroke, Vertex};

    fn layer(shows: Shows) -> HeldLayer {
        let v = Vertex {
            position: Point::new(0.0, 0.0),
            color: RgbaColor::opaque(0, 0, 0),
        };
        HeldLayer::cut(
            {
                let mut list = DrawList::default();
                list.triangles = vec![v; 30];
                list
            },
            vec![(2, 6), (5, 18), (9, 30)],
            shows,
        )
    }

    #[test]
    fn a_frame_cuts_each_layer_at_the_head_and_draws_the_whole_layers_whole() {
        assert_eq!(layer(Shows::Before).range(None), 0..30);
        assert_eq!(layer(Shows::After).range(None), 0..0);
        assert_eq!(layer(Shows::Whole).range(Some(3)), 0..30);
        // The head on move 5: moves 2 before it, move 9 after it; move 5 is the frame's own.
        assert_eq!(layer(Shows::Before).range(Some(5)), 0..6);
        assert_eq!(layer(Shows::After).range(Some(5)), 18..30);
        // The head on a move not drawn: nothing of it is left out.
        assert_eq!(layer(Shows::Before).range(Some(4)), 0..6);
        assert_eq!(layer(Shows::After).range(Some(4)), 6..30);
        assert_eq!(layer(Shows::Before).range(Some(0)), 0..0);
    }

    #[test]
    fn segments_keep_their_job_index_with_their_end() {
        let s = |index, x: f64| ToolpathSegment {
            index,
            from: Point::new(x, 0.0),
            to: Point::new(x + 10.0, 0.0),
            stroke: ToolpathStroke::Cut,
            line: 0,
            spacing_mm: 0.0,
        };
        let view = ViewTransform::new(1.0, Point::new(0.0, 0.0));
        let kept = HeldLayer::segments(&[s(3, 0.0), s(7, 10.0)], view, false);
        assert_eq!(kept.ends, vec![(3, 6), (7, 12)]);
        assert_eq!(kept.range(Some(7)), 0..6);
    }
}
