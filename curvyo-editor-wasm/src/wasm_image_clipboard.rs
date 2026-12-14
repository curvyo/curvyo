//! The `wasm-bindgen` surface of Ctrl+C and Ctrl+V for images (`specs/0087-image-clipboard-and-drop`
//! criteria 1 to 16, `adrs.md` decisions 1 to 3): the chord gate, the copied pixels, the PNG the
//! worker encodes, which clipboard file a paste takes, and the notices.

use wasm_bindgen::prelude::*;

use crate::wasm_api::WasmSession;

/// The stored pixels Ctrl+C copies.
#[wasm_bindgen]
#[derive(Debug, Clone, Default)]
pub struct ImageCopyJs {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Straight-alpha RGBA8, top row first.
    #[wasm_bindgen(getter_with_clone)]
    pub rgba: Vec<u8>,
    /// The picture's fingerprint (`specs/0114` criterion 14): the page keeps it with `mask`.
    #[wasm_bindgen(getter_with_clone)]
    pub fingerprint: String,
    /// The image's trace mask as JSON, empty for none.
    #[wasm_bindgen(getter_with_clone)]
    pub mask: String,
}

#[wasm_bindgen]
impl WasmSession {
    /// Whether Ctrl+C and Ctrl+V may act on images now: not while the page reports it `blocked`,
    /// during a drag, with an entry open or while a text is edited (criteria 3 and 16).
    #[must_use]
    pub fn clipboard_allowed(&self, blocked: bool) -> bool {
        self.session.clipboard_allowed(blocked)
    }

    /// The topmost selected image's stored pixels, or `undefined` when the selection holds no
    /// image (criteria 12 and 13).
    #[must_use]
    pub fn image_copy(&mut self) -> Option<ImageCopyJs> {
        let copy = self.session.image_copy()?;
        Some(ImageCopyJs {
            width: copy.width,
            height: copy.height,
            rgba: copy.rgba,
            fingerprint: copy.fingerprint,
            mask: copy.mask,
        })
    }

    /// Puts this session on the window's clipboard: the page makes one [`WasmClipboard`] at
    /// start and gives it to every session it opens, so a copy survives a document switch
    /// (`specs/0175-editing-basics` criterion 7).
    pub fn use_clipboard(&mut self, clipboard: &WasmClipboard) {
        self.session.use_clipboard(clipboard.shared.clone());
    }

    /// The marker (`curvyo-copy:` and 16 hex digits) the next Ctrl+C of objects writes to the
    /// system clipboard; the page makes it with `crypto.getRandomValues` and passes it before the
    /// key (criterion 13).
    pub fn set_copy_marker(&mut self, marker: &str) {
        self.session.set_copy_marker(marker);
    }

    /// The marker of the copy the window holds, empty for none.
    #[must_use]
    pub fn clipboard_marker(&self) -> String {
        self.session.clipboard_marker()
    }

    /// Whether the window's clipboard holds copied nodes; read-only. The canvas menu shows
    /// Paste as new object only then (`specs/0178-canvas-context-menu` criterion 5).
    #[must_use]
    pub fn clipboard_holds_nodes(&self) -> bool {
        self.session.clipboard_holds_nodes()
    }

    /// Forgets the held copy if it is still the one with `marker`: its system clipboard write was
    /// rejected (ADR 0113 decision 4).
    pub fn clipboard_forget(&mut self, marker: &str) {
        self.session.clipboard_forget(marker);
    }

    /// The notice the last copy, paste or duplicate left, once, as JSON `{"kind","text",
    /// "announce"}` (`kind` is `"status"`, `"hint"` or `"refusal"`); empty for none.
    pub fn take_clipboard_notice(&mut self) -> String {
        self.session.take_clipboard_notice()
    }

    /// Which source a paste takes: `"held"` (the clipboard text is the held copy's marker),
    /// `"picture"` (a picture or files: the `0087` import) or `"nothing"`; `rank` is the best
    /// `paste_rank` of the clipboard files (ADR 0113 decision 4).
    #[must_use]
    pub fn paste_source(&self, clip_text: &str, rank: u8) -> String {
        self.session.paste_source(clip_text, rank)
    }

    /// Pastes the held copy at the active page, one step "Paste"; whether the document changed.
    /// A refusal leaves its notice for `take_clipboard_notice`.
    pub fn paste_held(&mut self) -> bool {
        self.session.paste_held()
    }

    /// The page's memo of the last Ctrl+C for the paste begun now (`specs/0114` criterion 14): a
    /// pasted picture that decodes to `fingerprint` gets `mask`.
    pub fn set_import_trace_mask(&mut self, fingerprint: &str, mask: &str) {
        self.session.set_import_trace_mask(fingerprint, mask);
    }
}

/// The clipboard of one window, shared by every session it opens.
#[wasm_bindgen]
#[derive(Default)]
pub struct WasmClipboard {
    shared: crate::SharedClipboard,
}

#[wasm_bindgen]
impl WasmClipboard {
    /// An empty clipboard.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

/// The PNG of `rgba` (`width` x `height`, straight alpha) for the clipboard, in the worker
/// (criteria 12 and 14).
///
/// # Errors
/// The reason in words when the pixels are over the working limits or do not match the size.
#[wasm_bindgen]
pub fn encode_png(rgba: Vec<u8>, width: u32, height: u32) -> Result<Vec<u8>, JsError> {
    crate::clipboard_glue::encode_rgba_png(rgba, width, height)
        .map_err(|reason| JsError::new(&reason))
}

/// How a clipboard file of `bytes` labelled `mime` serves a paste: 2 an image by its content, 1 a
/// raster type the import refuses with its notice, 0 nothing to paste (criteria 4, 5 and 7).
#[wasm_bindgen]
#[must_use]
pub fn paste_rank(bytes: &[u8], mime: &str) -> u8 {
    crate::clipboard_glue::paste_rank_code(bytes, mime)
}

/// A notice of the image clipboard by `kind` (`"nothing"`, `"pasting"`,
/// `"copying"`, `"failed"` with `reason`, `"newer-browser"`, `"link"`; criteria 5, 14, 15,
/// 21).
#[wasm_bindgen]
#[must_use]
pub fn clipboard_notice(kind: &str, reason: &str) -> String {
    crate::clipboard_glue::clipboard_notice(kind, reason)
}
