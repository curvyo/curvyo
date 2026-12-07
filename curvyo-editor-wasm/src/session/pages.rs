//! Session commands targeting spatial page frames.
use super::{Session, SizeOutcome};
use curvyo_document_core::{
    DocumentSize, NodeId, ObjectSnapshot, Page, PageContents, PageKind, Point,
};
use curvyo_ui_core::{PageMembership, Reach};

/// How far a press may travel, in screen px, and still be a click that activates a page.
const CLICK_SLOP_PX: f64 = 4.0;
impl Session {
    /// The document's pages, read once per document version: a frame asks for the active page
    /// a dozen times, and each read of the pages walks the root map and the tree
    /// (`docs/guides/editor-performance.md`).
    pub(super) fn pages_now(&self) -> Vec<Page> {
        let version = self.document.version();
        let mut memo = self.pages_memo.borrow_mut();
        if let Some((at, pages)) = memo.as_ref()
            && *at == version
        {
            return pages.clone();
        }
        let pages = self.document.pages();
        *memo = Some((version, pages.clone()));
        pages
    }

    /// The current active frame, resolved after undo, merge or deletion.
    #[must_use]
    #[allow(clippy::missing_panics_doc)] // Document::pages always exposes a frame.
    pub fn active_page(&self) -> Page {
        let pages = self.pages_now();
        // invariant: the document exposes at least one frame.
        #[allow(clippy::unwrap_used)]
        self.page_view.active(&pages).unwrap().clone()
    }
    /// Activates a row, panning only when the frame is outside the viewport.
    pub fn activate_page(&mut self, id: &str) -> bool {
        let Some((page, changed, left)) = self.switch_active_page(id) else {
            return false;
        };
        let (w, h) = self.viewport.canvas_size();
        let min = self.view().screen_to_document(0.0, 0.0);
        let max = self.view().screen_to_document(w, h);
        let centre = Point::new(
            page.origin.x + page.size.width.as_mm() / 2.0,
            page.origin.y + page.size.height.as_mm() / 2.0,
        );
        let (x, y) = self.view().document_to_screen(centre);
        // A newly active sketch page, and any page whose kind differs from the one left (the
        // way back from a sketch page beside the drawing, main's b1b9d359), shows its centre.
        let workbench = self.workbench();
        let reveal = changed
            && (workbench == super::Workbench::Sketch || workbench != left)
            && (!(0.0..=w).contains(&x) || !(0.0..=h).contains(&y));
        if !page.overlaps(min, max) || reveal {
            self.viewport.pan_by_screen_delta(x - w / 2.0, y - h / 2.0);
        }
        // Opening a page reads the document once (held until it changes), so its first frame
        // only builds the page's look: since the active layer no longer reads the whole document
        // (`specs/0160` criterion 145) that read had moved into the first frame (`specs/0161`
        // criterion 32 (a): about 43 of 120 ms with 1,000 items).
        let _ = self.document_read();
        true
    }

    /// Activates the page `id` without moving the view: the switch of a double-click or Enter
    /// on an out-of-context object (`specs/0106` criteria 13 to 16, UX notes §4). A drop onto a
    /// page never calls it (`specs/rdah-page-drop-keeps-active`).
    pub fn activate_page_in_place(&mut self, id: &str) -> bool {
        self.switch_active_page(id).is_some()
    }

    /// Makes `id` the active page: tools, tabs and the sketch follow. The page, whether it
    /// changed and the workbench left; `None` for an unknown page.
    fn switch_active_page(&mut self, id: &str) -> Option<(Page, bool, super::Workbench)> {
        // One decode of the frame list per call: with hundreds of frames it dominates the cost.
        let pages = self.document.pages();
        let page = pages.iter().find(|p| p.id == id).cloned()?;
        let changed = self.page_view.active(&pages).is_none_or(|p| p.id != id);
        if changed {
            // A page switch cancels the open tiling bar (`0069` criterion 35) and ends a fixture
            // selection (`specs/0102` criterion 11).
            self.tiling = None;
            self.clear_fixture_selection();
            // And the armed placement of a job fixture and the Apply preview (`0113` crit. 13).
            self.end_fixture_placement();
            self.end_apply_preview();
            self.note_active_drawing_page();
            // A group entered on a laser page is left with the page (`specs/0111` criterion 13).
            if self.in_read_only_group() {
                self.leave_read_only_group(false);
            }
            // A laser page shows its profile's current sets (`0113` criterion 47).
            if let Some(manufacturing) = page.kind.manufacturing() {
                self.align_fixture_pages(Some(manufacturing));
            }
        }
        self.page_view.active = Some(id.to_owned());
        let left = self.sketch.workbench;
        // The tools and tabs follow the page's kind in the same frame (`specs/0098` criterion 8).
        self.sync_workbench();
        self.sync_sketch_page();
        self.note_active_drawing_page();
        if page.kind != PageKind::Sketch {
            self.last_work_page = Some(page.id.clone());
            // A page's sketch is selected only on its sketch page (ADR 0043 §2).
            self.drop_fixed_sketches_from_selection();
        }
        Some((page, changed, left))
    }
    /// Adds and activates the next drawing page as one history step.
    pub fn add_page(&mut self) -> String {
        let page = self.recording_unguarded(|this| this.document.add_page());
        self.activate_page(&page.id);
        page.id
    }

    /// Add page with the Kind switch (`specs/0098` criteria 1 to 4): `drawing`, `sketch` or an
    /// enabled output process (`curvyo.laser`, with the machine `profile` or the last pick).
    /// The new page is active; `None` for a kind that cannot be added.
    pub fn add_page_of_kind(&mut self, kind: &str, profile: Option<&str>) -> Option<String> {
        let kind = match kind {
            "drawing" => PageKind::Drawing,
            "sketch" => PageKind::Sketch,
            process => return self.add_output_page_with(process, profile),
        };
        let page = self.recording_unguarded(|this| this.document.add_page_of(&kind).ok())?;
        self.activate_page(&page.id);
        Some(page.id)
    }

    /// Ctrl+Page Down and Ctrl+Page Up (Cmd on macOS; criterion 8): the next or previous page in
    /// list order, stopping at the ends. `false` at an end.
    pub fn activate_adjacent_page(&mut self, forward: bool) -> bool {
        let pages = self.document.pages();
        let active = self.active_page().id;
        let Some(index) = pages.iter().position(|p| p.id == active) else {
            return false;
        };
        let next = if forward {
            index + 1
        } else {
            match index.checked_sub(1) {
                Some(previous) => previous,
                None => return false,
            }
        };
        match pages.get(next) {
            Some(page) => {
                let id = page.id.clone();
                self.activate_page(&id)
            }
            None => false,
        }
    }

    /// The page switch chord, before every other key (criterion 8): Ctrl or Cmd with Page Down
    /// or Page Up, not in a text field.
    pub(super) fn page_switch_key(
        &mut self,
        input: &super::KeyInput<'_>,
    ) -> Option<super::KeyOutcome> {
        let forward = match input.key {
            "PageDown" => true,
            "PageUp" => false,
            _ => return None,
        };
        if !input.ctrl || input.shift || input.alt || input.dom_blocked {
            return None;
        }
        self.activate_adjacent_page(forward);
        Some(super::KeyOutcome::Consumed)
    }

    /// A press inside the frame of another page whose workbench differs (or another sketch
    /// page): activates that page only and starts nothing (criterion 8).
    pub(super) fn activate_page_of_other_kind_at(&mut self, point: Point) -> bool {
        let active = self.active_page();
        if active.contains(point) {
            return false;
        }
        let current = self.workbench();
        let pages = self.document.pages();
        let Some(page) = pages.iter().rev().find(|p| p.contains(point)) else {
            return false;
        };
        let other = self.workbench_of_kind(&page.kind);
        if other == current && current != super::Workbench::Sketch {
            return false;
        }
        // A press on an object of any context selects it and keeps the active page
        // (`specs/0106` criterion 2); the page's sketch is never pickable. On a sketch page a
        // press on sketch geometry wins (criterion 3).
        if self.press_reaches_selection(point)
            && (current != super::Workbench::Sketch || !self.sketch_geometry_at(point))
        {
            return false;
        }
        let id = page.id.clone();
        self.button_down = false;
        // Canvas work never moves the view; only a pick in the page list or a page command does.
        self.activate_page_in_place(&id)
    }
    /// The page context of a vector press at `point`: a sketch frame is no page of a drawing
    /// object pressed over it (`specs/0099` criterion 2); a press there that hits nothing already
    /// activated the sketch page.
    pub(super) fn press_page_view(&mut self, point: Point) {
        let pages = self.non_sketch_pages();
        // A press on an object keeps the active page (`specs/0106` criterion 2). With the Select
        // tool an empty press activates its page on the release of a click, so neither a move
        // nor a marquee started there switches the page (criteria 2, 3 and 5).
        let hit = self.press_reaches_selection(point);
        let defer = !hit && self.tool == super::Tool::Select;
        self.edit_context.empty_press = defer.then_some(point);
        self.page_view.press(&pages, point, hit || defer);
        self.note_active_drawing_page();
    }

    /// The release of a vector press: an empty Select click activates the page it was in.
    pub(super) fn release_page_view(&mut self, point: Point) {
        let Some(press) = self.edit_context.empty_press.take() else {
            return;
        };
        if press.vector_to(point).length() * self.view().scale() > CLICK_SLOP_PX {
            return;
        }
        let pages = self.non_sketch_pages();
        self.page_view.press(&pages, press, false);
        self.note_active_drawing_page();
    }

    fn non_sketch_pages(&self) -> Vec<Page> {
        self.document
            .pages()
            .into_iter()
            .filter(|p| p.kind != PageKind::Sketch)
            .collect()
    }
    /// Whether a press at `point` reaches an object or the Select tool's box and handles of the
    /// selection: such a press never activates a page (`specs/0106` criteria 2 and 5).
    pub(super) fn press_reaches_selection(&self, point: Point) -> bool {
        self.press_hits_object(point)
            || (self.tool == super::Tool::Select && self.press_reaches_selection_box(point))
    }

    /// Whether a press at `point` reaches the selection's box or one of its handles.
    pub(super) fn press_reaches_selection_box(&self, point: Point) -> bool {
        // On a sketch page the page's sketch is selected and has no box (ADR 0043 §2).
        if self.selection.ids().is_empty() || self.workbench() == super::Workbench::Sketch {
            return false;
        }
        let objects = self.objects();
        !matches!(
            curvyo_ui_core::classify_press(
                &objects,
                &self.pickable_objects(),
                &self.selection,
                point,
                self.object_tolerance(),
                self.transform_handle_tolerances(),
                curvyo_ui_core::Modifiers {
                    alt: false,
                    ..self.held
                },
            ),
            curvyo_ui_core::PressTarget::Empty | curvyo_ui_core::PressTarget::Lasso
        )
    }

    /// Whether a press at `point` hits a pickable object of the context.
    pub(super) fn press_hits_object(&self, point: Point) -> bool {
        !curvyo_ui_core::hit_test_objects(&self.pickable_objects(), point, self.object_tolerance())
            .is_empty()
    }
    /// Renames a frame, returning false for invalid or unchanged names.
    pub fn rename_page(&mut self, id: &str, name: &str) -> bool {
        self.recording_unguarded(|this| this.document.rename_page(id, name).unwrap_or(false))
    }
    /// Deletes a frame, choosing the adjacent row if it was active.
    pub fn delete_page(&mut self, id: &str) -> bool {
        let pages = self.document.pages();
        let Some(index) = pages.iter().position(|p| p.id == id) else {
            return false;
        };
        let active = self.active_page().id == id;
        let Some(contents) = self.page_contents() else {
            return false;
        };
        let changed =
            self.recording_unguarded(|this| this.document.delete_page(id, &contents).is_ok());
        self.note_moved_pages(&pages, id);
        if changed && active {
            let pages = self.document.pages();
            self.page_view.active = Some(pages[index.min(pages.len() - 1)].id.clone());
        }
        self.sync_workbench();
        changed
    }
    /// Reorders a frame without changing its position.
    pub fn reorder_page(&mut self, id: &str, index: usize) -> bool {
        self.recording_unguarded(|this| this.document.reorder_page(id, index).unwrap_or(false))
    }
    /// Sets the per-user frame-only movement switch.
    pub fn set_page_frame_only(&mut self, id: &str, on: bool) {
        if on {
            self.page_view.frame_only.insert(id.to_owned());
        } else {
            self.page_view.frame_only.remove(id);
        }
    }
    /// The membership read of ADR 0043 §1 over every page.
    pub(super) fn page_membership(&self) -> PageMembership {
        PageMembership::of(&self.document, &self.document.pages())
    }

    /// Whether a frame move of `page` leaves its content: the per-user switch, which a sketch
    /// page does not have (`specs/0099-sketch-pages` criterion 5).
    pub(super) fn frame_moves_alone(&self, page: &Page) -> bool {
        page.kind != PageKind::Sketch && self.page_view.frame_only.contains(&page.id)
    }

    /// The outline box Fit page and the page guides measure `object` by: a variable-width
    /// stroke by its visible outline; `None`, with the notice set, when it has none.
    pub(super) fn page_fit_bounds(&self, object: &ObjectSnapshot) -> Option<(Point, Point)> {
        if curvyo_ui_core::profiled_paths(object).is_empty() {
            return Some(curvyo_ui_core::object_outline_bounds(object));
        }
        let bounds =
            curvyo_ui_core::object_bounds_with_artwork(object, &|path| self.width_artwork(path));
        if bounds.is_none() {
            self.note_width_not_ready();
        }
        bounds
    }

    /// The box Fit page and the marks measure `object` by among the clip groups `clips`: a leaf
    /// of a clip group by its visible part (`specs/0067-clipping` criterion 9), `Hidden` when
    /// none of it shows; else [`Session::page_fit_bounds`].
    pub(super) fn page_fit_counted(
        &self,
        object: &ObjectSnapshot,
        clips: &curvyo_ui_core::ClipMask,
    ) -> Option<curvyo_ui_core::LeafBox> {
        clips.counted_box(object, |o| self.page_fit_bounds(o))
    }

    /// Notes that a variable stroke has no outline, so a page operation is refused.
    fn note_width_not_ready(&self) {
        *self.unsupported_width_notice.borrow_mut() =
            Some("Variable stroke geometry is not ready for this page operation.".to_owned());
    }

    /// What every page owns by centre now (ADR 0051 §4): what a page carries when a drag, a size
    /// change or a delete moves it; for a sketch page exactly its sketch (ADR 0043 §3). A
    /// variable-width stroke counts with its visible outline; `None`, with the notice set, when
    /// one of them has none.
    pub(super) fn page_contents(&self) -> Option<PageContents> {
        let pages = self.document.pages();
        let read = self.document_read();
        let contents = curvyo_ui_core::page_contents_with_artwork(
            &self.document,
            &pages,
            &self.page_membership(),
            &read.leaves,
            (
                &|path| self.width_artwork(path),
                &self.clip_mask(&read, None),
            ),
        );
        if contents.is_none() {
            self.note_width_not_ready();
        }
        contents
    }

    /// The contents a drag of `page` uses: [`Session::page_contents`] without the dragged
    /// page's own entry when its frame moves alone (`specs/0109` criterion 25).
    pub(super) fn drag_contents(&self, page: &Page) -> Option<PageContents> {
        let mut contents = self.page_contents()?;
        if self.frame_moves_alone(page) {
            contents.remove(&page.id);
        }
        Some(contents)
    }

    /// Notes how many pages of `before` other than `except` the last command moved, for the
    /// Document section's status region (`specs/0109` ux-notes §7).
    pub(super) fn note_moved_pages(&mut self, before: &[Page], except: &str) {
        let after = self.document.pages();
        self.page_view.note_moved(before, &after, except);
    }

    /// The status region's text of the last auto-layout ("2 pages moved."), empty when it moved
    /// no page.
    #[must_use]
    pub fn pages_moved_text(&self) -> String {
        self.page_view.moved_text()
    }

    /// Moves the frame to a global position, carrying the objects it owns by centre unless it
    /// moves alone, and pushing the pages it lands on (`specs/0109` criteria 21 to 25).
    pub fn move_page_to(&mut self, id: &str, origin: Point) -> bool {
        let pages = self.document.pages();
        let Some(page) = pages.iter().find(|p| p.id == id).cloned() else {
            return false;
        };
        let Some(contents) = self.drag_contents(&page) else {
            return false;
        };
        let moved = self.recording_unguarded(|this| {
            this.document
                .move_page(id, page.origin.vector_to(origin), &contents)
                .unwrap_or(false)
        });
        self.note_moved_pages(&pages, id);
        moved
    }
    pub(super) fn resize_active_page(&mut self, size: DocumentSize) -> SizeOutcome {
        let page = self.active_page();
        // A laser page is as big as its machine; an unknown page keeps its size (ADR 0042 §3).
        if page.kind.fixed_size() {
            return SizeOutcome::Unchanged;
        }
        let pages = self.document.pages();
        let Some(contents) = self.page_contents() else {
            return SizeOutcome::Unchanged;
        };
        let outcome = match self.document.resize_page(&page.id, size, &contents) {
            Ok(true) => SizeOutcome::Committed,
            Ok(false) => SizeOutcome::Unchanged,
            Err(_) => SizeOutcome::Invalid,
        };
        self.note_moved_pages(&pages, &page.id);
        outcome
    }
    pub(super) fn fit_active_page(&mut self) -> super::FitOutcome {
        let page = self.active_page();
        let read = self.document_read();
        let membership = self.page_membership();
        let mut min = Point::new(f64::INFINITY, f64::INFINITY);
        let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut found = false;
        let clips = self.clip_mask(&read, None);
        for object in read
            .visible
            .iter()
            .filter(|object| !read.guides.contains(&object.id()))
        {
            let Some(counted) = self.page_fit_counted(object, &clips) else {
                return super::FitOutcome::Blocked;
            };
            let curvyo_ui_core::LeafBox::Box(a, b) = counted else {
                continue;
            };
            if membership.is_member(&page, object.id(), (a, b), Reach::Touches) {
                found = true;
                min = Point::new(min.x.min(a.x), min.y.min(a.y));
                max = Point::new(max.x.max(b.x), max.y.max(b.y));
            }
        }
        if !found {
            return super::FitOutcome::Empty;
        }
        // The frame goes onto the content; no object on it moves (ADR 0031 decision 9a).
        let pages = self.document.pages();
        let Some(contents) = self.page_contents() else {
            return super::FitOutcome::Blocked;
        };
        let outcome = match self
            .document
            .fit_page_to_content(&page.id, (min, max), &contents)
        {
            Ok(true) => super::FitOutcome::Fitted,
            Ok(false) => super::FitOutcome::AlreadyFits,
            Err(_) => super::FitOutcome::TooLarge(curvyo_ui_core::content_too_large_message(
                self.display_unit(),
            )),
        };
        self.note_moved_pages(&pages, &page.id);
        outcome
    }
    /// The objects of `objects` Select all takes.
    pub(super) fn page_selection_ids(&self, objects: &[ObjectSnapshot]) -> Vec<NodeId> {
        // Select all is "edit everything here": the objects in context of the active page
        // (`specs/0106` criterion 3).
        let targets: std::collections::HashSet<NodeId> =
            self.edit_targets().iter().map(ObjectSnapshot::id).collect();
        objects
            .iter()
            .map(ObjectSnapshot::id)
            .filter(|id| targets.contains(id))
            .collect()
    }
}

#[cfg(test)]
#[path = "page_width_tests.rs"]
mod width_tests;

#[cfg(test)]
#[path = "canvas_page_view_tests.rs"]
mod canvas_view_tests;

#[cfg(test)]
mod memo_tests {
    use super::*;

    /// The pages read once per document version follow every commit, undo and redo.
    #[test]
    fn the_pages_memo_follows_the_document() {
        let mut session = Session::new(1);
        assert_eq!(session.pages_now().len(), 1);
        let second = session.add_page();
        assert_eq!(session.pages_now().len(), 2, "a commit is seen");
        assert_eq!(session.pages_now(), session.document.pages());
        session.undo();
        assert_eq!(session.pages_now().len(), 1, "an undo is seen");
        session.redo();
        assert!(session.pages_now().iter().any(|page| page.id == second));
        assert_eq!(session.pages_now(), session.document.pages());
    }
}
