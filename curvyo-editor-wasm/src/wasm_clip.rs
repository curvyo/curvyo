//! Clip groups' `wasm-bindgen` surface (`specs/0067-clipping` slice 1): what the Clip group of the
//! Select bar shows and its two commands. A further `impl WasmSession` block; every method a
//! pass-through to `Session`, which holds the rules and the sentences of the notices.

use wasm_bindgen::prelude::*;

use crate::session::ClipResult;
use crate::wasm_api::WasmSession;

/// What the Clip group shows (UX notes 2.3): whether each button is lit, Set clip's muted
/// tooltip line, and whether the selection holds a clip group (the refusals of the Boolean, Path
/// and Offset commands then name Release clip, criterion 17).
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct ClipAvailabilityView {
    /// Two or more objects of the context are selected.
    pub set_clip: bool,
    /// The selection holds a clip group.
    pub release_clip: bool,
    /// Set clip's muted tooltip line.
    #[wasm_bindgen(getter_with_clone)]
    pub note: String,
    /// The selection holds a clip group.
    pub holds_clip_group: bool,
}

/// What a Set clip or Release clip did: `kind` is `"ignored"`, `"clipped"`, `"released"` or
/// `"refused"`, and `notice` the refusal's sentence (empty otherwise).
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct ClipResultView {
    /// The outcome code.
    #[wasm_bindgen(getter_with_clone)]
    pub kind: String,
    /// The one-line notice.
    #[wasm_bindgen(getter_with_clone)]
    pub notice: String,
}

impl From<ClipResult> for ClipResultView {
    fn from(result: ClipResult) -> Self {
        Self {
            kind: result.code().to_owned(),
            notice: result.notice,
        }
    }
}

#[wasm_bindgen]
impl WasmSession {
    /// What the Clip group of the Select bar shows. Call it with every other state read.
    #[must_use]
    pub fn clip_availability(&self) -> ClipAvailabilityView {
        let availability = self.session.clip_availability();
        ClipAvailabilityView {
            set_clip: availability.set_clip,
            release_clip: availability.release_clip,
            note: availability.note.text().to_owned(),
            holds_clip_group: availability.holds_clip_group,
        }
    }

    /// Makes the topmost selected object the clip of the others, in one commit.
    pub fn set_clip_selection(&mut self) -> ClipResultView {
        self.session.set_clip_selection().into()
    }

    /// Releases every selected clip group, in one commit.
    pub fn release_clip_selection(&mut self) -> ClipResultView {
        self.session.release_clip_selection().into()
    }

    /// One character per entered level, outermost first: `1` for a clip group, `0` for a group
    /// (the crumbs of "Open groups", UX notes 3.2).
    #[must_use]
    pub fn context_clip_levels(&self) -> String {
        self.session
            .context_clip_levels()
            .into_iter()
            .map(|clip| if clip { '1' } else { '0' })
            .collect()
    }

    /// Whether the document holds a clip group: the Export SVG… tooltip then adds its line
    /// (UX notes 5.1).
    #[must_use]
    pub fn document_has_clip_groups(&self) -> bool {
        self.session.document_has_clip_groups()
    }
}
