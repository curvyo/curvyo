//! `Session`'s glue for text edit mode (`specs/0074-text-objects` criteria 2 to 10): entering and
//! leaving it, the input sink's messages, and what the canvas draws for the edited text. The
//! rules live in `curvyo-ui-core` (`TextEdit`, `edit_geometry`), the engine in `curvyo-text-core`;
//! the Text bar and Fonts tab are `text_bar.rs`, Object to path `text_path.rs`.

use std::borrow::Cow;

use curvyo_document_core::{
    Affine, FontRef, Length, NodeId, ObjectSnapshot, Point, TextAlign, TextChars, TextLayoutValues,
    TextSnapshot, Vec2, ViewTransform,
};
use curvyo_render_core::{DrawList, TextEditOverlay, build_text_edit_overlay};
use curvyo_text_core::{Mm, TextLayout};
use curvyo_ui_core::{
    FaceMatch, Finished, InputOutcome, TextEdit, TextInput, edit_geometry, line_box_contains,
    nearest_boundary,
};

use super::{Session, Tool};

/// The size of the very first text (criterion 14).
const FIRST_TEXT_SIZE_MM: f64 = 10.0;

/// The id a new text is drawn under until it exists.
pub(super) const NEW_TEXT_ID: NodeId = curvyo_document_core::UNCREATED_TEXT_ID;

/// The Text tool's session state.
#[derive(Debug, Default)]
pub(super) struct TextState {
    /// Edit mode.
    pub(super) edit: Option<TextEdit>,
    /// The face for the next new text, once set (criteria 13, 14).
    pub(super) next_font: Option<FontRef>,
    /// The size for the next new text, once set.
    pub(super) next_size: Option<Length>,
    /// A press inside the edited text selects while the button is held: its fixed end.
    pub(super) drag_anchor: Option<usize>,
    /// A pick or Style press whose faces are loading: applied when they arrive.
    pub(super) pending_pick: Option<super::text_style::PendingPick>,
    /// The Size field's live value while an arrow key is held (UX notes §3), drawn, not
    /// written.
    pub(super) size_preview: Option<Length>,
    /// The alignment of the next new text (`specs/0079-text-layout-controls` criterion 33).
    pub(super) next_align: TextAlign,
    /// The writing mode and glyph orientation of the next new text (criterion 33).
    pub(super) next_writing_mode: curvyo_document_core::TextWritingMode,
    /// See `next_writing_mode`.
    pub(super) next_orientation: curvyo_document_core::TextGlyphOrientation,
    /// A layout field's live value during a drag or a held arrow key: the field and its value in
    /// mm or degrees (`None`: Line spacing Auto), drawn on the subject texts, not written; and the
    /// subject it was started on, without which it counts as dropped (UX notes §5).
    pub(super) layout_preview: Option<(curvyo_ui_core::LayoutField, Option<f64>, Vec<NodeId>)>,
    /// The notice of a typed or pasted text cut at the limit, until the host takes it.
    pub(super) limited: bool,
    /// The caret's blink phase is off (the host blinks it, UX notes §2).
    pub(super) caret_hidden: bool,
    /// Edit mode ended and its text could not be written, until the host takes the notice.
    pub(super) write_failed: bool,
}

impl Session {
    /// The caret's blink phase, set by the host: on while typing and for 500 ms after, then
    /// 530 ms on and off; always on with reduced motion; off without window focus.
    pub fn set_text_caret_on(&mut self, on: bool) {
        self.text.caret_hidden = !on;
    }

    pub(crate) const fn text_caret_on(&self) -> bool {
        !self.text.caret_hidden
    }

    /// Whether a text is in edit mode.
    #[must_use]
    pub fn text_editing(&self) -> bool {
        self.text.edit.is_some()
    }

    /// The face of the next new text: the last one set, else the included sans Regular.
    pub(super) fn next_text_font(&self) -> Option<FontRef> {
        self.text.next_font.clone().or_else(|| {
            self.fonts
                .fallback(curvyo_document_core::FontKind::Outline)
                .map(|(_, font)| font)
        })
    }

    pub(super) fn next_text_size(&self) -> Length {
        self.text
            .next_size
            .unwrap_or(Length::from_mm(FIRST_TEXT_SIZE_MM))
    }

    /// The face `font` is drawn in: its own, or the substitute for a missing one; `None` while
    /// it loads.
    pub(super) fn face_of(&self, font: &FontRef) -> Option<&curvyo_text_core::Face> {
        let key = match self.fonts.resolve(font) {
            FaceMatch::Face(key) => key,
            FaceMatch::Missing => self.fonts.fallback(font.kind)?.0,
            FaceMatch::NeedsLoad(_) => return None,
        };
        self.fonts.face(&key)
    }

    /// The engine's layout of `string` in `font` at `size` with the layout values `layout` (the
    /// substitute for a missing face); `None` while the face loads.
    pub(super) fn layout_of(
        &self,
        font: &FontRef,
        size: Length,
        (layout, chars): (&TextLayoutValues, &TextChars),
        string: &str,
    ) -> Option<TextLayout> {
        let options = curvyo_ui_core::layout_options(size, layout, chars);
        curvyo_text_core::layout(self.face_of(font)?, string, Mm(size.as_mm()), &options).ok()
    }

    /// The layout values of the edited text as drawn now: its own, with a layout field's live
    /// value applied.
    pub(super) fn edit_layout(&self, edit: &TextEdit) -> TextLayoutValues {
        self.previewed_layout(edit.size, &edit.layout)
    }

    /// The topmost pickable text whose line box holds `point` (criterion 25).
    pub(super) fn text_at(&self, point: Point) -> Option<TextSnapshot> {
        let tolerance = self.object_tolerance().as_mm();
        // A text out of context is empty canvas to the Text tool (`specs/0106` criterion 10).
        self.edit_targets()
            .iter()
            .rev()
            .find_map(|object| match object {
                ObjectSnapshot::Text(text) if line_box_contains(text, point, tolerance) => {
                    Some((**text).clone())
                }
                _ => None,
            })
    }

    /// The caret position of `text` nearest to the document point `point`.
    fn caret_near(&self, text: &TextSnapshot, point: Point) -> usize {
        if let Some(caret) = self.caret_on_path(text, point) {
            return caret;
        }
        let Some(inverse) = text.placement.inverse() else {
            return text.string.len();
        };
        let local = inverse.apply_point(point);
        self.layout_of(
            &text.font,
            text.size,
            (&text.layout, &text.chars),
            &text.string,
        )
        .map_or(text.string.len(), |layout| nearest_boundary(&layout, local))
    }

    /// Starts edit mode on the text `id` in the Text tool: the caret nearest to `point`, or at the
    /// end of the string without one (criterion 10, the Enter entry).
    pub(super) fn edit_text_at(&mut self, id: NodeId, point: Option<Point>) {
        self.finish_text_edit_inner();
        let Some(text) = self.document.text(id) else {
            return;
        };
        let caret = point.map_or(text.string.len(), |p| self.caret_near(&text, p));
        // Opened from the keyboard, a text Recognise text guessed letters in has the first of
        // them selected (`specs/0088-trace-recognition` criterion 7).
        let guessed = if point.is_none() {
            self.first_guessed_range(id)
        } else {
            None
        };
        self.tool = Tool::Text;
        self.selection.select_single(id);
        let mut edit = TextEdit::existing(&text, caret);
        if let Some(range) = guessed {
            edit.apply(
                TextInput::Select {
                    anchor: range.start,
                    caret: range.end,
                },
                None,
            );
        }
        self.text.edit = Some(edit);
    }

    /// Starts edit mode on a new text whose first baseline starts at `point` (criterion 2).
    pub(super) fn start_new_text(&mut self, point: Point) {
        let Some(font) = self.next_text_font() else {
            return;
        };
        self.selection.clear();
        let style = new_text_style(&font);
        let mut edit = TextEdit::new_text(
            font,
            self.next_text_size(),
            Affine::translation(Vec2::new(point.x, point.y)),
            style,
        );
        edit.layout.align = self.text.next_align;
        edit.layout.writing_mode = self.text.next_writing_mode;
        edit.layout.orientation = self.text.next_orientation;
        self.text.edit = Some(edit);
    }

    /// Ends edit mode and writes its one step (criteria 7, 8). The written text is selected.
    pub(super) fn finish_text_edit_inner(&mut self) -> bool {
        let Some(edit) = self.text.edit.take() else {
            return false;
        };
        // The edit a handwriting conversion started returns to the Handwriting mode
        // (`0158` slice 6 criterion 11).
        if let Some(tool) = self.pencil.write.resume.take()
            && self.pencil.write.on
        {
            self.tool = tool;
        }
        self.text.drag_anchor = None;
        match edit.finish(&self.document) {
            Ok(Finished::Created(id) | Finished::Edited(id)) => self.selection.select_single(id),
            Ok(Finished::Nothing) => {
                if let curvyo_ui_core::EditTarget::Existing(id) = edit.target() {
                    self.selection.select_single(id);
                }
            }
            Ok(Finished::Removed(_)) => {
                self.selection.clear();
                // "2 text clones became texts." when the emptied text was a source (lead
                // decision 1, `0080` criterion 41).
                self.text_path.notice = self.text_clones_unlinked_sentence();
            }
            // The node went meanwhile (a peer removed it): what was typed is kept as a new text,
            // and a write that still fails is said, never dropped silently.
            Err(_) => {
                let kept = (!edit.string().is_empty())
                    .then(|| {
                        self.document
                            .create_text_styled(
                                edit.string(),
                                &edit.font,
                                edit.size,
                                edit.placement,
                                &edit.layout,
                                &curvyo_document_core::TextChars::default(),
                                &edit.style,
                            )
                            .ok()
                    })
                    .flatten();
                if let Some(id) = kept {
                    self.selection.select_single(id);
                } else {
                    self.selection.clear();
                    self.text.write_failed = !edit.string().is_empty();
                }
            }
        }
        true
    }

    /// Takes the notice that edit mode ended without its text being written.
    pub fn take_text_write_failed(&mut self) -> bool {
        std::mem::take(&mut self.text.write_failed)
    }

    /// Ends edit mode (Escape, a click outside, a tool switch): one step "Add text" or "Edit
    /// text", or none. Returns whether edit mode was on.
    pub fn finish_text_edit(&mut self) -> bool {
        self.recording_unguarded(Self::finish_text_edit_inner)
    }

    /// Writes the session as its step and edit mode goes on (a Save in edit mode, UX notes §2).
    pub fn checkpoint_text_edit(&mut self) {
        self.recording_unguarded(Self::checkpoint_text_edit_inner);
    }

    /// [`Session::checkpoint_text_edit`] inside a command that records.
    pub(super) fn checkpoint_text_edit_inner(&mut self) {
        let Some(caret) = self.text.edit.as_ref().map(TextEdit::caret) else {
            return;
        };
        // An emptied text stays in edit mode, unwritten, until edit mode ends (lead decision
        // 1 of `0080` slice 2): a Save never removes it.
        if self
            .text
            .edit
            .as_ref()
            .is_some_and(|e| e.string().is_empty())
        {
            return;
        }
        self.finish_text_edit_inner();
        if let Some(&id) = self.selection.ids().first()
            && let Some(text) = self.document.text(id)
        {
            self.text.edit = Some(TextEdit::existing(&text, caret));
        }
    }

    /// A press with the Text tool: inside the edited text it places the caret; elsewhere it ends
    /// edit mode and edits the text under the pointer, or starts a new one there (criteria 2, 7,
    /// 10). A drag acts as a click at the press point.
    pub(super) fn text_pointer_down(&mut self, point: Point, shift: bool) {
        if let Some(caret) = self.caret_in_edited(point) {
            let input = if shift {
                let anchor = self
                    .text
                    .edit
                    .as_ref()
                    .map_or(caret, |e| e.selection().start);
                TextInput::Select { anchor, caret }
            } else {
                TextInput::Select {
                    anchor: caret,
                    caret,
                }
            };
            self.text_input(input);
            self.text.drag_anchor = self
                .text
                .edit
                .as_ref()
                .map(|e| if shift { e.selection().start } else { caret });
            return;
        }
        if self.handwriting_press_beside(point) {
            return;
        }
        self.finish_text_edit_inner();
        if let Some(text) = self.text_at(point) {
            self.edit_text_at(text.id, Some(point));
        } else {
            self.start_new_text(point);
        }
    }

    /// The caret position in the edited text nearest to `point` when `point` is inside its line
    /// box.
    pub(super) fn caret_in_edited(&self, point: Point) -> Option<usize> {
        let edit = self.text.edit.as_ref()?;
        let snapshot = self.laid_out_edit()?;
        let tolerance = self.object_tolerance().as_mm();
        if !line_box_contains(&snapshot, point, tolerance) {
            return None;
        }
        if let Some(caret) = self.caret_on_path(&snapshot, point) {
            return Some(caret);
        }
        let local = edit.placement.inverse()?.apply_point(point);
        self.layout_of(
            &edit.font,
            edit.size,
            (&self.edit_layout(edit), &edit.chars()),
            edit.string(),
        )
        .map(|layout| nearest_boundary(&layout, local))
    }

    /// The pointer moved with the Text tool: a held press in the edited text extends the
    /// selection; otherwise the text under the pointer shows its hover box.
    pub(super) fn text_pointer_move(&mut self, point: Point) {
        if self.button_down
            && let Some(anchor) = self.text.drag_anchor
            && let Some(edit) = self.text.edit.as_ref()
        {
            let local = edit.placement.inverse().map(|i| i.apply_point(point));
            let on_path = self
                .laid_out_edit()
                .and_then(|snapshot| self.caret_on_path(&snapshot, point));
            let caret = on_path.or_else(|| {
                local.and_then(|local| {
                    self.layout_of(
                        &edit.font,
                        edit.size,
                        (&self.edit_layout(edit), &edit.chars()),
                        edit.string(),
                    )
                    .map(|l| nearest_boundary(&l, local))
                })
            });
            if let Some(caret) = caret {
                self.text_input(TextInput::Select { anchor, caret });
            }
            return;
        }
        let editing = self.text.edit.as_ref().and_then(edit_id);
        self.hovered_object = self
            .text_at(point)
            .map(|text| text.id)
            .filter(|id| Some(*id) != editing);
    }

    /// The release ends a selecting drag.
    pub(super) fn text_pointer_up(&mut self) {
        self.text.drag_anchor = None;
    }

    /// A double-click in the edited text selects the word under it (UX notes §2).
    pub(super) fn text_double_click(&mut self, point: Point) {
        let Some(caret) = self.caret_in_edited(point) else {
            return;
        };
        let Some(string) = self.text.edit.as_ref().map(|e| e.string().to_owned()) else {
            return;
        };
        let is_word = |c: char| c.is_alphanumeric();
        let start = string[..caret]
            .char_indices()
            .rev()
            .find(|(_, c)| !is_word(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let end = string[caret..]
            .char_indices()
            .find(|(_, c)| !is_word(*c))
            .map_or(string.len(), |(i, _)| caret + i);
        self.text_input(TextInput::Select {
            anchor: start,
            caret: end,
        });
    }

    /// Enter on the canvas (UX notes §2, keyboard entry): one selected text opens for editing
    /// with the caret at its end; in the Text tool with nothing selected a new text starts at the
    /// pointer, or the viewport centre when the pointer is not over the canvas. Returns whether
    /// it acted.
    pub(super) fn text_enter(&mut self) -> bool {
        if let [id] = self.selection.ids()
            && self.document.text(*id).is_some()
        {
            let id = *id;
            self.edit_text_at(id, None);
            return true;
        }
        if self.tool == Tool::Text && self.selection.is_empty() {
            let point = self
                .pointer_position
                .unwrap_or_else(|| self.viewport_centre());
            self.start_new_text(point);
            return self.text.edit.is_some();
        }
        false
    }

    /// One message of the input sink (criteria 3, 9, 31). Nothing is written to the document.
    pub fn text_input(&mut self, input: TextInput) -> InputOutcome {
        let layout = self.text.edit.as_ref().and_then(|edit| {
            self.layout_of(
                &edit.font,
                edit.size,
                (&self.edit_layout(edit), &edit.chars()),
                edit.string(),
            )
        });
        let undo = matches!(input, TextInput::Undo);
        let Some(edit) = self.text.edit.as_mut() else {
            return InputOutcome::default();
        };
        let outcome = edit.apply(input, layout.as_ref());
        if outcome.limited {
            self.text.limited = true;
        }
        // In the edit a handwriting conversion opened, Undo with nothing typed ends the edit and
        // undoes the conversion (`0158` slice 6 criterion 12, UX 15.6).
        if undo && !outcome.changed && self.pencil.write.resume.is_some() {
            self.finish_text_edit();
            let _ = self.undo();
            return InputOutcome {
                changed: true,
                ..outcome
            };
        }
        outcome
    }

    /// Takes the notice "A text holds at most 10000 characters." (criterion 31).
    pub fn take_text_limit_notice(&mut self) -> bool {
        std::mem::take(&mut self.text.limited)
    }

    /// The selected characters, for Copy.
    #[must_use]
    pub fn text_selected(&self) -> String {
        self.text
            .edit
            .as_ref()
            .map(|edit| edit.selected_text().to_owned())
            .unwrap_or_default()
    }

    /// The edited string and its selection as Unicode scalar positions, which the hidden
    /// textarea mirrors for screen readers and IMEs (UX notes §2).
    #[must_use]
    pub fn text_sink_state(&self) -> Option<(String, usize, usize)> {
        let edit = self.text.edit.as_ref()?;
        let string = edit.string();
        let chars = |byte: usize| string[..byte].chars().count();
        let selection = edit.selection();
        Some((
            string.to_owned(),
            chars(selection.start),
            chars(selection.end),
        ))
    }

    /// The edited text as drawn now: the session's string in its face, laid out.
    pub(super) fn laid_out_edit(&self) -> Option<TextSnapshot> {
        let edit = self.text.edit.as_ref()?;
        let mut snapshot = edit.snapshot(edit_id(edit).unwrap_or(NEW_TEXT_ID));
        if let Some(size) = self.text.size_preview {
            snapshot.size = size;
        }
        snapshot.layout = self.edit_layout(edit);
        snapshot.chars = self.previewed_chars(&snapshot);
        snapshot.outline = self.fonts.lay_out(&snapshot).map(std::sync::Arc::new);
        Some(snapshot)
    }

    /// `objects` with the edited text drawn as the session has it (criterion 3: each character
    /// in the next frame) and the Size field's live value applied.
    pub(super) fn with_text_edit<'a>(
        &self,
        objects: Cow<'a, [ObjectSnapshot]>,
    ) -> Cow<'a, [ObjectSnapshot]> {
        let edited = self.laid_out_edit();
        let preview = self.text.size_preview;
        let previewing = preview.is_some() || self.live_layout_preview().is_some();
        if edited.is_none() && !previewing {
            return objects;
        }
        let mut objects = objects.into_owned();
        if let Some(edited) = &edited {
            // The source and its text clones show the edit in the same frame (`0080` criterion
            // 38).
            self.show_edit_on_members(&mut objects, edited);
        }
        if previewing {
            for object in &mut objects {
                if let ObjectSnapshot::Text(text) = object
                    && self.selection.ids().contains(&text.id)
                {
                    let mut shown = (**text).clone();
                    if let Some(size) = preview {
                        shown.size = size;
                    }
                    shown.layout = self.previewed_layout(shown.size, &shown.layout);
                    shown.chars = self.previewed_chars(&shown);
                    shown.outline = self.fonts.lay_out(&shown).map(std::sync::Arc::new);
                    **text = shown;
                }
            }
        }
        if let Some(edited) = edited {
            match objects.iter_mut().find(|o| o.id() == edited.id) {
                Some(slot) => *slot = ObjectSnapshot::Text(Box::new(edited)),
                None => objects.push(ObjectSnapshot::Text(Box::new(edited))),
            }
        }
        Cow::Owned(objects)
    }

    /// The overlay of the text in edit mode: line box, selection, composition underline and the
    /// caret (`caret_on`: the blink phase, held by the host).
    pub(super) fn text_overlay_list(&self, view: ViewTransform, caret_on: bool) -> DrawList {
        let Some(edit) = self.text.edit.as_ref() else {
            return DrawList::default();
        };
        let (shown, preedit, caret) = edit.shown();
        let Some(layout) = self.layout_of(
            &edit.font,
            edit.size,
            (&self.edit_layout(edit), &edit.shown_chars()),
            &shown,
        ) else {
            return DrawList::default();
        };
        let selection = if preedit.is_some() {
            caret..caret
        } else {
            edit.selection()
        };
        let id = edit_id(edit).unwrap_or(NEW_TEXT_ID);
        // Along the carrier: the caret and the selection turn with their letters (`0080` criterion
        // 27).
        let mut shown_snapshot = edit.snapshot(id);
        shown_snapshot.layout = self.edit_layout(edit);
        let geometry = self
            .edit_geometry_on_path(&shown_snapshot, caret, &selection, preedit.as_ref())
            .unwrap_or_else(|| {
                edit_geometry(&layout, edit.placement, caret, &selection, preedit.as_ref())
            });
        build_text_edit_overlay(
            view,
            &TextEditOverlay {
                id: Some(id),
                line_box: (!shown.is_empty()).then_some(geometry.line_box),
                caret: geometry.caret.filter(|_| caret_on),
                selection: geometry.selection,
                preedit: geometry.preedit,
                device_pixel_ratio: self.device_pixel_ratio,
            },
        )
    }

    /// The caret's screen point, where the hidden textarea sits so the IME's candidate window
    /// opens next to it (ADR 0020 §5).
    #[must_use]
    pub fn text_caret_screen_point(&self) -> Option<(f64, f64)> {
        let edit = self.text.edit.as_ref()?;
        let (shown, preedit, caret) = edit.shown();
        let layout = self.layout_of(
            &edit.font,
            edit.size,
            (&self.edit_layout(edit), &edit.shown_chars()),
            &shown,
        )?;
        let snapshot = edit.snapshot(edit_id(edit).unwrap_or(NEW_TEXT_ID));
        let geometry = self
            .edit_geometry_on_path(&snapshot, caret, &(caret..caret), preedit.as_ref())
            .unwrap_or_else(|| {
                edit_geometry(
                    &layout,
                    edit.placement,
                    caret,
                    &(caret..caret),
                    preedit.as_ref(),
                )
            });
        let [_, bottom] = geometry.caret?;
        Some(self.view().document_to_screen(bottom))
    }

    /// The point the viewport is centred on, in the document.
    pub(super) fn viewport_centre(&self) -> Point {
        let (width, height) = self.viewport.canvas_size();
        self.view().screen_to_document(width / 2.0, height / 2.0)
    }
}

/// The node of an edited existing text.
pub(super) fn edit_id(edit: &TextEdit) -> Option<NodeId> {
    match edit.target() {
        curvyo_ui_core::EditTarget::Existing(id) => Some(id),
        curvyo_ui_core::EditTarget::New => None,
    }
}

/// The paint of a text made with the Text tool: filled black, no stroke (`specs/0074` criterion
/// 34). Nothing remembers a last-used paint for new objects, so this is the only rule. A
/// single-line face is drawn by its stroke (`0076` criterion 9), so its fill stays off
/// (Proposal: a filled open stroke is no text).
pub(super) fn new_text_style(font: &curvyo_document_core::FontRef) -> curvyo_document_core::Style {
    let mut style = curvyo_document_core::Style::default();
    style.fill.enabled = !font.kind.is_single_line();
    style.stroke.enabled = false;
    style
}
