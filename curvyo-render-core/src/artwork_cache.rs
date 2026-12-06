//! The tessellations of plain objects kept between artwork builds: a frame that draws an
//! object unchanged since the frame before copies its layers instead of tessellating it again
//! (`docs/guides/editor-performance.md`, "Pointer latency").

use std::collections::{HashMap, HashSet};

use curvyo_document_core::{NodeId, ObjectSnapshot, PathSnapshot, Style, ViewTransform};

use crate::glyphs::DrawList;
use crate::gradient_fill::placed_gradient;

/// One object as it was tessellated, and its layers.
#[derive(Debug)]
struct Kept {
    object: ObjectSnapshot,
    layers: DrawList,
    /// The build that last drew it.
    build: u64,
}

/// The layers of the plain objects of the last artwork build, by object id. An entry is used only
/// for an object equal to the one it was tessellated from, at the same view scale (the
/// tessellation reads the scale, never the origin), so a build with the cache gives the list a
/// build without it gives.
#[derive(Debug, Default)]
pub struct ArtworkCache {
    scale: u64,
    /// By object id; several where a frame draws more than one object of an id (the parts a
    /// variable stroke is drawn as).
    kept: HashMap<NodeId, Vec<Kept>>,
    build: u64,
    /// How many objects were drawn from their kept layers, since the cache was made.
    hits: u64,
    /// How many plain objects were tessellated, since the cache was made.
    misses: u64,
}

impl ArtworkCache {
    /// How many objects were drawn from their kept layers so far.
    #[must_use]
    pub const fn hits(&self) -> u64 {
        self.hits
    }

    /// How many plain objects were tessellated so far.
    #[must_use]
    pub const fn misses(&self) -> u64 {
        self.misses
    }

    /// Opens a build at `view`: another scale drops every entry.
    pub(crate) fn begin(&mut self, view: ViewTransform) {
        let scale = view.scale().to_bits();
        if scale != self.scale {
            self.kept.clear();
            self.scale = scale;
        }
        self.build = self.build.wrapping_add(1);
    }

    /// Appends the layers of `object` to `list`: the kept ones when the object is the one they
    /// were made from, else those `tessellate` builds into an empty list, which are kept.
    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        object: &ObjectSnapshot,
        tessellate: impl FnOnce(&mut DrawList),
    ) {
        let build = self.build;
        let kept = self.kept.entry(object.id()).or_default();
        if let Some(kept) = kept.iter_mut().find(|kept| kept.object == *object) {
            kept.build = build;
            self.hits += 1;
            list.extend_artwork_layers(&kept.layers);
            return;
        }
        let mut layers = DrawList::default();
        tessellate(&mut layers);
        list.extend_artwork_layers(&layers);
        self.misses += 1;
        kept.push(Kept {
            object: object.clone(),
            layers,
            build,
        });
    }

    /// Closes the build: the entries it did not draw are dropped, so the cache holds one
    /// frame's objects.
    pub(crate) fn end(&mut self) {
        let build = self.build;
        self.kept.retain(|_, kept| {
            kept.retain(|kept| kept.build == build);
            !kept.is_empty()
        });
    }
}

/// [`crate::build_artwork_clipped`] with the layers of the plain objects taken from `cache` where it
/// holds them and kept in it for the next build: the same list, without tessellating what did
/// not change since the build before. A build with clip groups does not read the cache.
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn build_artwork_cached(
    objects: &[ObjectSnapshot],
    guides: &HashSet<NodeId>,
    grey: &dyn Fn(NodeId) -> bool,
    view: ViewTransform,
    plan: &crate::clip_span::ClipPlan,
    cache: &mut ArtworkCache,
) -> DrawList {
    crate::artwork::build(
        objects,
        guides,
        grey,
        view,
        plan,
        plan.is_empty().then_some(cache),
    )
}

/// Whether the layers of `object` depend on nothing but the object and the view's scale: no
/// dashes and no markers (both draw from a budget shared by the frame's objects), no gradient
/// (its stops go into the frame's table), no parts painted on their own, not an image; a clone
/// of a group, when every leaf it draws is such an object.
pub(crate) fn plain(object: &ObjectSnapshot) -> bool {
    if let ObjectSnapshot::Clone(clone) = object
        && let Some(picture) = &clone.chain.picture
    {
        return picture.iter().all(plain);
    }
    if placed_gradient(object).is_some() || !plain_style(object.style()) {
        return false;
    }
    match object {
        ObjectSnapshot::Path(path) => plain_path(path),
        ObjectSnapshot::Primitive(_) => true,
        ObjectSnapshot::Sketch(sketch) => plain_path(&sketch.resolved),
        ObjectSnapshot::Clone(clone) => plain_path(&clone.resolved),
        ObjectSnapshot::Text(text) => text
            .outline
            .as_ref()
            .is_some_and(|outline| plain_path(&outline.glyphs)),
        ObjectSnapshot::Image(_)
        | ObjectSnapshot::Dimension(_)
        | ObjectSnapshot::RegistrationMark(_) => false,
    }
}

fn plain_path(path: &PathSnapshot) -> bool {
    path.paint_runs.is_empty() && plain_style(&path.style)
}

fn plain_style(style: &Style) -> bool {
    style.stroke.dash.is_solid()
        && style.stroke.markers == curvyo_document_core::Markers::default()
        && style.fill.painted_gradient().is_none()
}

#[cfg(test)]
#[path = "artwork_cache_tests.rs"]
mod tests;
