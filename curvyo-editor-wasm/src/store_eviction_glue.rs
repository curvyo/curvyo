//! The one container read the browser's eviction needs (`specs/yccg-cloud` plan C2.4, criterion
//! 52 b): whether a stored document's file holds changes its room has not acknowledged.

/// Whether the workspace document `bytes` holds changes beyond the version its room acknowledged
/// (its record's `synced_version`); `true` for a file that does not open or has no record, so
/// eviction never takes what it cannot judge.
// Only the wasm surface calls it outside the tests.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[must_use]
pub fn container_unacknowledged(bytes: &[u8]) -> bool {
    let Ok(document) = curvyo_document_core::unpack(0, bytes) else {
        return true;
    };
    let Some(record) = document.workspace_share() else {
        return true;
    };
    let current = document.version();
    document.version_join(&current, &record.synced_version) != record.synced_version
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Document, Length, Point, RectBounds, WorkspaceShareRecord, pack};

    use super::container_unacknowledged;

    fn shared(edit_after: bool) -> Vec<u8> {
        let doc = Document::new(5);
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(1.0),
            height: Length::from_mm(1.0),
        });
        doc.set_workspace_share(Some(WorkspaceShareRecord {
            workspace: [1; 16],
            document: [2; 16],
            synced_version: doc.version(),
        }));
        if edit_after {
            let _ = doc.create_rect(RectBounds {
                origin: Point::new(5.0, 0.0),
                width: Length::from_mm(1.0),
                height: Length::from_mm(1.0),
            });
        }
        pack(&doc, "test").unwrap()
    }

    #[test]
    fn a_file_at_its_acknowledged_version_may_be_evicted() {
        assert!(!container_unacknowledged(&shared(false)));
    }

    #[test]
    fn a_file_with_a_later_edit_damage_or_no_record_is_kept() {
        assert!(container_unacknowledged(&shared(true)));
        assert!(container_unacknowledged(b"not a container"));
        let local = pack(&Document::new(6), "test").unwrap();
        assert!(container_unacknowledged(&local));
    }
}
