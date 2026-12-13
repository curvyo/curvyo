//! The fixed texts of a browser page on a Curvyo cloud's origin (`specs/yccg-cloud/ux-notes.md`
//! 5.1 to 5.3): the read-only cloud address, the insecure-context line and the other public URL.

/// The line where a browser page is not a secure context (UX notes 5.2, criterion 2).
pub const NEEDS_HTTPS: &str = "This cloud needs https for browsers.";
/// The text link after [`NEEDS_HTTPS`].
pub const HOW_TO_SET_UP_HTTPS: &str = "How to set up https";
/// Where [`HOW_TO_SET_UP_HTTPS`] leads: the guide's proxy section, opened by the maker in a new
/// tab (a navigation, never a request of the page).
pub const PROXY_GUIDE_URL: &str =
    "https://github.com/curvyo/curvyo/blob/main/docs/guides/sync-server.md#behind-a-proxy";
/// The text link after [`elsewhere_text`].
pub const OPEN_IT_THERE: &str = "Open it there";
/// The name and tooltip of the Copy button of the read-only Server row (UX notes 5.1).
pub const COPY_ADDRESS: &str = "Copy address";
/// The hidden status text for 2 s after a copy (the name and tooltip stay "Copy address").
pub const COPIED: &str = "Copied";
/// The name and tooltip of the QR toggle in both states (UX notes 6.2: a toggle's name does not
/// change with its state; `aria-pressed` tells it).
pub const SHOW_QR: &str = "Show QR code";

/// "This cloud's address is cloud.example.org." for a cloud that names another public URL
/// (UX notes 5.3); `shown` is that address in its shown form.
#[must_use]
pub fn elsewhere_text(shown: &str) -> String {
    format!("This cloud's address is {shown}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_the_ux_notes_words() {
        assert_eq!(NEEDS_HTTPS, "This cloud needs https for browsers.");
        assert_eq!(
            elsewhere_text("cloud.example.org"),
            "This cloud's address is cloud.example.org."
        );
        assert!(PROXY_GUIDE_URL.starts_with("https://"));
    }
}
