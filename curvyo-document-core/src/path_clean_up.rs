//! The command that rewrites nodes and removes stray outlines and objects in one commit (Clean
//! up, `specs/0172-node-edit-overhaul` criterion 87, ADR note N15).

use crate::document::Document;
use crate::path_model::PathEditError;
use crate::path_rewrite::PathRewrite;
use crate::small_path_removal::{SmallPathRemoval, SmallPathRemovalError};

/// Why a clean-up was refused; nothing is written then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CleanUpError {
    /// The node rewrites were refused.
    #[error("the node rewrites were refused: {0}")]
    Rewrite(#[from] PathEditError),
    /// The removal of strays was refused.
    #[error("the removal of stray paths was refused: {0}")]
    Removal(#[from] SmallPathRemovalError),
    /// A rewrite touches an outline or object that the removal drops.
    #[error("a rewrite touches an outline or object that is removed")]
    Overlap,
}

impl Document {
    /// Rewrites nodes and removes stray outlines and objects as one commit `clean_up_paths`. The
    /// rewrites are written first (outline numbers still valid), then the removal drops its
    /// outlines and objects. Both are checked before the first write.
    ///
    /// # Errors
    /// [`CleanUpError::Rewrite`] and [`CleanUpError::Removal`] with the reasons of
    /// [`Document::rewrite_outlines`] and [`Document::remove_small_paths`];
    /// [`CleanUpError::Overlap`] when a rewrite names an outline or object the removal drops.
    pub fn clean_up_paths(
        &self,
        rewrites: &[PathRewrite],
        removal: &SmallPathRemoval,
    ) -> Result<(), CleanUpError> {
        self.check_rewrites(rewrites)?;
        let paths = self.check_small_path_removal(removal)?;
        for rewrite in rewrites {
            let dropped = paths
                .iter()
                .find(|(path, _)| *path == rewrite.path)
                .map(|(_, doomed)| doomed);
            let overlaps = removal.objects.contains(&rewrite.path)
                || dropped.is_some_and(|doomed| {
                    rewrite
                        .outlines
                        .iter()
                        .any(|edit| doomed.contains(&(edit.outline as usize)))
                });
            if overlaps {
                return Err(CleanUpError::Overlap);
            }
        }
        self.batch("clean_up_paths", |d| {
            d.write_rewrites(rewrites)?;
            d.apply_small_path_removal(removal, &paths)?;
            Ok(())
        })
    }
}
