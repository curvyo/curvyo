//! The Continue job's entry ring on the active page (`specs/x0k2-continue-job` adrs X18, ux-notes
//! 6): a target ring of its own beside the Focus point's, drawn in the accent while it is hot (the
//! pointer is over the handle or a drag holds it). View only: never artwork, never hit, never exported.

use curvyo_document_core::{Point, ViewTransform};
use curvyo_render_core::{DrawList, target_ring_in};

use super::super::Session;

/// The entry ring: where it stands in document mm and whether it is hot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::session) struct EntryRing {
    at: Point,
    hot: bool,
}

impl Session {
    /// Shows the entry ring at the work position `(x_mm, y_mm)`, in the accent while `hot`;
    /// whether what shows changed. A page that cannot place it (another machine, Start is Head
    /// position) shows none, and a ring that was shown then leaves (so the host redraws).
    pub fn set_entry_ring(&mut self, x_mm: f64, y_mm: f64, hot: bool) -> bool {
        let next = self
            .job_point_place(x_mm, y_mm)
            .map(|at| EntryRing { at, hot });
        let changed = self.output.entry_ring != next;
        self.output.entry_ring = next;
        changed
    }

    /// The entry ring leaves. Whether one was shown.
    pub fn clear_entry_ring(&mut self) -> bool {
        self.output.entry_ring.take().is_some()
    }

    /// The entry ring's centre in screen CSS px, for the host's 16 px hit test; `None` while no
    /// ring shows.
    #[must_use]
    pub fn entry_ring_screen(&self) -> Option<[f64; 2]> {
        let ring = self.output.entry_ring?;
        let (x, y) = self.view().document_to_screen(ring.at);
        Some([x, y])
    }

    /// The entry ring's draw list in `view`, `None` while none shows.
    pub(in crate::session) fn entry_ring_overlay(&self, view: ViewTransform) -> Option<DrawList> {
        let ring = self.output.entry_ring?;
        Some(target_ring_in(ring.at, view, ring.hot))
    }
}
