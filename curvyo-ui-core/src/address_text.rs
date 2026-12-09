//! The fixed texts of the transport rule (R-SYS-014, `specs/yccg-cloud/ux-notes.md` 2.3): the
//! refusal of a plain address, the state of a stored one and the invite-link sentence.

/// T1, the refusal of a plain address that is not on this machine. It is the text of
/// `curvyo_sync_core::NOT_ENCRYPTED_TEXT`, which this crate does not depend on; a test of
/// `curvyo-editor-wasm` keeps the two equal.
pub const NOT_ENCRYPTED: &str = "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";
/// T2, the state of a stored plain address, no full stop.
pub const ADDRESS_MUST_CHANGE: &str = "Not encrypted: this server's address must change";
/// T3, the sentence that follows T1 on an invite link with a plain address.
pub const ASK_FOR_NEW_INVITE: &str = "Ask for a new invite.";
/// S1, the short state word of a plain address.
pub const ADDRESS_MUST_CHANGE_SHORT: &str = "Address must change";

/// The refusal of an invite link with a plain address: T1 and T3 as one line.
#[must_use]
pub fn invite_refusal() -> String {
    format!("{NOT_ENCRYPTED} {ASK_FOR_NEW_INVITE}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_the_ones_of_the_notes() {
        assert_eq!(
            NOT_ENCRYPTED,
            "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address."
        );
        assert_eq!(
            ADDRESS_MUST_CHANGE,
            "Not encrypted: this server's address must change"
        );
        assert_eq!(
            invite_refusal(),
            "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address. Ask for a new invite."
        );
    }
}
