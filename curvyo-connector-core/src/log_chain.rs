//! The hash chain of the connector's append-only logs (`admin.log`, `jobs.log`; ADR m3wr decision
//! 6, `specs/yccg-cloud/adrs.md` §d.2.10): the line format and its check.
//!
//! A log gets one header line `#chain v1 id=<32 hex>` (16 random bytes the caller passes) after
//! whatever it held before; every later line ends with ` n=<n> prev=<64 hex>`, `n` counting from
//! 1 and `prev` the SHA-256 of the previous line's bytes without its line end (the header's for
//! line 1). `n` tells a removal (a gap) from a change (a hash mismatch with continuous `n`) and an
//! insertion (a repeated or decreasing `n`). The last line of a log can only be checked against a
//! head held elsewhere (the owner apps').

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The start of the header line, followed by the file id in 32 lower-case hex characters.
pub const CHAIN_HEADER: &str = "#chain v1 id=";
/// The bytes of the file id.
pub const CHAIN_ID_BYTES: usize = 16;

/// The SHA-256 of `line` (without its line end) in 64 lower-case hex characters.
#[must_use]
pub fn line_hash(line: &str) -> String {
    Sha256::digest(line.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// The header line for the file id `id`.
#[must_use]
pub fn header(id: [u8; CHAIN_ID_BYTES]) -> String {
    id.iter().fold(String::from(CHAIN_HEADER), |mut line, b| {
        let _ = write!(line, "{b:02x}");
        line
    })
}

/// The last line of a chained log: its number (0 for the header) and its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogHead {
    /// The line's `n`; 0 when the header is the last line.
    pub n: u64,
    /// The SHA-256 of the line, 64 lower-case hex characters.
    pub hash: String,
}

impl LogHead {
    /// The head right after `header_line` was written.
    #[must_use]
    pub fn of_header(header_line: &str) -> Self {
        Self {
            n: 0,
            hash: line_hash(header_line),
        }
    }

    /// The line that follows this head for the entry `entry`, and the head after it.
    #[must_use]
    pub fn next(&self, entry: &str) -> (String, Self) {
        let n = self.n + 1;
        let line = format!("{entry} n={n} prev={}", self.hash);
        let hash = line_hash(&line);
        (line, Self { n, hash })
    }
}

/// Whether `line` is a chain header.
#[must_use]
pub fn is_header(line: &str) -> bool {
    line.strip_prefix(CHAIN_HEADER)
        .is_some_and(|id| id.len() == 2 * CHAIN_ID_BYTES && id.bytes().all(is_lower_hex))
}

fn is_lower_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
}

/// Splits a chained line into its entry, `n` and `prev`; `None` for a line without the chain
/// fields.
#[must_use]
pub fn split(line: &str) -> Option<(&str, u64, &str)> {
    let (rest, prev) = line.rsplit_once(" prev=")?;
    if prev.len() != 64 || !prev.bytes().all(is_lower_hex) {
        return None;
    }
    let (entry, n) = rest.rsplit_once(" n=")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || n.starts_with('0') {
        return None;
    }
    Some((entry, n.parse().ok()?, prev))
}

/// The entry of a log line as the readers of the log see it: the header is `None`, a chained
/// line loses its chain fields, a line from before chaining stays as it is.
#[must_use]
pub fn entry(line: &str) -> Option<&str> {
    if is_header(line) {
        return None;
    }
    Some(split(line).map_or(line, |(entry, _, _)| entry))
}

/// The entries of a whole log text, one per line with its line end, header dropped and chain
/// fields stripped: what the log said before it was chained (for readers and tests).
#[must_use]
pub fn entries(text: &str) -> String {
    text.lines()
        .filter_map(entry)
        .fold(String::new(), |mut all, line| {
            all.push_str(line);
            all.push('\n');
            all
        })
}

/// The head a log ends in, read from its text: `None` when it has no header yet (the writer
/// appends one first). After the header the last line must carry the chain fields; a last line
/// that does not is counted as if chained, so a writer continues after it and the check reports it.
#[must_use]
pub fn head_of(text: &str) -> Option<LogHead> {
    let mut chained = false;
    let mut head = None;
    for line in text.lines() {
        if !chained {
            if is_header(line) {
                chained = true;
                head = Some(LogHead::of_header(line));
            }
            continue;
        }
        let n = split(line).map_or_else(
            || head.as_ref().map_or(1, |h: &LogHead| h.n + 1),
            |(_, n, _)| n,
        );
        head = Some(LogHead {
            n,
            hash: line_hash(line),
        });
    }
    head
}

/// Whether the connector's log, now ending in `now`, continues the head `seen` an owner app held
/// (`specs/yccg-cloud` criterion 81, ux-notes 22.10): `since` are the raw lines `GetLogSince { n:
/// seen.n }` returned (the line `seen.n` first, the header for 0). True when `now` is `seen`, or
/// when the first line hashes to `seen`, every later line names its predecessor and the next `n`,
/// and the last one is `now`.
#[must_use]
pub fn continues(seen: &LogHead, since: &[String], now: &LogHead) -> bool {
    if now == seen {
        return true;
    }
    if now.n <= seen.n {
        return false;
    }
    let Some((first, rest)) = since.split_first() else {
        return false;
    };
    if line_hash(first) != seen.hash {
        return false;
    }
    let mut head = seen.clone();
    for line in rest {
        let Some((_, n, prev)) = split(line) else {
            return false;
        };
        if n != head.n + 1 || prev != head.hash {
            return false;
        }
        head = LogHead {
            n,
            hash: line_hash(line),
        };
        if head == *now {
            return true;
        }
    }
    false
}

/// What kind of break the check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    /// A line no longer hashes to its successor's `prev`, or lost its chain fields.
    Changed,
    /// A gap in `n`.
    Removed,
    /// A repeated or decreasing `n`, or a second header.
    Inserted,
}

/// The first break: the line number in the file (from 1) and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Break {
    /// The file's line number of the changed line, or of the first line after a gap or of the
    /// inserted line.
    pub line: usize,
    /// The kind.
    pub kind: BreakKind,
}

/// The result of [`verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Every line of the file, the header included.
    pub lines: usize,
    /// The lines before the header, which no chain covers.
    pub before_chaining: usize,
    /// Whether the file has a header at all.
    pub chained: bool,
    /// The first break, if any.
    pub first_break: Option<Break>,
}

impl Report {
    /// Whether the chain is intact (a file without a header is intact: nothing claims a chain).
    #[must_use]
    pub fn intact(&self) -> bool {
        self.first_break.is_none()
    }
}

/// Checks a whole log.
#[must_use]
pub fn verify(text: &str) -> Report {
    let mut report = Report {
        lines: 0,
        before_chaining: 0,
        chained: false,
        first_break: None,
    };
    let mut head: Option<LogHead> = None;
    for (index, line) in text.lines().enumerate() {
        report.lines += 1;
        let number = index + 1;
        let Some(previous) = head.as_ref() else {
            if is_header(line) {
                report.chained = true;
                head = Some(LogHead::of_header(line));
            } else {
                report.before_chaining += 1;
            }
            continue;
        };
        if report.first_break.is_none() {
            report.first_break = check_line(previous, line, number);
        }
        let n = split(line).map_or(previous.n + 1, |(_, n, _)| n);
        head = Some(LogHead {
            n,
            hash: line_hash(line),
        });
    }
    report
}

fn check_line(previous: &LogHead, line: &str, number: usize) -> Option<Break> {
    let found = |line, kind| Some(Break { line, kind });
    if is_header(line) {
        return found(number, BreakKind::Inserted);
    }
    let Some((_, n, prev)) = split(line) else {
        return found(number, BreakKind::Changed);
    };
    let expected = previous.n + 1;
    if n > expected {
        found(number, BreakKind::Removed)
    } else if n < expected {
        found(number, BreakKind::Inserted)
    } else if prev != previous.hash {
        // The line before no longer hashes to what this one recorded.
        found(number - 1, BreakKind::Changed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chained(entries: &[&str]) -> String {
        let head_line = header([0xab; CHAIN_ID_BYTES]);
        let mut head = LogHead::of_header(&head_line);
        let mut text = format!("old line\n{head_line}\n");
        for entry in entries {
            let (line, next) = head.next(entry);
            text.push_str(&line);
            text.push('\n');
            head = next;
        }
        text
    }

    #[test]
    fn a_written_chain_verifies_and_its_head_is_the_last_line() {
        let text = chained(&["a\tb", "c", "d"]);
        let report = verify(&text);
        assert_eq!(
            (report.lines, report.before_chaining, report.chained),
            (5, 1, true)
        );
        assert!(report.intact());
        let last = text.lines().last().unwrap();
        assert_eq!(
            head_of(&text),
            Some(LogHead {
                n: 3,
                hash: line_hash(last)
            })
        );
        assert_eq!(entry(last), Some("d"));
        assert_eq!(entry(text.lines().nth(1).unwrap()), None);
        assert_eq!(entry("old line"), Some("old line"));
    }

    #[test]
    fn a_changed_a_removed_and_an_inserted_line_are_found() {
        let text = chained(&["one", "two", "three", "four"]);
        let lines: Vec<&str> = text.lines().collect();
        let changed = text.replacen("two n=2", "tw0 n=2", 1);
        assert_eq!(
            verify(&changed).first_break,
            Some(Break {
                line: 4,
                kind: BreakKind::Changed
            })
        );
        let removed = text.replacen(&format!("{}\n", lines[3]), "", 1);
        assert_eq!(
            verify(&removed).first_break,
            Some(Break {
                line: 4,
                kind: BreakKind::Removed
            })
        );
        let inserted = text.replacen(lines[4], &format!("{}\n{}", lines[3], lines[4]), 1);
        assert_eq!(
            verify(&inserted).first_break,
            Some(Break {
                line: 5,
                kind: BreakKind::Inserted
            })
        );
        let stripped = text.replacen(lines[2], "one", 1);
        assert_eq!(
            verify(&stripped).first_break.map(|b| b.kind),
            Some(BreakKind::Changed)
        );
    }

    /// `specs/yccg-cloud` criterion 81 (ux-notes 22.10): an owner app's head is continued by the
    /// lines `GetLogSince { n }` returns only when they start at that line and chain to the
    /// connector's head now.
    #[test]
    fn d3_81_the_lines_since_a_seen_head_continue_it_or_they_do_not() {
        let text = chained(&["one", "two", "three", "four"]);
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let head = |i: usize| LogHead {
            n: u64::try_from(i).unwrap() - 1,
            hash: line_hash(&lines[i]),
        };
        let seen = head(2);
        let now = head(5);
        let since: Vec<String> = lines[2..].to_vec();
        assert!(continues(&seen, &since, &now));
        assert!(
            continues(&seen, &[], &seen),
            "an unchanged head needs no lines"
        );
        assert!(
            continues(&head(1), &lines[1..], &now),
            "from the header (n = 0)"
        );
        assert!(
            !continues(&now, &[], &seen),
            "a shorter log does not continue"
        );
        let other = LogHead {
            n: seen.n,
            hash: line_hash("x"),
        };
        assert!(
            !continues(&other, &[], &seen),
            "the same n with another hash"
        );
        let changed = text.replacen("two n=2", "tw0 n=2", 1);
        let changed: Vec<String> = changed.lines().skip(2).map(str::to_owned).collect();
        assert!(!continues(&seen, &changed, &now), "the seen line changed");
        let mut gap = since.clone();
        gap.remove(1);
        assert!(!continues(&seen, &gap, &now), "a removed line");
        assert!(
            !continues(&seen, &since[..2], &now),
            "lines that stop short of the head"
        );
    }

    #[test]
    fn a_log_without_a_header_has_no_head_and_claims_nothing() {
        assert_eq!(head_of("a\nb\n"), None);
        let report = verify("a\nb\n");
        assert!(!report.chained && report.intact());
        assert_eq!(report.before_chaining, 2);
        assert!(!is_header("#chain v1 id=AB"));
        assert_eq!(split("x n=01 prev=00"), None);
    }
}
