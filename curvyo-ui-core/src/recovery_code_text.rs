//! The words of the recovery code and of restoring from it (`specs/yccg-cloud/ux-notes.md` 17).

/// The button that makes the first code.
pub const MAKE: &str = "Make a recovery code";
/// The button that makes a code and removes the old one.
pub const NEW: &str = "New recovery code";
/// Line 1 of the row and the label of step 1.
pub const ROW_LABEL: &str = "Recovery code";
/// The accessible name of the row's Remove.
pub const REMOVE_NAME: &str = "Remove recovery code";
/// The accessible name of the Copy button.
pub const COPY_NAME: &str = "Copy recovery code";
/// The greyed reason on a required cloud without a session.
pub const SIGN_IN_TO_MAKE: &str = "Sign in to make a recovery code.";
/// The greyed reason in a frozen group (ADR 0040 decision 8).
pub const FROZEN_REASON: &str =
    "Your devices removed each other earlier. A recovery code would apply that removal.";
/// The text file button.
pub const SAVE_FILE: &str = "Save as text file";
/// The facts of the act, under the code.
pub const HOLDER_SENTENCE: &str =
    "Whoever has this code can open your documents and add devices to them. It is shown only now.";
/// The second sentence for a new code.
pub const OLD_STOPS: &str = "Your old recovery code stops working when you save this one.";
/// Step 1 forward.
pub const NEXT: &str = "Next";
/// Step 2 back.
pub const BACK: &str = "Back";
/// Step 2 save.
pub const SAVE_CODE: &str = "Save code";
/// While the code is written.
pub const SAVING: &str = "Saving...";
/// The label of step 2's field.
pub const TYPE_FIELD: &str = "Type your recovery code";
/// A retyped code that differs.
pub const NO_MATCH: &str =
    "This does not match the code. Check what you wrote, or go back to see it.";
/// Leave on the last device, the removal refused.
pub const REMOVE_BEFORE_LEAVE_FAILED: &str =
    "Could not remove the recovery code: not connected. This device did not leave.";
/// The Account block's row.
pub const RESTORE_MY_DEVICES: &str = "Restore my devices";
/// The row's tooltip: the one place the reason is said before the person asks.
pub const RESTORE_TOOLTIP: &str = "Your documents are encrypted. This browser opens them with a passkey, your recovery code or one of your devices.";
/// The field of the restore form.
pub const CODE_FIELD: &str = "Recovery code";
/// The form's action.
pub const RESTORE: &str = "Restore";
/// The device code way.
pub const USE_DEVICE_CODE: &str = "Use a device code";
/// Its tooltip.
pub const DEVICE_CODE_TOOLTIP: &str =
    "On one of your devices, choose Add device and type the code shown there.";
/// The text link to the honest text.
pub const NONE_OF_THESE: &str = "I have none of these";
/// What follows "I have none of these" (criterion 32a).
pub const HONEST_TEXT: &str = "Your documents are encrypted. Without a passkey, your recovery code or one of your devices, they cannot be opened: not by signing in, not by the cloud admin.";
/// Restore is greyed until 26 characters are there.
pub const ENTER_ALL: &str = "Enter all 26 characters.";
/// More than 26 characters.
pub const TOO_LONG: &str = "A recovery code has 26 characters.";
/// A first character the code cannot start with.
pub const NOT_A_CODE: &str = "This is not a recovery code.";
/// Progress, step 1.
pub const READING: &str = "Reading the backup...";
/// Progress, step 2.
pub const ADDING: &str = "Adding this browser to your devices...";
/// The hidden status at the end.
pub const JOINED_STATUS: &str = "This browser joined your devices.";
/// The member was added, but this browser could not open or store the group (UX review b4b
/// pass 4, M1): the restore says so instead of "joined". The device list keeps the added row; the
/// same code adds nothing again and joins (criterion 31).
pub const JOIN_FAILED: &str = "Not joined: this browser could not open your devices here, and the device list may already name it. Restore again with the same code.";
/// The line after a restore that was cut off.
pub const PARTLY_ARRIVED: &str = "Some workspaces have not arrived on this browser.";
/// Its button.
pub const USE_CODE_AGAIN: &str = "Use the recovery code";
/// Every code that does not work (criterion 31a).
pub const NO_BACKUP_FOR_CODE: &str = "This code does not work on this server. Check it, or use your newest code, a passkey or one of your devices.";
/// The record does not open.
pub const CODE_DAMAGED: &str = "The backup on the server does not open with this code.";
/// No answer in time.
pub const RESTORE_TIMEOUT: &str =
    "Could not restore: the server did not answer in time. Nothing changed.";
/// A required cloud, signed out.
pub const LOGIN_FIRST: &str = "This cloud requires a login. Sign in, then restore again.";
/// Not connected.
pub const NOT_CONNECTED: &str = "Not connected. Try again when connected.";
/// This browser is in a group already.
pub const IN_GROUP: &str = "This device is paired already. Nothing changed.";

/// "Made 15 Dec 2026".
#[must_use]
pub fn made_line(day: &str) -> String {
    format!("Made {day}")
}

/// "Used 16 Dec 2026 for Firefox".
#[must_use]
pub fn used_line(day: &str, device: &str) -> String {
    format!("Used {day} for {device}")
}

/// The row's accessible name.
#[must_use]
pub fn row_name(made: &str, used: Option<(&str, &str)>) -> String {
    match used {
        Some((day, device)) => format!("Recovery code, used {day} for {device}"),
        None => format!("Recovery code, made {made}"),
    }
}

/// "Not saved: not connected. This code does not work until it is saved." (`timeout` false) or
/// "... the server did not answer in time. ..." (`timeout` true).
#[must_use]
pub fn not_saved(timeout: bool) -> String {
    let reason = if timeout {
        "the server did not answer in time"
    } else {
        "not connected"
    };
    format!("Not saved: {reason}. This code does not work until it is saved.")
}

/// "Not a recovery code character: U".
#[must_use]
pub fn not_code_character(c: char) -> String {
    format!("Not a recovery code character: {c}")
}

/// One group's characters spelled for a screen reader: "7 K Q D 2".
#[must_use]
pub fn spelled_group(group: &str) -> String {
    group
        .chars()
        .map(String::from)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The saved file's name for the cloud at `cloud` (`cloud.lan`): only host characters stay.
#[must_use]
pub fn file_name(cloud: &str) -> String {
    let host: String = cloud
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect();
    format!("curvyo-recovery-code-{host}.txt")
}

/// The text file of the code (LF, UTF-8): where, the code and the day; nothing else leaves.
#[must_use]
pub fn recovery_file_text(cloud: &str, code: &str, day: &str) -> String {
    format!(
        "Curvyo recovery code\nServer: {cloud}\nCode: {code}\nMade: {day}\nWhoever has this code can open your documents and add devices to them.\n"
    )
}

/// What the field shows for the typed text and the one line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Normalised {
    /// The code characters regrouped 5-5-5-5-6 (at most 26, as the person typed them).
    pub display: String,
    /// How many code characters were read.
    pub count: usize,
    /// The first character that is no code character, if any.
    pub foreign: Option<char>,
}

const ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const GROUPS: [usize; 5] = [5, 5, 5, 5, 6];

fn is_separator(c: char) -> bool {
    c == '-' || c == '.' || c == '_' || c.is_whitespace()
}

fn fold(c: char) -> char {
    match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    }
}

/// The one line of a pasted text that holds exactly 26 code characters after an optional
/// "Code:" (the saved file), else the text unchanged.
#[must_use]
pub fn paste_text(pasted: &str) -> String {
    if pasted.lines().count() <= 1 {
        return pasted.to_owned();
    }
    for line in pasted.lines() {
        let body = line.trim();
        let body = body.strip_prefix("Code:").unwrap_or(body);
        let chars: Vec<char> = body.chars().filter(|c| !is_separator(*c)).collect();
        if chars.len() == 26 && chars.iter().all(|c| ALPHABET.contains(fold(*c))) {
            return body.trim().to_owned();
        }
    }
    pasted.to_owned()
}

/// Regroups `text` for display and names its first foreign character. Parsing stays
/// `RecoveryCode::parse`; this only shows what was understood.
#[must_use]
pub fn normalise(text: &str) -> Normalised {
    let mut symbols = String::new();
    let mut foreign = None;
    for c in text.chars().filter(|c| !is_separator(*c)) {
        let folded = fold(c);
        if ALPHABET.contains(folded) {
            symbols.push(folded);
        } else if foreign.is_none() {
            foreign = Some(c.to_ascii_uppercase());
        }
    }
    let count = symbols.chars().count();
    let mut display = String::new();
    let mut taken = 0;
    let all: Vec<char> = symbols.chars().take(26).collect();
    for (index, size) in GROUPS.iter().enumerate() {
        let part: String = all.iter().skip(taken).take(*size).collect();
        if part.is_empty() {
            break;
        }
        if index > 0 {
            display.push('-');
        }
        display.push_str(&part);
        taken += size;
    }
    Normalised {
        display,
        count,
        foreign,
    }
}

/// The field as the person typed it, regrouped, and where the caret goes (ux-notes 17.5: "the
/// caret stays where the person types").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regrouped {
    /// Every character that is not a separator, in order, upper case, look-alikes read as their
    /// digit, grouped 5-5-5-5 and the rest; a character outside the alphabet stays where it was
    /// typed (it is named in the line under the field, never dropped).
    pub text: String,
    /// The caret in UTF-16 units: after the same characters it followed before.
    pub caret: usize,
}

/// Regroups the field's `text` with its caret at `caret` (UTF-16 units, as the page counts). A
/// caret that ends a group stays before the hyphen that follows it, so Backspace deletes the
/// character, not the hyphen; a pasted text of several lines becomes its code line, caret last.
#[must_use]
pub fn regroup(text: &str, caret: usize) -> Regrouped {
    let pasted = paste_text(text);
    let caret = if pasted == text { caret } else { usize::MAX };
    let mut kept = Vec::new();
    let mut before = 0;
    let mut at = 0;
    for c in pasted.chars() {
        let here = at;
        at += c.len_utf16();
        if is_separator(c) {
            continue;
        }
        let folded = fold(c);
        kept.push(if ALPHABET.contains(folded) {
            folded
        } else {
            c.to_uppercase().next().unwrap_or(c)
        });
        if here < caret {
            before += 1;
        }
    }
    let mut out = String::new();
    let mut caret_out = 0;
    let mut boundary = 0;
    let mut groups = GROUPS[..GROUPS.len() - 1].iter();
    let mut next_break = groups.next().copied();
    for (index, c) in kept.iter().enumerate() {
        if Some(index - boundary) == next_break {
            out.push('-');
            boundary = index;
            next_break = groups.next().copied();
            if index < before {
                caret_out += 1;
            }
        }
        out.push(*c);
        if index < before {
            caret_out += c.len_utf16();
        }
    }
    Regrouped {
        text: out,
        caret: caret_out,
    }
}

/// Why Restore or Save code is greyed for `normalised`: empty when it may act.
#[must_use]
pub fn code_reason(normalised: &Normalised) -> &'static str {
    if normalised.count > 26 {
        TOO_LONG
    } else if normalised.count < 26 {
        ENTER_ALL
    } else if normalised
        .display
        .chars()
        .next()
        .is_some_and(|c| !matches!(c, '0'..='7'))
    {
        NOT_A_CODE
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_code_is_regrouped_whatever_its_separators_and_case() {
        for text in [
            "7kqd2-m9x4p-trvh3-n8cwa-jf6bye",
            "7KQD2 M9X4P TRVH3 N8CWA JF6BYE",
            "7kqd2.m9x4p_trvh3-n8cwa jf6bye",
            "7KQD2M9X4PTRVH3N8CWAJF6BYE",
        ] {
            let n = normalise(text);
            assert_eq!(n.display, "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE", "{text}");
            assert_eq!(n.count, 26);
            assert_eq!(n.foreign, None);
            assert_eq!(code_reason(&n), "");
        }
    }

    #[test]
    fn lookalikes_are_read_as_the_digits_and_u_is_named() {
        let n = normalise("OIL");
        assert_eq!(n.display, "011");
        let n = normalise("7KQU2");
        assert_eq!(n.foreign, Some('U'));
        assert_eq!(not_code_character('U'), "Not a recovery code character: U");
    }

    #[test]
    fn the_reason_names_too_few_too_many_and_a_first_character_above_seven() {
        assert_eq!(code_reason(&normalise("7KQD2")), ENTER_ALL);
        assert_eq!(code_reason(&normalise(&"7".repeat(27))), TOO_LONG);
        assert_eq!(code_reason(&normalise(&"8".repeat(26))), NOT_A_CODE);
        assert_eq!(normalise(&"7".repeat(30)).display.len(), 30);
    }

    #[test]
    fn the_whole_saved_file_pastes_as_its_code_line() {
        let file = recovery_file_text("cloud.lan", "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE", "15 Dec 2026");
        assert_eq!(paste_text(&file), "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE");
        assert_eq!(paste_text("one line"), "one line");
        assert_eq!(paste_text("a\nb"), "a\nb");
    }

    #[test]
    fn the_file_and_its_name_say_what_ux_notes_17_3_says() {
        assert_eq!(file_name("cloud.lan"), "curvyo-recovery-code-cloud.lan.txt");
        assert_eq!(file_name("a/b\\c"), "curvyo-recovery-code-abc.txt");
        let file = recovery_file_text("cloud.lan", "CODE", "15 Dec 2026");
        assert_eq!(
            file,
            "Curvyo recovery code\nServer: cloud.lan\nCode: CODE\nMade: 15 Dec 2026\nWhoever has this code can open your documents and add devices to them.\n"
        );
    }

    #[test]
    fn the_row_lines_and_names() {
        assert_eq!(made_line("15 Dec 2026"), "Made 15 Dec 2026");
        assert_eq!(
            used_line("16 Dec 2026", "Firefox"),
            "Used 16 Dec 2026 for Firefox"
        );
        assert_eq!(
            row_name("15 Dec 2026", None),
            "Recovery code, made 15 Dec 2026"
        );
        assert_eq!(
            row_name("15 Dec 2026", Some(("16 Dec 2026", "Firefox"))),
            "Recovery code, used 16 Dec 2026 for Firefox"
        );
        assert_eq!(spelled_group("7KQD2"), "7 K Q D 2");
        assert!(not_saved(false).starts_with("Not saved: not connected."));
        assert!(not_saved(true).contains("did not answer in time"));
    }

    #[test]
    fn typing_in_the_middle_keeps_the_caret_after_the_typed_character() {
        // UX review b4a Major 4: caret at 8 in `18Z10-1G6R8`, `7` typed.
        let r = regroup("18Z10-1G76R8", 9);
        assert_eq!(r.text, "18Z10-1G76R-8");
        assert_eq!(r.caret, 9, "after the 7, not at the end");
        // Backspace there deletes the 7 again.
        let r = regroup("18Z10-1G6R-8", 8);
        assert_eq!(r.text, "18Z10-1G6R8");
        assert_eq!(r.caret, 8);
    }

    #[test]
    fn a_caret_at_the_end_of_a_group_stays_before_its_hyphen() {
        let r = regroup("18Z10", 5);
        assert_eq!((r.text.as_str(), r.caret), ("18Z10", 5));
        let r = regroup("18Z101", 5);
        assert_eq!((r.text.as_str(), r.caret), ("18Z10-1", 5));
        let r = regroup("18Z101", 6);
        assert_eq!((r.text.as_str(), r.caret), ("18Z10-1", 7));
        let r = regroup("7kqd2m9x4ptrvh3n8cwajf6bye", 26);
        assert_eq!(r.text, "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE");
        assert_eq!(r.caret, 30);
    }

    #[test]
    fn a_foreign_character_stays_visible_and_more_than_26_are_kept() {
        let r = regroup("7kqu2", 4);
        assert_eq!(r.text, "7KQU2");
        assert_eq!(r.caret, 4);
        assert_eq!(normalise(&r.text).foreign, Some('U'));
        let r = regroup(&"7".repeat(27), 27);
        assert_eq!(r.text, "77777-77777-77777-77777-7777777");
        assert_eq!(code_reason(&normalise(&r.text)), TOO_LONG);
        // Look-alikes are read as their digits, separators of any kind are regrouped.
        assert_eq!(regroup("oil . 7", 0).text, "0117");
    }

    #[test]
    fn a_pasted_file_becomes_its_code_line_with_the_caret_last() {
        let file = recovery_file_text("cloud.lan", "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE", "15 Dec 2026");
        let r = regroup(&file, 0);
        assert_eq!(r.text, "7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE");
        assert_eq!(r.caret, 30);
    }
}
