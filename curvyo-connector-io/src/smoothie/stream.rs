//! The lines of one job as they go to a Smoothieware board, one at a time (`specs/bkdk` S3j-C2,
//! ADR fmbs): the golden less its blank and comment-only lines and the held `M600`.
//!
//! Pure: no clock, no link. Each item carries the job line it stands for, so progress and the
//! restart's line numbers stay the operator's own.

use curvyo_connector_core::gcode_line::{Cause, strip};

/// One step of the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Item {
    /// A line the board gets, as the job wrote it; `job_line` is 0 for a restart's entry.
    Line {
        /// The job's 1-based line, 0 in the entry.
        job_line: u32,
        /// The text, without its line end.
        text: String,
    },
    /// The dialect's tool-change pause (`M600`): not sent, the stream holds here (S3j-C5).
    Change {
        /// The job's line of the pause word.
        job_line: u32,
    },
    /// The entry of a restart is over: the head stands where the job goes on.
    EntryEnd,
}

/// Why a line may not go to the board, with its job line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Refused {
    /// The job line (the restart's first line for an entry line).
    pub(super) line: u32,
    /// The words after "Failed at line n: ".
    pub(super) cause: &'static str,
}

/// The job's items and where the stream stands in them.
#[derive(Debug, Clone)]
pub(super) struct Stream {
    items: Vec<Item>,
    next: usize,
    first_line: u32,
}

/// Why a line is not a G-code line the board takes: console words (`rm`, `reset`, `config-set`)
/// would run as commands, and `!` and `?` act at once (the double's and the board's real-time
/// characters). A comment-only line is not asked (it is dropped before).
fn refusal(stripped: &str) -> Option<&'static str> {
    if !stripped.chars().all(|c| matches!(c, ' '..='~')) {
        return Some(Cause::NotPrintable.text());
    }
    if stripped.contains(['!', '~', '?']) {
        return Some(Cause::RealTime.text());
    }
    let mut chars = stripped.chars();
    let starts_a_word = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'));
    (!starts_a_word).then_some("Not a G-code line")
}

impl Stream {
    /// The stream of `text` from its line `from_line` (1 for a whole job), with the restart's
    /// `entry` lines first.
    ///
    /// # Errors
    /// The first line the board must not get.
    pub(super) fn new(text: &str, entry: &[String], from_line: u32) -> Result<Self, Refused> {
        let first_line = from_line.max(1);
        let mut items = Vec::new();
        for raw in entry {
            let stripped = strip(raw);
            if stripped.is_empty() {
                continue;
            }
            if let Some(cause) = refusal(&stripped) {
                return Err(Refused {
                    line: first_line,
                    cause,
                });
            }
            items.push(Item::Line {
                job_line: 0,
                text: raw.trim_end().to_owned(),
            });
        }
        if !items.is_empty() {
            items.push(Item::EntryEnd);
        }
        for (job_line, raw) in (1_u32..).zip(text.lines()) {
            let stripped = strip(raw);
            if stripped.is_empty() {
                continue;
            }
            // The whole job is checked, also the part before a restart's line.
            if let Some(cause) = refusal(&stripped) {
                return Err(Refused {
                    line: job_line,
                    cause,
                });
            }
            if job_line < first_line {
                continue;
            }
            if stripped.eq_ignore_ascii_case("M600") {
                items.push(Item::Change { job_line });
            } else {
                items.push(Item::Line {
                    job_line,
                    text: raw.trim_end().to_owned(),
                });
            }
        }
        Ok(Self {
            items,
            next: 0,
            first_line,
        })
    }

    /// The job line the stream begins at.
    pub(super) fn first_line(&self) -> u32 {
        self.first_line
    }

    /// The next item, taken; `None` at the end.
    pub(super) fn take(&mut self) -> Option<Item> {
        let item = self.items.get(self.next).cloned();
        self.next += usize::from(item.is_some());
        item
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn lines(stream: &mut Stream) -> Vec<Item> {
        std::iter::from_fn(|| stream.take()).collect()
    }

    fn line(job_line: u32, text: &str) -> Item {
        Item::Line {
            job_line,
            text: text.to_owned(),
        }
    }

    #[test]
    fn s3j_c2_blank_and_comment_lines_are_dropped_and_the_pause_is_held() {
        let text = ";head\nG21 G90\n\nM3 S12000 (on)\n(only a comment)\nM600\nG0 X1\n";
        let mut stream = Stream::new(text, &[], 1).unwrap();
        assert_eq!(
            lines(&mut stream),
            vec![
                line(2, "G21 G90"),
                line(4, "M3 S12000 (on)"),
                Item::Change { job_line: 6 },
                line(7, "G0 X1"),
            ]
        );
    }

    #[test]
    fn s3j_c8_a_restart_streams_the_entry_then_the_job_from_its_line() {
        let text = "G21\nG0 X1\nG0 X2\nG0 X3\n";
        let entry = vec!["G0 Z5".to_owned(), "G0 X2".to_owned()];
        let mut stream = Stream::new(text, &entry, 3).unwrap();
        assert_eq!(stream.first_line(), 3);
        assert_eq!(
            lines(&mut stream),
            vec![
                line(0, "G0 Z5"),
                line(0, "G0 X2"),
                Item::EntryEnd,
                line(3, "G0 X2"),
                line(4, "G0 X3"),
            ]
        );
    }

    #[test]
    fn s3j_c1_a_line_that_would_act_as_a_console_word_or_real_time_character_is_refused() {
        for (text, line, cause) in [
            ("G21\nrm /sd/config\n", 2, "Not a G-code line"),
            ("G21\nG0 X1 ?\n", 2, "Contains !, ~ or ?"),
            ("G21\nG0 X1 \u{18}\n", 2, "Not plain ASCII text"),
        ] {
            let refused = Stream::new(text, &[], 1).unwrap_err();
            assert_eq!(refused, Refused { line, cause });
        }
        // A comment may hold anything.
        assert!(Stream::new("G21 ; rm it? !\n(a ? b)\n", &[], 1).is_ok());
    }
}
