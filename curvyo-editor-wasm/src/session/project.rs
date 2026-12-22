//! The project's saved marker: whether the document differs from what the last Save, Save as, Open
//! or New left (`specs/0051-sidebar-and-no-menu/` criteria 22, 42 to 44, `adrs.md` decision 2).
//!
//! The flag is session state over [`curvyo_document_core::Document::version`], which changes
//! exactly when something is committed. An undo is a forward commit, so undoing back to the saved
//! content still differs: the project stays marked unsaved, the safe direction.

use curvyo_document_core::SaveError;

use super::Session;

/// The application's version, recorded in every saved file and shown on the File tab. One source
/// for the desktop and the browser build: the crate version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

impl Session {
    /// Packs the document into `.curvyo` bytes for a save and remembers which version went into
    /// them. The caller reports [`Session::mark_saved`] once the bytes are written; a failed write
    /// reports nothing and changes nothing.
    ///
    /// # Errors
    /// See [`curvyo_document_core::pack`].
    pub fn pack_for_save(&mut self) -> Result<Vec<u8>, SaveError> {
        // A file that uses a read-only feature of a newer build is not touched by a save at all,
        // not even by the reserved commits below (ADR dqvc decision 3).
        if let Some(notice) = self.document.read_only_notice() {
            return Err(SaveError::ReadOnlyNewer {
                feature: notice.feature,
            });
        }
        // Records already routed to the open document go into it first: the save releases every
        // routed record as written (`packed_through`), so the bytes must hold them (c1 UX pass
        // 6, N24).
        self.sync_apply_remote();
        // The stored numbers beside material links follow the library (`specs/0028` Frage 187
        // C): a reserved commit, no step, before the version is taken.
        self.refresh_material_numbers_for_save();
        self.refresh_fabric_links();
        self.refresh_cnc_tool_copies();
        // The stored CNC material copies follow the library (`specs/hhhm-cnc-materials` criterion 9).
        self.refresh_cnc_material_copies();
        // The project's colour history goes into the file (`specs/0022-color-management` R5).
        self.write_project_colours();
        let version = self.document.version();
        // A document of a shared workspace keeps its workspace and id (`specs/0095-workspace`
        // criterion 15); the records applied so far are in the file once it is written.
        if let Some(record) = self.workspace_share_record() {
            self.document.set_workspace_share(Some(record));
        }
        // A record the document does not hold (it builds on history this device lacks) is not
        // written by this save: it keeps the cursor before it (c1 fix round 7).
        let applied = self.sync.as_ref().and_then(|link| {
            let channel = link.workspace.as_ref()?;
            channel.applied_through()
        });
        let bytes = self.pack(APP_VERSION)?;
        self.packed = Some(version);
        self.packed_size = Some(bytes.len() as u64);
        let document = &self.document;
        if let Some(link) = self.sync.as_mut() {
            link.packed_through = applied;
            if let Some(channel) = link.workspace.as_mut() {
                // Only an acknowledgement the packed document holds is in the file once it is
                // written (c1 fix round 8, R1).
                channel
                    .marks
                    .open_packed(|version| document.holds_version(version));
            }
        }
        Ok(bytes)
    }

    /// Why the document is view only, `None` when it is not (ADR dqvc decision 3).
    #[must_use]
    pub fn read_only_notice(&self) -> Option<curvyo_document_core::ReadOnlyNotice> {
        self.document.read_only_notice()
    }

    /// The bytes of the last [`Session::pack_for_save`] are written: the version that went into
    /// them is the saved one. A change made while the write ran stays unsaved.
    pub fn mark_saved(&mut self) {
        if let Some(version) = self.packed.take() {
            self.saved = version;
            self.saved_size = self.packed_size.take();
        }
        if let Some(channel) = self.sync.as_mut().and_then(|l| l.workspace.as_mut()) {
            channel.marks.open_saved();
        }
        if let Some(link) = self.sync.as_mut()
            && let Some(through) = link.packed_through.take()
            && let Some(channel) = link.workspace.as_mut()
        {
            channel.open_saved(through);
        }
        // A received record the document could not hold is tried again after every save (c1 fix
        // round 8, N24).
        self.retry_waiting_records();
    }

    /// Whether the document differs from the last save. Read it between events, never inside a
    /// batch of commits.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        // A view-only document has no edits to lose (ADR dqvc decision 3), except the unsaved
        // ones a running session had when a peer's feature paused it.
        if self.document.is_view_only() {
            return self.sync.as_ref().is_some_and(|link| link.paused_unsaved);
        }
        self.document.version() != self.saved
    }
}
