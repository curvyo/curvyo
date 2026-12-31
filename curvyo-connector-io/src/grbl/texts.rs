//! The words of GRBL 1.1's error and alarm numbers and of the connector's own GRBL sentences
//! (`specs/0127-connector-grbl-serial/ux-notes.md` sections 4 to 6, 10). Plain ASCII.

/// GRBL 1.1's error meanings, `ERRORS[n - 1]`; 18 and 19 are not defined.
const ERRORS: [&str; 38] = [
    "Command letter missing",
    "Bad number",
    "Unknown $ command",
    "Negative value",
    "Homing is not enabled",
    "Step pulse under 3 microseconds",
    "Settings lost, defaults loaded",
    "$ command only when idle",
    "G-code locked by alarm or jog",
    "Soft limits need homing",
    "Line too long",
    "Step rate over 30 kHz",
    "Safety door open",
    "Text over 80 characters",
    "Jog beyond the travel",
    "Invalid jog command",
    "Laser mode needs PWM",
    "",
    "",
    "Unsupported command",
    "Two commands of one modal group",
    "No feed rate",
    "Whole number expected",
    "Two commands need axis words",
    "Word repeated in one line",
    "No axis words",
    "Line number out of range",
    "Value missing",
    "Work offset not supported",
    "G53 only with G0 or G1",
    "Axis words not used",
    "Arc without an axis in its plane",
    "Invalid motion target",
    "Arc radius does not fit",
    "Arc without an offset in its plane",
    "Value words not used",
    "Tool offset on the wrong axis",
    "Tool number too high",
];

/// GRBL 1.1's alarm meanings, `ALARMS[n - 1]`.
const ALARMS: [&str; 9] = [
    "Hard limit hit, position may be lost",
    "Target beyond the soft limits",
    "Reset while moving, position may be lost",
    "Probe already triggered",
    "Probe did not touch",
    "Reset during homing",
    "Door opened during homing",
    "Homing pull-off did not clear the switch",
    "Homing did not find the switch",
];

/// The alarm without a number after power-up or a reset with homing on.
pub const LOCKED_NOT_HOMED: &str = "Locked, not homed";
/// The state `Alarm` with neither a number nor GRBL's unlock message.
pub const LOCKED: &str = "Locked";
/// An `ok` or `error` with no line in flight (`specs/0127` G28).
pub const UNEXPECTED_ANSWER: &str = "Unexpected answer from the controller";
/// A jog GRBL ended before its motion could have: a feed hold or a jog cancel from elsewhere.
pub const JOG_STOPPED_ELSEWHERE: &str =
    "Jog stopped by the controller (a feed hold or a cancel at the machine).";
/// A jog or path the controller's reset ended (its welcome line came unasked).
pub const JOG_RESET: &str = "Jog stopped: the controller was reset.";
/// A go to point that stood before its target (a feed hold at the machine): no pulse follows.
pub const GO_TO_SHORT: &str = "Go to point stopped before its target; no pulse.";

/// What a GRBL error number means, `"error <n>"` for one GRBL 1.1 does not define.
#[must_use]
pub fn error_meaning(code: u16) -> Option<&'static str> {
    usize::from(code)
        .checked_sub(1)
        .and_then(|i| ERRORS.get(i))
        .copied()
        .filter(|m| !m.is_empty())
}

/// `"<meaning> (error <n>)"`, or `"error <n>"` for an unknown number.
#[must_use]
pub fn error_text(code: u16) -> String {
    match error_meaning(code) {
        Some(meaning) => format!("{meaning} (error {code})"),
        None => format!("error {code}"),
    }
}

/// `"<meaning> (alarm <n>)"`, or `"Unknown alarm (alarm <n>)"`.
#[must_use]
pub fn alarm_text(code: u16) -> String {
    let meaning = usize::from(code)
        .checked_sub(1)
        .and_then(|i| ALARMS.get(i))
        .copied()
        .unwrap_or("Unknown alarm");
    format!("{meaning} (alarm {code})")
}

/// A count with a thousands comma: "12,345".
#[must_use]
pub fn count(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `"Failed at line <n>: <cause>"`.
#[must_use]
pub fn failed_at(line: u32, cause: &str) -> String {
    format!("Failed at line {}: {cause}", count(line))
}

/// `"The controller was reset at line <n>"` (`specs/0127` G29).
#[must_use]
pub fn reset_at(line: u32) -> String {
    format!("The controller was reset at line {}", count(line))
}

/// `"Lost the controller: homing took longer than <cap> s"` (`specs/0142` HC3), whole seconds.
#[must_use]
pub fn homing_cap(cap: std::time::Duration) -> String {
    format!(
        "Lost the controller: homing took longer than {} s",
        cap.as_secs()
    )
}

/// `"No GRBL answer on <port>"`.
#[must_use]
pub fn no_answer(port: &str) -> String {
    format!("No GRBL answer on {port}")
}

/// GRBL's laser mode is off: the connector starts no job (Frage 240 B).
pub const LASER_MODE_OFF: &str = "Laser mode is off ($32=0)";

/// GRBL's laser mode could not be read (no `$32` in `$$`): the connector starts no job (G34).
pub const LASER_MODE_UNKNOWN: &str = "Laser mode unknown ($32 not read)";

/// "GRBL 0.9 is not supported".
pub const OLD_GRBL: &str = "GRBL 0.9 is not supported";

/// A length in millimetres as the terminal prints it: "400", "406.4".
#[must_use]
pub fn millimetres(value: f64) -> String {
    let tenths = (value * 10.0).round() / 10.0;
    if (tenths - tenths.round()).abs() < 1e-9 {
        format!("{tenths:.0}")
    } else {
        format!("{tenths:.1}")
    }
}

/// A settings read that a reset ended (`specs/0174` J15).
pub const READ_RESET: &str = "The controller was reset while its settings were read.";
/// A settings read that an alarm ended.
pub const READ_ALARM: &str = "The controller raised an alarm while its settings were read.";
/// A settings read that the lost link ended.
pub const READ_LOST: &str = "The controller was lost while its settings were read.";
/// A settings read that got no `ok` in time.
pub const READ_TIMEOUT: &str = "The controller did not finish its settings within 5 s.";
/// A settings read whose `$$` listed no setting.
pub const READ_EMPTY: &str = "The controller listed no settings.";

/// A start that came while a settings write was in flight.
pub const WRITE_IN_FLIGHT: &str = "Settings are being written";
/// A settings write whose line got no `ok` in time.
pub const WRITE_TIMEOUT: &str = "The controller did not answer a setting within 5 s.";
/// A row that cannot be written because the setting holds text or the key is no `$` number.
pub const WRITE_NOT_NUMBER: &str = "Not a number setting";

/// A setting line that GRBL answered with `error:<n>`: the code and its words.
#[must_use]
pub fn write_error(code: u16) -> String {
    match error_meaning(code) {
        Some(meaning) => format!("error:{code}, {}", meaning.to_lowercase()),
        None => format!("error:{code}"),
    }
}

/// A path none of whose lines fit the controller's buffer.
pub const PATH_NO_ROOM: &str = "The controller's buffer is full.";
/// A points read or write that got no answer in time.
pub const POINTS_TIMEOUT: &str = "The controller did not answer the points within 5 s.";
/// A points read or write that a reset ended.
pub const POINTS_RESET: &str = "The controller was reset while its points were read.";
/// A points read or write that an alarm ended.
pub const POINTS_ALARM: &str = "The controller raised an alarm while its points were read.";
/// A points read or write that the lost link ended.
pub const POINTS_LOST: &str = "The controller was lost while its points were read.";

/// A settings read that GRBL answered with `error:<n>`.
#[must_use]
pub fn read_error(code: u16) -> String {
    format!("The controller answered error:{code} to $$.")
}

/// The driver's second guard refused a frame's power, by its cause (`specs/0140` criterion 2,
/// ux-notes LP4): laser mode not read as `$32=1`, `$30` not read, or above the 5 % cap.
#[must_use]
pub fn frame_power_refused(laser_mode: Option<bool>, s_max: Option<u32>) -> &'static str {
    match (laser_mode, s_max) {
        (Some(true), Some(_)) => "Frame power refused: above the controller's 5 % cap.",
        (Some(true), None) => "Frame power refused: maximum S ($30) unknown.",
        _ => "Frame power refused: laser mode ($32=1) is off.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_frame_power_names_its_own_cause() {
        assert_eq!(
            frame_power_refused(Some(true), Some(1_000)),
            "Frame power refused: above the controller's 5 % cap."
        );
        for laser in [None, Some(false)] {
            assert_eq!(
                frame_power_refused(laser, Some(1_000)),
                "Frame power refused: laser mode ($32=1) is off."
            );
        }
        assert_eq!(
            frame_power_refused(Some(true), None),
            "Frame power refused: maximum S ($30) unknown."
        );
    }

    #[test]
    fn every_error_of_grbl_1_1_has_its_meaning_and_unknown_numbers_say_so() {
        assert_eq!(error_text(22), "No feed rate (error 22)");
        assert_eq!(error_text(1), "Command letter missing (error 1)");
        assert_eq!(error_text(38), "Tool number too high (error 38)");
        assert_eq!(error_text(9), "G-code locked by alarm or jog (error 9)");
        for unknown in [0, 18, 19, 39, 255] {
            assert_eq!(error_text(unknown), format!("error {unknown}"));
        }
        for n in (1..=38).filter(|n| *n != 18 && *n != 19) {
            let meaning = error_meaning(n).unwrap();
            assert!(meaning.is_ascii() && !meaning.contains("try"), "{n}");
            // 5-digit line numbers still fit the 70-character line of `0125`.
            assert!(failed_at(99_999, &error_text(n)).len() <= 69, "{n}");
        }
    }

    #[test]
    fn every_alarm_of_grbl_1_1_has_its_meaning() {
        assert_eq!(
            alarm_text(1),
            "Hard limit hit, position may be lost (alarm 1)"
        );
        assert_eq!(alarm_text(6), "Reset during homing (alarm 6)");
        assert_eq!(alarm_text(9), "Homing did not find the switch (alarm 9)");
        assert_eq!(alarm_text(10), "Unknown alarm (alarm 10)");
        assert_eq!(alarm_text(0), "Unknown alarm (alarm 0)");
        for n in 1..=9 {
            assert!(format!("Machine in alarm: {}", alarm_text(n)).len() <= 70);
        }
    }

    #[test]
    fn the_connector_sentences() {
        assert_eq!(
            failed_at(12, "Longer than 79 characters"),
            "Failed at line 12: Longer than 79 characters"
        );
        assert_eq!(reset_at(12_345), "The controller was reset at line 12,345");
        assert_eq!(no_answer("/dev/ttyUSB0"), "No GRBL answer on /dev/ttyUSB0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(millimetres(400.0), "400");
        assert_eq!(millimetres(406.4), "406.4");
        assert_eq!(millimetres(304.80001), "304.8");
        assert!(LASER_MODE_UNKNOWN.len() <= 70 && LASER_MODE_UNKNOWN.is_ascii());
    }
}
