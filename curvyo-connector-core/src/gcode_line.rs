//! Turns a job's text into the lines GRBL receives and checks all of them before the first byte
//! is written (`specs/0127` G5): comments, spaces and carriage returns removed, real-time
//! characters, control and non-ASCII characters, long lines, setting writes and unlocks refused.

/// GRBL's line buffer holds 80 bytes with the newline.
pub const MAX_LINE: usize = 79;

/// Why a prepared line is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// `!`, `~` or `?` outside a comment.
    RealTime,
    /// Longer than [`MAX_LINE`].
    TooLong,
    /// `$<n>=<value>`, `$RST`, `$N`, `$I=`.
    ChangesSetting,
    /// `$X`.
    Unlocks,
    /// A character outside `0x20` to `0x7E` (the job's own ASCII check comes first).
    NotPrintable,
}

impl Cause {
    /// The words after `"Failed at line <n>: "`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::RealTime => "Contains !, ~ or ?",
            Self::TooLong => "Longer than 79 characters",
            Self::ChangesSetting => "Changes a machine setting",
            Self::Unlocks => "Unlocks the machine",
            Self::NotPrintable => "Not plain ASCII text",
        }
    }
}

/// The first refused line, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// The job line.
    pub line: u32,
    /// Why.
    pub cause: Cause,
}

/// One line without its comments, spaces and carriage return; empty for a line with nothing
/// left. An unclosed `(` comments out the rest of the line.
#[must_use]
pub fn strip(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_paren = false;
    for c in line.chars() {
        if in_paren {
            in_paren = c != ')';
            continue;
        }
        match c {
            '(' => in_paren = true,
            ';' => break,
            ' ' | '\t' | '\r' => {}
            other => out.push(other),
        }
    }
    out
}

fn check(line: &str) -> Option<Cause> {
    if !line.chars().all(|c| matches!(c, ' '..='~')) {
        return Some(Cause::NotPrintable);
    }
    if line.contains(['!', '~', '?']) {
        return Some(Cause::RealTime);
    }
    if line.len() > MAX_LINE {
        return Some(Cause::TooLong);
    }
    let upper = line.to_ascii_uppercase();
    let command = upper.strip_prefix('$')?;
    let setting = command.starts_with(|c: char| c.is_ascii_digit()) && command.contains('=');
    if setting
        || command.starts_with("RST")
        || command.starts_with('N')
        || command.starts_with("I=")
    {
        return Some(Cause::ChangesSetting);
    }
    (command == "X").then_some(Cause::Unlocks)
}

/// Every line of `text` prepared, one per job line (an empty string is acknowledged at once and
/// never sent), or the first refused line.
///
/// # Errors
/// [`Refused`] for the first line that must not reach the controller.
pub fn prepare(text: &str) -> Result<Vec<String>, Refused> {
    let mut lines = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = strip(raw);
        if let Some(cause) = check(&line) {
            return Err(Refused {
                line: u32::try_from(i + 1).unwrap_or(u32::MAX),
                cause,
            });
        }
        lines.push(line);
    }
    Ok(lines)
}

/// Whether a prepared line is a `$` command or a probing move, which GRBL runs alone: nothing else
/// is sent while it is in flight (homing takes minutes, `specs/0127` G9; a probe that does not
/// touch raises an alarm that must not leave lines behind it, `specs/3q0n` S7-C9).
#[must_use]
pub fn is_system(line: &str) -> bool {
    line.starts_with('$') || line.to_ascii_uppercase().contains("G38.2")
}

/// Whether a prepared line is a tool change (`M6`, `M06`, or a `T<n>` word, with or without the
/// other): GRBL runs it alone, so a controller that refuses it (`error:20` on grblHAL without a
/// changer) has no job line behind it that would move with the wrong tool (`specs/3q0n` S9-C8).
#[must_use]
pub fn is_tool_change(line: &str) -> bool {
    let stripped = crate::gcode_words::strip(line);
    crate::gcode_words::words(&stripped).is_some_and(|words| {
        words.iter().any(|(letter, value)| {
            *letter == 'T'
                || (*letter == 'M'
                    && crate::gcode_words::number(value).is_some_and(|m| (m - 6.0).abs() < 1e-9))
        })
    })
}

/// The Z of the last `G0` before the line at `index` of the prepared `lines`, in work
/// millimetres (`specs/0161` criterion 99, adrs CN41): a tool change's change height, which the
/// connector rapids back to on a resume after the head moved in the hold. Read backwards from
/// the `M0` to the motion word in force, so a hold costs the lines since it, not the whole job.
/// A Z on a `G53` or `G91` line counts none; `None` when no `G0` named a Z.
#[must_use]
pub fn change_height(lines: &[String], index: usize) -> Option<f64> {
    use crate::gcode_words::{number, words};
    // The Z nearest the `M0` among the lines after the last motion word seen so far.
    let mut nearest: Option<f64> = None;
    for line in lines[..index.min(lines.len())].iter().rev() {
        let upper = line.to_ascii_uppercase();
        let Some(words) = words(&upper) else {
            continue;
        };
        let (mut z, mut motion, mut skip) = (None, None, false);
        for (letter, value) in words {
            // A G number in tenths (`G38.2` is 382), so the groups compare exactly.
            let tenths = number(value).map(|g| (g * 10.0).round());
            match (letter, tenths) {
                ('G', Some(0.0)) => motion = Some(true),
                ('G', Some(10.0 | 20.0 | 30.0 | 800.0)) => motion = Some(false),
                ('G', Some(g)) if (380.0..390.0).contains(&g) => motion = Some(false),
                ('G', Some(530.0 | 910.0)) => skip = true,
                ('Z', _) => z = number(value),
                _ => {}
            }
        }
        let z = z.filter(|_| !skip);
        match motion {
            Some(rapid) => {
                let found = nearest.or(z);
                if rapid && found.is_some() {
                    return found;
                }
                nearest = None;
            }
            None => nearest = nearest.or(z),
        }
    }
    // GRBL powers up in `G0`.
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c99_the_change_height_is_the_last_absolute_rapid_z() {
        let lines = |text: &str| prepare(text).unwrap();
        let job = lines("G21 G90\nG0 Z5\nG1 Z-1 F300\nG0 Z5\nM5\nG0 Z30\nM0\nG0 Z5\n");
        assert_eq!(change_height(&job, 6), Some(30.0));
        assert_eq!(change_height(&job, 3), Some(5.0));
        assert_eq!(change_height(&job, 1), None);
        let modal = lines("G0 X1\nZ12\nG1 Z2 F100\nG91 G0 Z3\nG90 G53 G0 Z-1\nM0\n");
        assert_eq!(change_height(&modal, 2), Some(12.0), "G0 stays in force");
        assert_eq!(
            change_height(&modal, 5),
            Some(12.0),
            "G91 and G53 count none"
        );
        assert_eq!(change_height(&modal, 3), Some(12.0), "the G1 Z is no rapid");
        assert_eq!(
            change_height(&lines("Z7\nM0\n"), 1),
            Some(7.0),
            "GRBL starts in G0"
        );
        let probed = lines("G0 Z20\nG91 G38.2 Z-5 F300\nG90\nZ8\nM0\n");
        assert_eq!(
            change_height(&probed, 4),
            Some(20.0),
            "Z8 runs under G38.2's mode"
        );
    }

    fn refused(text: &str) -> Option<(u32, Cause)> {
        prepare(text).err().map(|r| (r.line, r.cause))
    }

    #[test]
    fn comments_spaces_and_carriage_returns_go_and_empty_lines_stay_as_lines() {
        let lines =
            prepare("; Curvyo job: Hello! ~?\r\nG1 X1 (go!) Y2 ; fast?\r\n\nG0 X0\n(only ~)\nM5")
                .unwrap();
        assert_eq!(lines, ["", "G1X1Y2", "", "G0X0", "", "M5"]);
    }

    #[test]
    fn an_unclosed_comment_ends_the_line() {
        assert_eq!(strip("G1 X1 (no end"), "G1X1");
        assert_eq!(strip("(a)(b)G0"), "G0");
    }

    #[test]
    fn each_refusal_names_its_line_and_cause() {
        let table = [
            ("G1 X1\nG1 X1 !\n", (2, Cause::RealTime)),
            ("M3 S100~\n", (1, Cause::RealTime)),
            ("G0\nG0\nG1 X?\n", (3, Cause::RealTime)),
            ("$32=0\n", (1, Cause::ChangesSetting)),
            ("G0\n$RST=*\n", (2, Cause::ChangesSetting)),
            ("$N0=G21\n", (1, Cause::ChangesSetting)),
            ("$I=mine\n", (1, Cause::ChangesSetting)),
            ("G0\nG0\nG0\n$x\n", (4, Cause::Unlocks)),
            ("$X\n", (1, Cause::Unlocks)),
        ];
        for (text, expected) in table {
            assert_eq!(refused(text), Some(expected), "{text:?}");
        }
        // A second defence behind the job's own ASCII check: control and non-ASCII characters.
        for odd in ["G1X1\u{18}\n", "G0\nG1X\u{e9}\n", "M3\u{7f}\n"] {
            assert_eq!(
                refused(odd).map(|(_, c)| c),
                Some(Cause::NotPrintable),
                "{odd:?}"
            );
        }
        assert_eq!(refused("G0\nG1X\u{e9}\n"), Some((2, Cause::NotPrintable)));
        let long = format!("G1X{}\n", "1".repeat(77));
        assert_eq!(refused(&long), Some((1, Cause::TooLong)));
        let fits = format!("G1X{}\n", "1".repeat(76));
        assert_eq!(prepare(&fits).unwrap()[0].len(), 79);
        // A long comment is removed before the length is measured.
        assert!(prepare(&format!("G0 ({})\n", "x".repeat(200))).is_ok());
    }

    #[test]
    fn homing_and_reading_commands_pass() {
        assert!(prepare("$H\n$$\n$#\n$G\n$I\n$J=G91X1F100\n").is_ok());
        assert!(is_system("$H"));
        assert!(!is_system("G0X0"));
    }

    #[test]
    fn a_tool_change_is_an_m6_or_a_t_word() {
        for line in ["M6", "m06", "T2 M6", "T2M6 (cut)", "T3", "M6 T1"] {
            assert!(is_tool_change(line), "{line}");
        }
        for line in [
            "M5",
            "G1 X5 F300",
            "M3 S12000",
            "G0 Z5",
            "M60",
            "(T2 M6)",
            "",
        ] {
            assert!(!is_tool_change(line), "{line}");
        }
    }

    #[test]
    fn the_first_refused_line_wins() {
        assert_eq!(refused("$X\n$1=2\n"), Some((1, Cause::Unlocks)));
    }

    #[test]
    fn the_texts_follow_the_ux_notes() {
        assert_eq!(Cause::RealTime.text(), "Contains !, ~ or ?");
        assert_eq!(Cause::TooLong.text(), "Longer than 79 characters");
        assert_eq!(Cause::ChangesSetting.text(), "Changes a machine setting");
        assert_eq!(Cause::Unlocks.text(), "Unlocks the machine");
        assert_eq!(Cause::NotPrintable.text(), "Not plain ASCII text");
    }
}
