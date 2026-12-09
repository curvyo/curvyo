//! The fixed texts of the transport rule (R-SYS-015, `specs/yccg-cloud/ux-notes.md` 2.3): the
//! refusal of a plain address, the state of a stored one, the invite-link sentence and the
//! sentences of "Change address...".

use crate::share_text::cut_label;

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

/// R1, the reason line of a greyed button whose server address is plain: the last sentence of T1.
pub const USE_WSS: &str = "Use the server's wss:// address.";

/// The refusal of an invite link with a plain address: T1 and T3 as one line.
#[must_use]
pub fn invite_refusal() -> String {
    format!("{NOT_ENCRYPTED} {ASK_FOR_NEW_INVITE}")
}

/// What a failed or refused "Change address..." says (`ux-notes.md` 3.3). `shown` is the new
/// address in its shown form, `what` the group ("your devices") or a workspace's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeProblem {
    /// The field is empty.
    Empty,
    /// The text is not an address.
    NotAnAddress,
    /// The server could not be reached or its certificate was refused.
    Unreachable,
    /// The server does not hold the room.
    NotHeld,
    /// The server holds the room and removed this device.
    Removed,
    /// The host is not a Curvyo server.
    NotCurvyo,
    /// No answer in 30 seconds.
    TimedOut,
    /// The host refused a write; everything was rolled back.
    WriteRefused,
}

/// The line under the new-address field for `problem`.
#[must_use]
pub fn change_problem_text(problem: ChangeProblem, shown: &str, what: &str) -> String {
    match problem {
        ChangeProblem::Empty => "Enter the new address.".to_owned(),
        ChangeProblem::NotAnAddress => "Not a server address.".to_owned(),
        ChangeProblem::Unreachable => format!("Cannot reach {shown}. Nothing was changed."),
        ChangeProblem::NotHeld if what.is_empty() => {
            "This server does not hold your devices. Check the address. Nothing was changed."
                .to_owned()
        }
        ChangeProblem::NotHeld => {
            format!("This server does not hold {what}. Check the address. Nothing was changed.")
        }
        ChangeProblem::Removed => {
            "This server removed this device. Nothing was changed.".to_owned()
        }
        ChangeProblem::NotCurvyo => format!("{shown} is not a Curvyo server. Nothing was changed."),
        ChangeProblem::TimedOut => {
            "The server did not answer in time. Nothing was changed.".to_owned()
        }
        ChangeProblem::WriteRefused => {
            format!("Could not write {what}'s settings. Nothing was changed.")
        }
    }
}

/// "Checking cloud.lan..." while the same-cloud check runs.
#[must_use]
pub fn checking_text(shown: &str) -> String {
    format!("Checking {shown}...")
}

/// The most characters of a name the "Used by" line shows.
const NAME_CHARS: usize = 24;

/// The "Used by" line of the form: what will be rewritten. `group` is whether My devices names
/// the old address; `workspaces` the names of the workspaces that do.
///
/// "Used by My devices, Box job and Poster." / "Used by Box job." / "Used by My devices and 4
/// workspaces." (names cut at 24 characters, at most two names, then the count).
#[must_use]
pub fn used_by_text(group: bool, workspaces: &[String]) -> String {
    let mut parts: Vec<String> = Vec::new();
    if group {
        parts.push("My devices".to_owned());
    }
    let named = if workspaces.len() <= 2 {
        workspaces.len()
    } else {
        usize::from(!group) + 1
    };
    parts.extend(
        workspaces
            .iter()
            .take(named)
            .map(|name| cut_label(name, NAME_CHARS)),
    );
    let rest = workspaces.len() - named;
    if rest > 0 {
        let noun = if rest == 1 { "workspace" } else { "workspaces" };
        parts.push(format!("{rest} {noun}"));
    }
    let last = parts.pop().unwrap_or_default();
    if parts.is_empty() {
        format!("Used by {last}.")
    } else {
        format!("Used by {} and {last}.", parts.join(", "))
    }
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

    #[test]
    fn the_used_by_line_names_at_most_two_then_counts() {
        let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(used_by_text(true, &[]), "Used by My devices.");
        assert_eq!(
            used_by_text(false, &names(&["Box job"])),
            "Used by Box job."
        );
        assert_eq!(
            used_by_text(true, &names(&["Box job", "Poster"])),
            "Used by My devices, Box job and Poster."
        );
        assert_eq!(
            used_by_text(true, &names(&["a", "b", "c", "d"])),
            "Used by My devices, a and 3 workspaces."
        );
        assert_eq!(
            used_by_text(false, &names(&["a", "b", "c"])),
            "Used by a, b and 1 workspace."
        );
        assert!(used_by_text(false, &names(&["x".repeat(40).as_str()])).contains('\u{2026}'));
    }

    #[test]
    fn the_change_texts_are_the_ones_of_the_notes() {
        use ChangeProblem::*;
        assert_eq!(change_problem_text(Empty, "", ""), "Enter the new address.");
        assert_eq!(
            change_problem_text(Unreachable, "cloud.lan", ""),
            "Cannot reach cloud.lan. Nothing was changed."
        );
        assert_eq!(
            change_problem_text(NotHeld, "cloud.lan", ""),
            "This server does not hold your devices. Check the address. Nothing was changed."
        );
        assert_eq!(
            change_problem_text(NotHeld, "cloud.lan", "Box job"),
            "This server does not hold Box job. Check the address. Nothing was changed."
        );
        assert_eq!(
            change_problem_text(NotCurvyo, "cloud.lan", ""),
            "cloud.lan is not a Curvyo server. Nothing was changed."
        );
        assert_eq!(checking_text("cloud.lan"), "Checking cloud.lan...");
    }
}
