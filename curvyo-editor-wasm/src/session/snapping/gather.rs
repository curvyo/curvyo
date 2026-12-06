//! The target list of a snapping drag gathered at its first probe: the list the press would have
//! gathered, from the read of the press.

use std::collections::HashSet;
use std::sync::Arc;

use curvyo_document_core::{AnchorId, NodeId};
use curvyo_ui_core::{SnapExclusions, SnapSettings, SnapTargets};

use super::{SnappingDrag, with_fixtures};
use crate::session::object_cache::DocumentRead;

/// What the targets of a drag are gathered from: the read, the variable-stroke artwork and the
/// clips as they were at the press.
#[derive(Debug, Clone)]
pub struct SnapSource {
    pub(in crate::session) read: Arc<DocumentRead>,
    pub(in crate::session) artwork: crate::session::width_outlines::FrozenArtwork,
    pub(in crate::session) clips: Arc<curvyo_ui_core::ClipMask>,
}

/// A target list not gathered yet: its source and the press's settings, its one excluded anchor
/// and whether it named a set of anchors.
#[derive(Debug, Clone)]
pub(super) struct Pending {
    pub(super) source: SnapSource,
    pub(super) settings: SnapSettings,
    pub(super) anchor: Option<(NodeId, AnchorId)>,
    pub(super) anchors_given: bool,
}

impl SnappingDrag {
    /// Gathers the target list of the press, once: every kind of target, whatever the settings
    /// (a probe filters by them), then the Active fixtures' targets.
    pub(super) fn gather(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let Pending {
            source,
            settings,
            anchor,
            anchors_given,
        } = *pending;
        let all = SnapSettings {
            objects: true,
            guides: true,
            nodes: true,
            page: true,
            ..settings
        };
        // The press's own anchor set: the kept one holds the single anchor too.
        let anchors: Option<HashSet<(NodeId, AnchorId)>> = anchors_given.then(|| {
            self.anchors
                .iter()
                .copied()
                .filter(|held| Some(*held) != anchor)
                .collect()
        });
        self.targets = SnapTargets::gather_pages_with_artwork(
            &source.read.nodes,
            &self.pages,
            &all,
            SnapExclusions {
                boxes: self.boxes.as_ref(),
                nodes: self.nodes.as_ref(),
                anchor,
                anchors: anchors.as_ref(),
            },
            &|path| {
                source
                    .artwork
                    .get(&path.id)
                    .filter(|(held, _)| held == path)
                    .map(|(_, result)| Arc::clone(result))
            },
            &source.clips,
        );
        if !self.fixture_targets.is_empty() {
            self.targets = with_fixtures(&self.targets, &self.fixture_targets);
        }
    }
}
