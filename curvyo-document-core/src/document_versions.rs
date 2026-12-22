//! Arithmetic on document versions for the sync layer: what the room holds of a document
//! (`specs/yccg-cloud/adrs.md` note 2026-12-17 "c1: stored means acknowledged", ADR 0031 note
//! 2026-12-17).

use loro::{LoroDoc, VersionVector};

use crate::document::{Document, DocumentVersion};
use crate::history::SyncError;

impl Document {
    /// A read-only copy of this document as it was at `version`, bound to `peer`: for reading
    /// what that version shows (which pictures, for example). It holds no picture bytes; what the
    /// file carried and this build does not know comes along, so it packs like this document.
    ///
    /// # Errors
    /// [`SyncError::Malformed`] when this document does not hold `version` (or it lies before a
    /// wipe) or the copy does not open.
    pub fn at_version(&self, version: &DocumentVersion, peer: u64) -> Result<Self, SyncError> {
        self.loro().commit();
        let fork = self
            .loro()
            .fork_at(&version.0)
            .map_err(|_| SyncError::Malformed)?;
        let snapshot = fork
            .export(loro::ExportMode::Snapshot)
            .map_err(|_| SyncError::Encode)?;
        let copy = Self::from_loro_snapshot_with(peer, &snapshot, true)
            .map_err(|_| SyncError::Malformed)?;
        copy.passthrough.replace(self.passthrough.borrow().clone());
        Ok(copy)
    }

    /// The smallest version that contains both `a` and `b`; `a` when either is unknown to this
    /// document.
    #[must_use]
    pub fn version_join(&self, a: &DocumentVersion, b: &DocumentVersion) -> DocumentVersion {
        let loro = self.loro();
        let (Some(mut left), Some(right)) =
            (loro.frontiers_to_vv(&a.0), loro.frontiers_to_vv(&b.0))
        else {
            return a.clone();
        };
        left.merge(&right);
        DocumentVersion(loro.vv_to_frontiers(&left))
    }

    /// The version the room holds after it stored the update blob `update` (framed as
    /// [`Document::export_updates`] frames it) on top of `held`: the join of `held` and the blob's
    /// end when the blob starts inside `held` (every peer's first operation and every operation
    /// it builds on are covered), else `held` unchanged, so a gap may resend but never loses.
    /// This document must already hold the blob's operations.
    #[must_use]
    pub fn held_after(&self, held: &DocumentVersion, update: &[u8]) -> DocumentVersion {
        let loro = self.loro();
        let Some(held_vv) = loro.frontiers_to_vv(&held.0) else {
            return held.clone();
        };
        let Some((_, blob)) = crate::history::updates::unframe(update) else {
            return held.clone();
        };
        let Ok(meta) = LoroDoc::decode_import_blob_meta(blob, false) else {
            return held.clone();
        };
        if !starts_inside(&held_vv, &meta.partial_start_vv)
            || !meta
                .start_frontiers
                .iter()
                .all(|id| held_vv.includes_id(id))
        {
            return held.clone();
        }
        let mut end = held_vv;
        end.merge(&meta.partial_end_vv);
        if !end.iter().all(|(peer, counter)| {
            *counter == 0
                || loro
                    .oplog_vv()
                    .get(peer)
                    .is_some_and(|have| have >= counter)
        }) {
            return held.clone();
        }
        DocumentVersion(loro.vv_to_frontiers(&end))
    }
}

impl Document {
    /// Whether this document holds every operation of `version` (pending changes, which wait for
    /// history this document lacks, are not held): a file or open document that lacks an
    /// acknowledged version must not be counted as holding it (`specs/yccg-cloud` c1 fix round 8,
    /// architect review S1). The never version is held by every document.
    #[must_use]
    pub fn holds_version(&self, version: &DocumentVersion) -> bool {
        let loro = self.loro();
        let Some(wanted) = loro.frontiers_to_vv(&version.0) else {
            return false;
        };
        let have = loro.oplog_vv();
        wanted
            .iter()
            .all(|(peer, counter)| have.get(peer).copied().unwrap_or(0) >= *counter)
    }

    /// Whether this document holds every operation of the update blobs `updates` counted.
    #[must_use]
    pub fn holds_updates(&self, updates: &UpdatesEnd) -> bool {
        let have = self.loro().oplog_vv();
        updates
            .0
            .iter()
            .all(|(peer, counter)| have.get(peer).copied().unwrap_or(0) >= *counter)
    }
}

/// Where the update blobs written into a document's file end, so a later read of the file shows
/// whether it still holds them (`specs/yccg-cloud` c1 fix round 12, N47).
#[derive(Debug, Clone, Default)]
pub struct UpdatesEnd(VersionVector);

impl UpdatesEnd {
    /// Counts the update blob `update` (framed as [`Document::export_updates`] frames it); bytes
    /// that are no blob count nothing.
    pub fn add(&mut self, update: &[u8]) {
        if let Some((_, blob)) = crate::history::updates::unframe(update)
            && let Ok(meta) = LoroDoc::decode_import_blob_meta(blob, false)
        {
            self.0.merge(&meta.partial_end_vv);
        }
    }
}

/// Whether every peer of a blob starts at or before what `held` covers of that peer.
fn starts_inside(held: &VersionVector, start: &VersionVector) -> bool {
    start
        .iter()
        .all(|(peer, counter)| held.get(peer).copied().unwrap_or(0) >= *counter)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{Affine, Document, DocumentVersion, Length, NewImage, Point, RectBounds};

    fn rect(document: &Document, x: f64) {
        let _ = document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(5.0),
            height: Length::from_mm(5.0),
        });
    }

    fn picture(document: &Document, bytes: &'static [u8]) {
        document
            .add_images(&[NewImage {
                bytes: Arc::from(bytes),
                placement: Affine::new(10.0, 0.0, 0.0, 10.0, 0.0, 0.0),
                name: "p.png".to_owned(),
            }])
            .unwrap();
    }

    fn assets(document: &Document) -> Vec<crate::AssetHash> {
        document
            .read_objects()
            .objects
            .iter()
            .filter_map(|o| match o {
                crate::ObjectSnapshot::Image(image) => Some(image.asset.clone()),
                _ => None,
            })
            .collect()
    }

    /// c1 fix round 8 (S1): a version is held only once its operations are in; a change that
    /// waits for history this document lacks is not held, and is once the history arrived.
    #[test]
    fn a_version_is_held_only_once_its_operations_are_in() {
        let a = Document::new(1);
        let b = Document::from_updates(2, &a.export_updates(&DocumentVersion::never()).unwrap())
            .unwrap();
        let start = a.version();
        rect(&a, 0.0);
        let first = a.export_updates(&start).unwrap();
        let middle = a.version();
        rect(&a, 10.0);
        let second = a.export_updates(&middle).unwrap();
        let end = a.version();
        assert!(a.holds_version(&end) && a.holds_version(&middle));
        assert!(b.holds_version(&start) && b.holds_version(&DocumentVersion::never()));
        assert!(!b.holds_version(&middle));
        assert!(b.import_updates(&second).is_err(), "its history is missing");
        assert!(!b.holds_version(&end), "a pending change is not held");
        b.import_updates(&first).unwrap();
        b.import_updates(&second).unwrap();
        assert!(b.holds_version(&middle) && b.holds_version(&end));
    }

    /// c1 fix round 12 (N47): a document that lacks one of the counted blobs does not hold them.
    #[test]
    fn counted_updates_are_held_only_by_a_document_that_has_them_all() {
        let a = Document::new(1);
        let b = Document::from_updates(2, &a.export_updates(&DocumentVersion::never()).unwrap())
            .unwrap();
        let mut written = super::UpdatesEnd::default();
        assert!(b.holds_updates(&written), "nothing counted");
        for x in [0.0, 10.0] {
            let before = a.version();
            rect(&a, x);
            written.add(&a.export_updates(&before).unwrap());
        }
        written.add(b"no blob");
        rect(&b, 50.0);
        assert!(a.holds_updates(&written) && !b.holds_updates(&written));
        b.import_updates(&a.export_updates(&DocumentVersion::never()).unwrap())
            .unwrap();
        assert!(b.holds_updates(&written));
    }

    #[test]
    fn the_join_of_two_peers_holds_both() {
        let a = Document::new(1);
        let start = a.version();
        let b = Document::from_updates(2, &a.export_updates(&DocumentVersion::never()).unwrap())
            .unwrap();
        rect(&a, 0.0);
        rect(&b, 10.0);
        let mine = a.version();
        a.import_updates(&b.export_updates(&start).unwrap())
            .unwrap();
        let theirs = b.version();
        let joined = a.version_join(&mine, &theirs);
        assert_eq!(joined, a.version());
        assert_eq!(a.version_join(&mine, &start), mine);
        let unknown = Document::new(7);
        rect(&unknown, 0.0);
        assert_eq!(
            a.version_join(&mine, &unknown.version()),
            mine,
            "unknown: a"
        );
    }

    #[test]
    fn an_update_that_starts_inside_the_held_version_advances_it() {
        let document = Document::new(3);
        rect(&document, 0.0);
        let held = document.version();
        rect(&document, 10.0);
        let update = document.export_updates(&held).unwrap();
        assert_eq!(document.held_after(&held, &update), document.version());
    }

    #[test]
    fn an_update_past_a_gap_leaves_the_held_version() {
        let document = Document::new(3);
        rect(&document, 0.0);
        let held = document.version();
        rect(&document, 10.0);
        let middle = document.version();
        rect(&document, 20.0);
        let past_gap = document.export_updates(&middle).unwrap();
        assert_eq!(document.held_after(&held, &past_gap), held);
    }

    #[test]
    fn an_echo_of_own_operations_advances() {
        let document = Document::new(3);
        let held = DocumentVersion::never();
        rect(&document, 0.0);
        let all = document.export_updates(&held).unwrap();
        // The room's own record of everything: it starts at nothing, so it starts inside.
        assert_eq!(document.held_after(&held, &all), document.version());
        let echoed = document.held_after(&document.version(), &all);
        assert_eq!(echoed, document.version(), "already held stays held");
    }

    #[test]
    fn an_older_version_shows_its_own_pictures() {
        let document = Document::new(3);
        picture(&document, b"first picture");
        let older = document.version();
        picture(&document, b"second picture");
        assert_eq!(assets(&document).len(), 2);
        let then = document.at_version(&older, 99).unwrap();
        assert_eq!(assets(&then).len(), 1, "the later picture is absent");
        assert_eq!(assets(&then)[0], assets(&document)[0]);
        let unknown = Document::new(7);
        rect(&unknown, 0.0);
        assert!(document.at_version(&unknown.version(), 99).is_err());
    }
}
