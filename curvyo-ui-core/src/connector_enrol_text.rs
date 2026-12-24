//! The words of enrolling a connector in the maker's cloud (`specs/yccg-cloud` ux-notes 22.3,
//! 22.14; criterion 67).

/// The Connectors heading's button.
pub const ENROL_BUTTON: &str = "Enrol";
/// Its accessible name and tooltip.
pub const ENROL_NAME: &str = "Enrol a connector";
/// The code field's label.
pub const CODE: &str = "Code";
/// The code row's button.
pub const CONNECT: &str = "Connect";
/// The form's status while joining the code.
pub const CONNECTING: &str = "Connecting...";
/// The compare step's sentence.
pub const WORDS_MATCH_CTL: &str = "They must match in curvyoctl.";
/// The compare step's label of the word grid.
pub const CHECK_WORDS: &str = "Check words";
/// The compare step's buttons.
pub const PAIR: &str = "Pair";
/// The compare step's second button.
pub const WORDS_DIFFER: &str = "Words differ";
/// The failure's button.
pub const TRY_AGAIN: &str = "Try again";
/// Words differ on either side.
pub const ENROL_STOPPED: &str = "Enrolment stopped. The code no longer works.";
/// The connection was lost before Pair.
pub const ENROL_LOST: &str = "Lost the connection. Nothing was enrolled.";
/// The fifth wrong code.
pub const TOO_MANY_TRIES: &str = "Too many wrong tries. This code no longer works.";
/// The code expired (5 minutes).
pub const EXPIRED: &str = "This code has expired.";
/// The Connector pick's last row.
pub const ENROL_FROM_PICK: &str = "Enrol a connector...";

/// "Enrol Laser PC".
#[must_use]
pub fn enrol_heading(connector: &str) -> String {
    format!("Enrol {connector}")
}

/// "The cloud sees when Laser PC is online and how much it receives, never a job."
#[must_use]
pub fn enrol_sees(connector: &str) -> String {
    format!("The cloud sees when {connector} is online and how much it receives, never a job.")
}

/// "Enrolling Laser PC...".
#[must_use]
pub fn enrolling(connector: &str) -> String {
    format!("Enrolling {connector}...")
}

/// "Could not enrol: `<cause>`."
#[must_use]
pub fn could_not_enrol(cause: &str) -> String {
    format!("Could not enrol: {cause}.")
}

/// "Wrong code, 4 attempts left" / "Wrong code, 1 attempt left" (`0064`'s words).
#[must_use]
pub fn wrong_code(tries_left: u8) -> String {
    if tries_left == 1 {
        "Wrong code, 1 attempt left".into()
    } else {
        format!("Wrong code, {tries_left} attempts left")
    }
}

/// The compare group's accessible name: "Enrol Laser PC. Check words: maple, otter, fjord, lamp."
#[must_use]
pub fn compare_group_name(connector: &str, words: &[String]) -> String {
    format!(
        "{}. {CHECK_WORDS}: {}.",
        enrol_heading(connector),
        words.join(", ")
    )
}

/// The failure text of the joiner's word (`machine_enrol::failure_word` of the editor):
/// `wrong-code` is handled by [`wrong_code`].
#[must_use]
pub fn failure_text(word: &str) -> String {
    match word {
        "expired" => EXPIRED.into(),
        "locked" => TOO_MANY_TRIES.into(),
        "stopped" => ENROL_STOPPED.into(),
        "lost" => ENROL_LOST.into(),
        other => could_not_enrol(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d3_67_the_enrol_words_of_22_3() {
        assert_eq!(enrol_heading("Laser PC"), "Enrol Laser PC");
        assert_eq!(
            enrol_sees("Laser PC"),
            "The cloud sees when Laser PC is online and how much it receives, never a job."
        );
        assert_eq!(enrolling("Laser PC"), "Enrolling Laser PC...");
        assert_eq!(wrong_code(4), "Wrong code, 4 attempts left");
        assert_eq!(wrong_code(1), "Wrong code, 1 attempt left");
        assert_eq!(
            compare_group_name(
                "Laser PC",
                &[
                    "maple".into(),
                    "otter".into(),
                    "fjord".into(),
                    "lamp".into()
                ]
            ),
            "Enrol Laser PC. Check words: maple, otter, fjord, lamp."
        );
        assert_eq!(failure_text("expired"), EXPIRED);
        assert_eq!(failure_text("locked"), TOO_MANY_TRIES);
        assert_eq!(failure_text("stopped"), ENROL_STOPPED);
        assert_eq!(failure_text("lost"), ENROL_LOST);
        assert_eq!(failure_text("protocol"), "Could not enrol: protocol.");
    }
}
