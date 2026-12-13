//! The fixed texts of "Connect to a Curvyo cloud" (`specs/yccg-cloud/ux-notes.md` 6.1): the
//! button, the list of clouds found on the network, its one status line, and the confirm with
//! the sentences of its two failures. The frontend only wires them.

/// The name and tooltip of the icon button at the Server field.
pub const BUTTON: &str = "Connect to a Curvyo cloud";
/// The accessible name of the list.
pub const LIST: &str = "Clouds on this network";
/// The status line while the search runs (the first 10 s).
pub const SEARCHING: &str = "Searching...";
/// The status line when the search found nothing.
pub const NONE_FOUND: &str = "No clouds found.";
/// The status line where discovery does not exist (no Avahi, other systems, the browser).
pub const UNAVAILABLE: &str = "Clouds cannot be found on this system. Type the address.";
/// The confirm's buttons.
pub const CANCEL: &str = "Cancel";
/// The confirm's primary button.
pub const CONNECT: &str = "Connect";
/// The confirm while the cloud is asked for its address.
pub const CONNECTING: &str = "Connecting...";

/// The second line of a found cloud whose announced address is not `https`: the transport rule's
/// own refusal (T1), word for word. The row is shown but can never be picked.
pub const PLAIN_ROW: &str = crate::address_text::NOT_ENCRYPTED;
/// The state words of that row, its second line; [`PLAIN_ROW`] is its tooltip and description.
pub const PLAIN_ROW_SHORT: &str = "Not encrypted";

/// The name of the confirm group: "Connect to Workshop".
#[must_use]
pub fn confirm_name(name: &str) -> String {
    format!("Connect to {name}")
}

/// The failure under the confirm when the cloud does not answer; `shown` is its address in the
/// shown form ("cloud.lan"). The confirm stays and offers Try again.
#[must_use]
pub fn cannot_reach_text(shown: &str) -> String {
    format!("Cannot reach {shown}. Nothing was changed.")
}

/// The failure under the confirm when the address answers but is no Curvyo cloud.
#[must_use]
pub fn not_a_cloud_text(shown: &str) -> String {
    format!("{shown} is not a Curvyo cloud. Nothing was changed.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words are the UX notes' (6.1), character for character.
    #[test]
    fn the_texts_are_the_ux_notes_words() {
        assert_eq!(BUTTON, "Connect to a Curvyo cloud");
        assert_eq!(LIST, "Clouds on this network");
        assert_eq!(SEARCHING, "Searching...");
        assert_eq!(NONE_FOUND, "No clouds found.");
        assert_eq!(
            UNAVAILABLE,
            "Clouds cannot be found on this system. Type the address."
        );
        assert_eq!(
            PLAIN_ROW,
            "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address."
        );
        assert_eq!(PLAIN_ROW_SHORT, "Not encrypted");
        assert!(PLAIN_ROW.starts_with(PLAIN_ROW_SHORT));
        assert_eq!(confirm_name("Workshop"), "Connect to Workshop");
        assert_eq!(
            cannot_reach_text("cloud.lan"),
            "Cannot reach cloud.lan. Nothing was changed."
        );
        assert_eq!(
            not_a_cloud_text("cloud.lan"),
            "cloud.lan is not a Curvyo cloud. Nothing was changed."
        );
    }
}
