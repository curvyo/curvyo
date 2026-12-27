//! The CNC job view the Toolpath view's frames read, held while the document, the fonts and the
//! page read the same (`specs/0161-cnc-output` criteria 32 (b), 83 (c)).

use std::cell::RefCell;
use std::sync::Arc;

use curvyo_document_core::DocumentVersion;

use super::super::Session;
use super::CncPage;
use super::job::{CncBuild, CncJobView};
use crate::session::machines::Numbering;

/// What a held view was built from: the document, the fonts' generation, the page as read and the machine's tool numbering.
type ViewKey = (DocumentVersion, u64, CncPage, Numbering);

/// The last job view a frame read and what it was built from.
#[derive(Default)]
pub(in crate::session) struct HeldView(RefCell<Option<(ViewKey, Arc<CncJobView>)>>);

impl std::fmt::Debug for HeldView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HeldView")
    }
}

impl Session {
    /// The job view of `page` from its cut cache, held between frames: a frame without an edit
    /// reads it without reading its items and runs again. Every input of the cached job is the
    /// document's, the fonts' or the page's.
    pub(in crate::session) fn held_cnc_job(&self, page: &CncPage) -> Arc<CncJobView> {
        let key = (
            self.document.version(),
            self.fonts.generation(),
            page.clone(),
            // A pushed tool table renumbers the job without touching the document.
            self.tool_numbering(page.copy.id.as_deref()),
        );
        let held = &self.manufacturing.effects.cnc_view.0;
        if let Some((at, view)) = held.borrow().as_ref()
            && *at == key
        {
            return Arc::clone(view);
        }
        let view = Arc::new(self.cnc_job(page, CncBuild::Cached));
        *held.borrow_mut() = Some((key, Arc::clone(&view)));
        view
    }
}
