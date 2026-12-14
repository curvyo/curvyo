//! Ctrl+C, Ctrl+V and Ctrl+D of objects on the session (`specs/0175-editing-basics` criteria 2 to
//! 12, ADR 0113 decisions 2 to 4): what a copy takes, what a paste writes and which refusals
//! come first. The key table decides whether a key acts; this file carries it out.

use curvyo_document_core::{ImportError, NodeId, ObjectSnapshot, PasteTarget, Point, Vec2};
use curvyo_ui_core::{
    DUPLICATE_FAILED_NOTICE, PASTE_FAILED_NOTICE, PASTE_TOO_BIG_NOTICE, PasteRank, PasteSource,
    READ_ONLY_GROUP_PASTE_NOTICE, SkippedBy, all_skipped_notice, clipboard_skipped_notice,
    copied_announcement, duplicated_announcement, pasted_announcement, pick_paste_source,
    target_refusal_notice,
};

use super::clipboard::{ClipboardLink, ClipboardNotice, ObjectCopy, SharedClipboard};
use super::keys::{KeyHint, KeyOutcome};
use super::library_import::joint_box;
use super::{Session, Tool};

/// The sentence of a Pen with an unfinished path (`0050` criterion 53).
pub(super) const FINISH_PEN: &str = "Finish the path (Enter) or cancel it (Esc) first.";

/// The selection split into what a key may act on and what it skips.
struct Units {
    usable: Vec<NodeId>,
    locked: usize,
    hidden: usize,
}

impl Session {
    /// Puts this session on the clipboard of its window. Every session a window opens gets the
    /// same one, so a copy survives a document switch (criterion 7).
    pub fn use_clipboard(&mut self, shared: SharedClipboard) {
        self.clip = ClipboardLink::on(shared);
    }

    /// The marker the page generated for the next object copy: `curvyo-copy:` and 16 hex digits.
    pub fn set_copy_marker(&mut self, marker: &str) {
        self.clip.copy_marker = Some(marker.to_owned());
    }

    /// The marker of the copy the window holds, empty for none.
    #[must_use]
    pub fn clipboard_marker(&self) -> String {
        self.clip.shared.held_marker().unwrap_or_default()
    }

    /// Whether the window's clipboard holds copied nodes (not objects, not nothing); read-only.
    #[must_use]
    pub fn clipboard_holds_nodes(&self) -> bool {
        self.clip.shared.nodes().is_some()
    }

    /// Forgets the held copy if it is still the one with `marker` (a rejected marker write).
    pub fn clipboard_forget(&mut self, marker: &str) {
        self.clip.shared.forget(marker);
    }

    /// The notice the last clipboard action left, once, as JSON `{"kind","text","announce"}`;
    /// empty for none. `kind` is `"status"`, `"hint"` or `"refusal"`.
    pub fn take_clipboard_notice(&mut self) -> String {
        self.clip.notice.take().map_or_else(String::new, |notice| {
            serde_json::json!({
                "kind": notice.kind,
                "text": notice.text,
                "announce": notice.announce,
            })
            .to_string()
        })
    }

    pub(super) fn say(
        &mut self,
        kind: &'static str,
        text: impl Into<String>,
        announce: impl Into<String>,
    ) {
        self.clip.notice = Some(ClipboardNotice {
            kind,
            text: text.into(),
            announce: announce.into(),
        });
    }

    /// Whether `id` or a node holding it is locked or hidden.
    pub(super) fn inert(&self, id: NodeId) -> (bool, bool) {
        let (mut locked, mut hidden) = (false, false);
        let mut current = Some(id);
        for _ in 0..64 {
            let Some(node) = current else { break };
            if let Some(registers) = self.document.node_registers(node) {
                locked |= registers.locked;
                hidden |= !registers.visible;
            }
            current = self.document.parent_node(node);
        }
        (locked, hidden)
    }

    /// The selected top-level units without the locked and hidden ones, which are counted.
    fn selected_usable(&self) -> Units {
        let mut units = Units {
            usable: Vec::new(),
            locked: 0,
            hidden: 0,
        };
        for id in self.selected_units() {
            match self.inert(id) {
                (true, _) => units.locked += 1,
                (false, true) => units.hidden += 1,
                (false, false) => units.usable.push(id),
            }
        }
        units
    }

    /// The refusal or hint of a selection with nothing to act on; `None` when something is left.
    fn nothing_to_do(&mut self, units: &Units, by: SkippedBy) -> Option<KeyOutcome> {
        if units.usable.is_empty() && units.locked + units.hidden == 0 {
            return Some(KeyOutcome::Hint(KeyHint::NothingSelected));
        }
        if units.usable.is_empty() {
            let text = all_skipped_notice(by, units.locked > 0, units.hidden > 0);
            self.say("refusal", text, "");
            return Some(match by {
                SkippedBy::Copy => KeyOutcome::CopyRefused,
                SkippedBy::Duplicate => KeyOutcome::Duplicated,
            });
        }
        None
    }

    /// The marker of the copy being made: the page's, else one the session makes.
    pub(super) fn next_copy_marker(&mut self) -> String {
        self.clip.made += 1;
        self.clip.copy_marker.take().unwrap_or_else(|| {
            format!(
                "curvyo-copy:{:016x}",
                (self.clip.token << 32) | self.clip.made
            )
        })
    }

    /// Ctrl+C: the selection's top-level units (locked and hidden left out and counted) are held
    /// as a snapshot; images alone are the `0087` picture copy (criterion 14).
    pub(super) fn copy_key(&mut self) -> KeyOutcome {
        if self.copies_nodes() {
            return self.copy_nodes_key();
        }
        let units = self.selected_usable();
        if let Some(outcome) = self.nothing_to_do(&units, SkippedBy::Copy) {
            return outcome;
        }
        let all_images = units
            .usable
            .iter()
            .all(|&id| matches!(self.document.object(id), Some(ObjectSnapshot::Image(_))));
        if all_images {
            // The last copy wins even if the PNG write fails (ADR 0113 decision 4).
            self.clip.shared.empty();
            return KeyOutcome::CopiedImage;
        }
        let placed = self.library_placed_members();
        let Ok(fragment) = self.document.extract_clipboard(&units.usable, &placed) else {
            self.say("refusal", "Could not copy. Nothing was copied.", "");
            return KeyOutcome::CopyRefused;
        };
        let marker = self.next_copy_marker();
        self.clip.shared.set(ObjectCopy {
            fragment,
            source_token: self.clip.token,
            source_corner: self.active_page().origin,
            marker,
            count: units.usable.len(),
        });
        let skipped = clipboard_skipped_notice(SkippedBy::Copy, units.locked, units.hidden);
        let announce = copied_announcement(units.usable.len());
        match skipped {
            Some(text) => self.say("status", text, announce),
            None => self.say("status", "", announce),
        }
        KeyOutcome::CopiedMarker
    }

    /// Ctrl+V or Ctrl+Shift+V passed the gate: the page keeps the default so the `paste` event
    /// comes, and [`Session::paste_held`] or the picture import answers it (ADR note E2).
    pub(super) fn paste_key(&mut self, as_new: bool) -> KeyOutcome {
        self.clip.armed = Some(as_new);
        KeyOutcome::PasteArmed
    }

    /// Which source a paste takes (ADR 0113 decision 4): `"held"` (the copy the clipboard text
    /// names), `"picture"` (the `0087` import) or `"nothing"`. `rank` is the best picture rank
    /// of the clipboard (`paste_rank`).
    #[must_use]
    pub fn paste_source(&self, clip_text: &str, rank: u8) -> String {
        // A view-only document takes no paste (ADR dqvc decision 3).
        if self.document.is_view_only() {
            return "nothing".to_owned();
        }
        let rank = match rank {
            2 => PasteRank::Image,
            1 => PasteRank::Refused,
            _ => PasteRank::None,
        };
        let held = self.clip.shared.held_marker();
        match pick_paste_source(clip_text, held.as_deref(), rank) {
            PasteSource::Held => "held",
            PasteSource::Picture => "picture",
            PasteSource::Nothing => "nothing",
        }
        .to_owned()
    }

    /// Pastes the held copy at the active page: same place on the same page, the same offset from
    /// the page corner on another page or in another document; one step "Paste", the copies
    /// selected. Returns whether the document changed; a refusal writes nothing and leaves its
    /// notice for [`Session::take_clipboard_notice`].
    pub fn paste_held(&mut self) -> bool {
        if self.document.is_view_only() {
            return false;
        }
        let as_new = self.clip.armed.take().unwrap_or(false);
        let shared = self.clip.shared.clone();
        if let Some((copy, _)) = shared.nodes() {
            return self.paste_nodes(&copy, as_new);
        }
        shared
            .with_objects(|copy| self.paste_copy(copy, as_new))
            .unwrap_or(false)
    }

    /// The offset that puts the centre of `(low, high)` at the last known pointer position over
    /// the canvas (`specs/0175-editing-basics` addendum 2026-12-08, criterion A1); `None` when the
    /// pointer is not over the canvas.
    fn offset_to_pointer(&self, (low, high): (Point, Point)) -> Option<Vec2> {
        let pointer = self.pointer_position?;
        Some(Vec2::new(
            pointer.x - f64::midpoint(low.x, high.x),
            pointer.y - f64::midpoint(low.y, high.y),
        ))
    }

    /// The refusals of a paste, then the paste of `copy`; `in_place` (Ctrl+Shift+V) keeps the
    /// copied place, otherwise the copies are centred on the pointer.
    fn paste_copy(&mut self, copy: &ObjectCopy, in_place: bool) -> bool {
        if self.path_preview_held() {
            return false;
        }
        if self.pen_path_unfinished() {
            self.say("hint", FINISH_PEN, "");
            return false;
        }
        if self.in_read_only_group() {
            self.say("refusal", READ_ONLY_GROUP_PASTE_NOTICE, "");
            return false;
        }
        if let Some(refusal) = self.target_layer_refusal() {
            self.say("refusal", refusal, "");
            return false;
        }
        let page = self.active_page();
        let corner = page.origin;
        let page_offset = Vec2::new(
            corner.x - copy.source_corner.x,
            corner.y - copy.source_corner.y,
        );
        let offset = if in_place {
            page_offset
        } else {
            let source_box = joint_box(copy.fragment.source(), &copy.fragment.roots());
            self.offset_to_pointer(source_box).unwrap_or(page_offset)
        };
        let target = PasteTarget {
            page: &page.id,
            offset,
            same_source: copy.source_token == self.clip.token,
        };
        self.document.set_draw_parent(self.draw_parent(None));
        let result = self.recording_unguarded(|this| {
            this.document
                .paste_clipboard(&copy.fragment, target, &mut || this.minter.mint())
        });
        match result {
            Ok(report) => {
                let leaves: Vec<NodeId> = report
                    .roots
                    .iter()
                    .flat_map(|&root| self.document.leaves_of(root))
                    .collect();
                self.selection.set(&leaves);
                if self.tool == Tool::Node {
                    self.node.clear_selection();
                }
                self.say("status", "", pasted_announcement(copy.count));
                true
            }
            Err(error) => {
                let text = match error {
                    ImportError::SketchPage => {
                        curvyo_ui_core::library_index_text::SKETCH_PAGE_REFUSAL_TEXT
                    }
                    ImportError::ProjectFull => PASTE_TOO_BIG_NOTICE,
                    _ => PASTE_FAILED_NOTICE,
                };
                self.say("refusal", text, "");
                false
            }
        }
    }

    /// "The layer Cut is locked. Nothing was pasted." when the layer new objects go into is
    /// locked or hidden (criterion 9).
    pub(super) fn target_layer_refusal(&self) -> Option<String> {
        let layer = self.draw_parent(None)?;
        let registers = self.document.node_registers(layer)?;
        let state = if registers.locked {
            "locked"
        } else if !registers.visible {
            "hidden"
        } else {
            return None;
        };
        let name = registers.name.unwrap_or_else(|| "Layer".to_owned());
        Some(target_refusal_notice("layer", &name, state))
    }

    /// Ctrl+D: the selected units (locked and hidden left out and counted) are duplicated in
    /// place, one step "Duplicate", the copies selected, the clipboard untouched (criterion 4).
    pub(super) fn duplicate_key(&mut self) -> KeyOutcome {
        let units = self.selected_usable();
        if let Some(outcome) = self.nothing_to_do(&units, SkippedBy::Duplicate) {
            return outcome;
        }
        let offset = self
            .offset_to_pointer(joint_box(&self.document, &units.usable))
            .unwrap_or(Vec2::ZERO);
        let result =
            self.recording_unguarded(|this| this.duplicate_roots(&units.usable, false, offset));
        match result {
            Ok(_) => {
                if self.tool == Tool::Node {
                    // The Node tool then shows the copies' nodes, none selected.
                    self.node.clear_selection();
                }
                let announce = duplicated_announcement(units.usable.len());
                match clipboard_skipped_notice(SkippedBy::Duplicate, units.locked, units.hidden) {
                    Some(text) => self.say("status", text, announce),
                    None => self.say("status", "", announce),
                }
            }
            Err(()) => self.say("refusal", DUPLICATE_FAILED_NOTICE, ""),
        }
        KeyOutcome::Duplicated
    }
}
