//! `Session`'s glue for the Style panel (`specs/0007-stroke-and-fill-styling`,
//! criteria 5, 6, 13, 14, 24, 36, 37): the panel's state for the current tool
//! and selection, the commands its controls issue, and the ephemeral drag
//! preview drawn in place of the stored style. All rules live in
//! `curvyo_ui_core` (`style_scope`, `style_panel_state`, `StyleEditor`); the DOM
//! holds only the open text, the invalid state and "Escape restores".

use std::borrow::Cow;
use std::sync::Arc;

use curvyo_document_core::{
    LineCap, LineJoin, MarkerPlace, MarkerShape, NodeId, ObjectSnapshot, StyleEdit,
};
use curvyo_ui_core::{
    DashChoice, Grid, MarkerSlot, ObjectSelection, StyleEntryError, StyleField, StylePanelState,
    StyleScope, StyleTool, ValueField, hsv_to_rgb, parse_dash_text, style_panel_state,
    style_scope_in,
};

use super::style_view::StylePanelView;
use super::text::{NEW_TEXT_ID, edit_id};
use super::{Session, Tool};

impl Session {
    fn style_tool(&self) -> StyleTool {
        match self.tool {
            Tool::Pen => StyleTool::Pen,
            Tool::Node => StyleTool::Node,
            Tool::Select
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::PolygonStar
            | Tool::Offset
            | Tool::Text
            | Tool::Trace
            | Tool::TestGrid
            | Tool::Generators
            | Tool::QrCode
            | Tool::Pencil
            | Tool::Measure => StyleTool::Other,
        }
    }

    /// The objects the panel edits now and the line that says so
    /// (criterion 37).
    #[must_use]
    pub fn style_scope(&self) -> StyleScope {
        let (objects, selection) = self.style_subject();
        let mut scope = style_scope_in(
            self.style_tool(),
            &objects,
            &selection,
            self.node.selection(),
            &self.units(),
        );
        // A marks object reads as itself, not "Group of 4 objects" (`specs/0121` UX review).
        if self.marks_selected() {
            "Registration marks".clone_into(&mut scope.subject);
        }
        // A clip group reads as itself, without a count (`specs/0067-clipping` UX notes 2.8).
        if self.style_tool() != StyleTool::Node
            && let Some(subject) = self.clip_group_subject()
        {
            scope.subject = subject;
        }
        scope
    }

    /// The objects and the selection the panel reads: the document's, and in edit mode on a new
    /// text with characters that text as typed, which the document does not hold yet (customer
    /// 2026-10-26: Fill and Stroke act on the text being edited).
    fn style_subject(&self) -> (Arc<[ObjectSnapshot]>, Cow<'_, ObjectSelection>) {
        let objects = self.objects();
        let Some(edit) = self.text.edit.as_ref() else {
            return (objects, self.selection_but_stock());
        };
        if edit_id(edit).is_some() || edit.string().is_empty() {
            return (objects, Cow::Borrowed(&self.selection));
        }
        let mut with_new: Vec<ObjectSnapshot> = objects.to_vec();
        with_new.push(ObjectSnapshot::Text(Box::new(edit.snapshot(NEW_TEXT_ID))));
        let mut selection = ObjectSelection::default();
        selection.set(&[NEW_TEXT_ID]);
        (with_new.into(), Cow::Owned(selection))
    }

    /// The selection without a CNC page's stock when other objects are selected with it: the
    /// Style tab shows and edits the others only (`specs/5mrn-cnc-stock-on-canvas` UX S10).
    fn selection_but_stock(&self) -> Cow<'_, ObjectSelection> {
        let stocks = self.stock_nodes();
        let ids = self.selection.ids();
        if stocks.is_empty() || ids.len() < 2 || !ids.iter().any(|id| stocks.contains(id)) {
            return Cow::Borrowed(&self.selection);
        }
        let others: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| !stocks.contains(id))
            .collect();
        let mut selection = ObjectSelection::default();
        selection.set(&others);
        Cow::Owned(selection)
    }

    /// Before a style edit in edit mode on a new text: the text is written as Save writes it,
    /// so the edit has a node to go to; edit mode goes on.
    fn write_new_text_for_style(&mut self) {
        if self
            .text
            .edit
            .as_ref()
            .is_some_and(|edit| edit_id(edit).is_none())
        {
            self.checkpoint_text_edit_inner();
        }
    }

    /// After a style write in edit mode: the edited text is drawn in the style its node now has.
    fn follow_edited_style(&mut self) {
        let Some(id) = self.text.edit.as_ref().and_then(edit_id) else {
            return;
        };
        if let Some(text) = self.document.text(id)
            && let Some(edit) = self.text.edit.as_mut()
        {
            edit.style = text.style;
        }
    }

    /// What the Style panel shows, or `None` when there is nothing to edit. A
    /// drag preview shows as if it were committed, so the fields follow the
    /// drag; which rows are shown follows the committed document.
    #[must_use]
    pub fn style_panel_state(&self) -> Option<StylePanelState> {
        let (committed, _) = self.style_subject();
        let scope = self.style_scope();
        if !self.style.is_active() {
            return style_panel_state(&committed, &committed, &scope);
        }
        let mut shown = committed.to_vec();
        self.style.apply_to(&mut shown);
        style_panel_state(&committed, &shown, &scope)
            .map(|state| state.with_pending(self.style.pending_edit()))
    }

    /// [`Session::style_panel_state`] as the flat record the host reads.
    #[must_use]
    pub fn style_panel_view(&self) -> StylePanelView {
        let key = format!("{:?}", self.style_scope().ids);
        let mut view = self
            .style_panel_state()
            .map_or_else(StylePanelView::empty, |state| {
                StylePanelView::new(&state, key)
            });
        // A selection of clones only has no style scope; the subject names the clones
        // (`0049` criterion 21).
        if let Some(subject) = self.clone_subject() {
            view.subject = subject;
        }
        view.pick_target = self
            .colour_pick_target()
            .map_or_else(String::new, curvyo_ui_core::PaintTarget::name);
        // A dimension has no stroke or fill to edit (`0070` UI review item 3).
        view.sections_shown = !self.selection_only_dimensions();
        view
    }

    /// Whether a canvas pointer press is in flight (the button is down): the
    /// host ignores `Shift+Ctrl+F` during one (criterion 38).
    #[must_use]
    pub const fn is_pointer_down(&self) -> bool {
        self.button_down
    }

    /// Commits a panel drag still pending, against the objects it started on
    /// (and a Background block drag, `0040` criterion 23), before anything that can
    /// change the selection or the tool (a release outside the control never fires
    /// the control's own).
    pub(super) fn flush_style_preview(&mut self) {
        self.recording(|this| {
            let _ = this.style.commit(&this.document);
            this.commit_background_preview();
            this.follow_edited_style();
        });
    }

    /// Enter or Tab in a typed field: `Ok(true)` after one commit for every
    /// edited object, `Ok(false)` when there is nothing to edit, or the reason
    /// the text was refused (nothing is written and the field stays open).
    ///
    /// # Errors
    /// The parse error of the field's own kind of value.
    pub fn set_style_text(
        &mut self,
        field: StyleField,
        text: &str,
    ) -> Result<bool, StyleEntryError> {
        let edit = field.parse_text(text)?;
        // A colour typed in the hex field enters the colour history when it changed something
        // (`specs/0022-color-management` criterion 7).
        let Some(side) = Self::colour_side_of_field(field) else {
            return Ok(self.apply_style_edit(&edit));
        };
        let before = self.column_before_commit(side);
        let wrote = self.apply_style_edit(&edit);
        self.record_colour_commit(side, &before);
        Ok(wrote)
    }

    /// A tick of a drag in the colour area or the hue slider: shows the colour
    /// of hue `hue` (degrees), saturation and value (`0` to `1`) without
    /// writing. Only the colour changes; each object keeps its alpha. A field
    /// that is not a colour is ignored.
    pub fn preview_style_hsv(&mut self, field: StyleField, hue: f64, saturation: f64, value: f64) {
        let color = hsv_to_rgb(hue, saturation, value);
        if !self.style.is_active() {
            // The old colours are those of the selection before this drag changes anything.
            self.refresh_colour_old();
        }
        let edit = match field {
            StyleField::StrokeColor => StyleEdit::StrokeColor(color),
            StyleField::FillColor => StyleEdit::FillColor(color),
            _ => return,
        };
        self.preview_style_edit(edit);
    }

    pub(super) fn preview_style_edit(&mut self, edit: StyleEdit) {
        // The objects are fixed by the first tick of a drag; later ticks skip
        // reading the document for them.
        let ids = if self.style.is_active() {
            Vec::new()
        } else {
            self.recording(Self::write_new_text_for_style);
            self.edit_ids(&edit)
        };
        if self.style.is_active() || !ids.is_empty() {
            self.style.preview(&ids, edit);
        }
    }

    /// The release (or key-up): writes the previewed edit as one commit to the
    /// objects the drag started on. Writes nothing after Escape. Like a typed edit it notes the
    /// clones it left alone (`specs/0057-clone-overrides` criterion 18).
    pub fn commit_style_preview(&mut self) {
        self.drop_pattern_preview_over_limit();
        // A picker or hue drag that ended in a colour enters the colour history on release
        // (`specs/0022-color-management` criterion 7); every other gesture records nothing.
        let colour = self
            .style
            .pending_edit()
            .and_then(Self::colour_side_of_edit)
            .map(|side| (side, self.colour_column_at(side, false)));
        self.recording(|this| {
            // The commit also ends a gesture that Escape cancelled, so it always runs.
            let pending = this.style.is_active();
            let edit = this.style.pending_edit().cloned();
            let wrote = this.style.commit(&this.document).is_ok() && pending;
            this.commit_background_preview();
            this.follow_edited_style();
            this.note_skipped_clones(wrote);
            if let Some(edit) = edit {
                this.note_skipped_single_line(&edit, wrote);
            }
        });
        if let Some((side, before)) = colour {
            self.record_colour_commit(side, &before);
        }
    }

    /// Escape during a panel drag: the objects return to their committed
    /// style and the release then writes nothing.
    pub fn cancel_style_preview(&mut self) {
        self.style.cancel();
    }

    /// A tick of a value field drag (`specs/0017-style-panel-rework` criteria
    /// 36 to 47): the field's scale maps position `p` (`0` to `1`) to a value,
    /// rounded to `grid`; it is shown without writing. The gesture ends with
    /// [`Session::commit_style_preview`] or [`Session::cancel_style_preview`].
    pub fn preview_value_field(&mut self, field: ValueField, p: f64, grid: Grid) {
        // A tick that is not a number shows and writes nothing.
        if !p.is_finite() {
            return;
        }
        let scale = field.scale();
        // A click sends a position on the track; a drag past the end of the field sends more, and
        // the continued curve gives the larger values (`0047` criterion 59).
        let value = scale.round(scale.value_at_drag(p), grid);
        self.preview_style_edit(field.edit(value));
    }

    /// An arrow key on a value field (criterion 43): `steps` steps from the
    /// shown value on `grid`, previewed; the key-up commits. Does nothing while
    /// the edited objects differ (criterion 44) or when there is nothing to edit.
    pub fn step_value_field(&mut self, field: ValueField, steps: i32, grid: Grid) {
        let Some(state) = self.style_panel_state() else {
            return;
        };
        let Some(shown) = state.value_of(field) else {
            return;
        };
        self.preview_style_edit(field.edit(field.scale().step(shown, steps, grid)));
    }

    /// The reset icon or `Ctrl+Backspace` (criterion 61): every edited object
    /// takes the field's default, one commit. Writes nothing when the value
    /// already is the default; `false` when there is nothing to edit.
    pub fn reset_value_field(&mut self, field: ValueField) -> bool {
        self.apply_style_edit(&field.reset_edit())
    }

    /// The objects `edit` goes to (the rule lives in `StyleScope::targets`).
    fn edit_ids(&self, edit: &StyleEdit) -> Vec<NodeId> {
        self.style_scope().targets(&self.objects(), edit)
    }

    /// A marker slot choice (`specs/0018-stroke-markers` criteria 1 and 22):
    /// one commit to the paths of the scope.
    pub fn set_marker_shape(&mut self, slot: MarkerSlot, shape: MarkerShape) {
        let edit = match slot {
            MarkerSlot::Start => StyleEdit::MarkerStart(shape),
            MarkerSlot::Mid => StyleEdit::MarkerMid(shape),
            MarkerSlot::End => StyleEdit::MarkerEnd(shape),
        };
        self.apply_style_edit(&edit);
    }

    /// The Place group (criterion 2): one commit to the paths of the scope.
    pub fn set_marker_place(&mut self, place: MarkerPlace) {
        self.apply_style_edit(&StyleEdit::MarkerPlace(place));
    }

    /// The stroke Paint switch (criterion 5): one commit.
    pub fn set_stroke_paint(&mut self, on: bool) {
        self.apply_style_edit(&StyleEdit::StrokeEnabled(on));
    }

    /// A Dash preset button: one commit.
    pub fn set_stroke_dash(&mut self, choice: DashChoice) {
        self.apply_style_edit(&StyleEdit::StrokeDash(choice.pattern()));
    }

    /// Enter or Tab in the pattern line: one commit, `Ok(false)` when there is
    /// nothing to edit.
    ///
    /// # Errors
    /// [`StyleEntryError::Dash`] for text that is no pattern; nothing is
    /// written and the line stays open.
    pub fn set_stroke_dash_text(&mut self, text: &str) -> Result<bool, StyleEntryError> {
        let pattern = parse_dash_text(text)?;
        Ok(self.apply_style_edit(&StyleEdit::StrokeDash(pattern)))
    }

    /// The Fit dashes to corners switch (`specs/0180-dash-corners` criteria 1 and 14): one commit
    /// to the strokes of the scope that have a pattern.
    pub fn set_stroke_dash_fit(&mut self, on: bool) {
        self.apply_style_edit(&StyleEdit::StrokeDashFit(on));
    }

    /// The Join toggle group: one commit.
    pub fn set_stroke_join(&mut self, join: LineJoin) {
        self.apply_style_edit(&StyleEdit::StrokeJoin(join));
    }

    /// The Cap toggle group: one commit.
    pub fn set_stroke_cap(&mut self, cap: LineCap) {
        self.apply_style_edit(&StyleEdit::StrokeCap(cap));
    }

    /// The fill Paint switch (criterion 13): one commit. The stored colour and
    /// opacity stay.
    pub fn set_fill_paint(&mut self, on: bool) {
        self.apply_style_edit(&StyleEdit::FillEnabled(on));
    }

    /// Writes `edit` to every edited object in one commit. `false` when there
    /// is nothing to edit or the document refused it.
    pub(super) fn apply_style_edit(&mut self, edit: &StyleEdit) -> bool {
        self.apply_style_edit_linked(edit, None)
    }

    /// [`Session::apply_style_edit`] that also writes a thread link on a paint of every edited
    /// object, in the same commit and the same undo step (`specs/0022-color-management`
    /// criterion 77).
    pub(super) fn apply_style_edit_linked(
        &mut self,
        edit: &StyleEdit,
        link: Option<(
            curvyo_document_core::ThreadPaint,
            &curvyo_document_core::ThreadLink,
        )>,
    ) -> bool {
        self.recording(|this| -> bool {
            this.flush_style_preview();
            this.write_new_text_for_style();
            let ids = this.edit_ids(edit);
            let wrote =
                !ids.is_empty() && this.document.edit_style_linked(&ids, edit, link).is_ok();
            this.follow_edited_style();
            this.note_skipped_clones(wrote);
            this.note_skipped_single_line(edit, wrote);
            wrote
        })
    }
}
