//! The session's per-user preferences (`specs/0175-editing-basics` criteria 15 to 22, ADR note
//! E7, E8): the page reads `preferences.toml` and hands its text over; the session holds the
//! values and says what to write back. Nothing here is in the document, the history or a file of
//! a project.

use curvyo_ui_core::Preferences;

use super::Session;

impl Session {
    /// Takes the text of `preferences.toml`: unreadable text gives the defaults. Takes effect with
    /// the next frame, also in a drag already running.
    pub fn load_preferences(&mut self, text: &str) {
        self.preferences = Preferences::parse(text);
    }

    /// The text to write to `preferences.toml`: the known keys and every unknown one kept.
    #[must_use]
    pub fn preferences_text(&self) -> String {
        self.preferences.to_toml()
    }

    /// Whether the Select tool's drag draws the outline of the original objects ("Show original
    /// while moving", off by default).
    #[must_use]
    pub fn show_drag_ghost(&self) -> bool {
        self.preferences.show_drag_ghost
    }

    /// Switches the drag ghost; the next frame draws it or not. The write is the page's.
    pub fn set_show_drag_ghost(&mut self, on: bool) {
        self.preferences.show_drag_ghost = on;
    }

    /// How many times a frame built the drag ghost since this session opened (the call counter
    /// of criterion 22).
    #[must_use]
    pub fn drag_ghost_builds(&self) -> u64 {
        self.ghost_builds.get()
    }
}
