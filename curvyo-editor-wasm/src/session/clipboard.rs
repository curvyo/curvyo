//! The window's one clipboard of objects (`specs/0175-editing-basics` criteria 2, 7, 13, ADR 0113
//! decision 1): a shared handle every session of a window holds, the copy it holds and the marker
//! of the copy that filled it. It is never written to disk.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use curvyo_document_core::{Fragment, Point};
use curvyo_ui_core::NodeCopy;

/// One copy of objects: the private snapshot, where it came from and its marker.
pub struct ObjectCopy {
    /// The snapshot, taken at Ctrl+C.
    pub(super) fragment: Fragment,
    /// The token of the session that took it ([`ClipboardLink::token`]).
    pub(super) source_token: u64,
    /// The top-left corner of the page it was taken on, in document millimetres.
    pub(super) source_corner: Point,
    /// The text the copy wrote to the system clipboard (`curvyo-copy:<16 hex digits>`).
    pub(super) marker: String,
    /// How many top-level objects it holds.
    pub(super) count: usize,
}

/// One copy of nodes (ADR 0113 decision 5): the pure value and its marker.
pub struct NodesHeld {
    /// The runs, with positions in document millimetres.
    pub(super) copy: NodeCopy,
    /// The text the copy wrote to the system clipboard.
    pub(super) marker: String,
}

/// What the window's clipboard holds. A copy replaces the whole value: the last copy wins.
enum Clipboard {
    Empty,
    Objects(Box<ObjectCopy>),
    Nodes(Box<NodesHeld>),
}

struct Shared {
    value: Clipboard,
    next_token: u64,
}

/// The clipboard of one window, shared by every session it opens (ADR 0113 option A; a mutex
/// because `Session` is `Send`). A session
/// made without one has a private one.
#[derive(Clone)]
pub struct SharedClipboard(Arc<Mutex<Shared>>);

impl Default for SharedClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedClipboard {
    /// An empty clipboard.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Shared {
            value: Clipboard::Empty,
            next_token: 1,
        })))
    }

    /// The marker of the copy held, `None` when it holds nothing.
    #[must_use]
    pub fn held_marker(&self) -> Option<String> {
        match &self.lock().value {
            Clipboard::Empty => None,
            Clipboard::Objects(copy) => Some(copy.marker.clone()),
            Clipboard::Nodes(held) => Some(held.marker.clone()),
        }
    }

    /// Empties the clipboard only if it still holds the copy with `marker`: a later copy is kept
    /// (a rejected marker write, ADR 0113 decision 4).
    pub fn forget(&self, marker: &str) {
        let held = self.held_marker();
        if held.as_deref() == Some(marker) {
            self.empty();
        }
    }

    pub(super) fn empty(&self) {
        self.lock().value = Clipboard::Empty;
    }

    pub(super) fn set(&self, copy: ObjectCopy) {
        self.lock().value = Clipboard::Objects(Box::new(copy));
    }

    pub(super) fn set_nodes(&self, held: NodesHeld) {
        self.lock().value = Clipboard::Nodes(Box::new(held));
    }

    /// The held node copy, `None` when the clipboard holds none (empty or objects).
    pub(super) fn nodes(&self) -> Option<(NodeCopy, String)> {
        match &self.lock().value {
            Clipboard::Nodes(held) => Some((held.copy.clone(), held.marker.clone())),
            Clipboard::Empty | Clipboard::Objects(_) => None,
        }
    }

    /// Runs `read` on the held copy of objects, `None` when the clipboard holds none. The lock is held while
    /// it runs: `read` must not use this clipboard.
    pub(super) fn with_objects<R>(&self, read: impl FnOnce(&ObjectCopy) -> R) -> Option<R> {
        match &self.lock().value {
            Clipboard::Empty | Clipboard::Nodes(_) => None,
            Clipboard::Objects(copy) => Some(read(copy)),
        }
    }

    /// The shared value; a panic elsewhere never makes the clipboard unreadable.
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn issue_token(&self) -> u64 {
        let mut shared = self.lock();
        let token = shared.next_token;
        shared.next_token += 1;
        token
    }
}

/// What a clipboard action tells the maker: a status, a hint or a refusal (UX notes section 6),
/// and what the screen reader hears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ClipboardNotice {
    /// `"status"`, `"hint"` or `"refusal"`.
    pub(super) kind: &'static str,
    pub(super) text: String,
    pub(super) announce: String,
}

/// A session's link to the window's clipboard.
pub(super) struct ClipboardLink {
    pub(super) shared: SharedClipboard,
    /// Names this session among the sessions of the window: a paste of a copy it took itself may
    /// keep references into its own document.
    pub(super) token: u64,
    /// The marker the page generated for the next object copy.
    pub(super) copy_marker: Option<String>,
    /// The next paste is Ctrl+Shift+V (`as_new`), set by the key that armed it.
    pub(super) armed: Option<bool>,
    pub(super) notice: Option<ClipboardNotice>,
    /// Counts copies for the marker a session makes when the page gave none (tests).
    pub(super) made: u64,
}

impl ClipboardLink {
    pub(super) fn private() -> Self {
        Self::on(SharedClipboard::new())
    }

    pub(super) fn on(shared: SharedClipboard) -> Self {
        let token = shared.issue_token();
        Self {
            shared,
            token,
            copy_marker: None,
            armed: None,
            notice: None,
            made: 0,
        }
    }
}
