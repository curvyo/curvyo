//! The marker line a laser job carries for a hook, `(curvyo addon <id> <0-100>)` (ADR gy9m
//! decision 2, R5; criteria 40, 50): strict grammar, single spaces, nothing else.

use super::config::is_addon_id;

/// The longest marker line, in bytes.
pub const MAX_MARKER_BYTES: usize = 64;

const PREFIX: &str = "(curvyo addon ";

/// What a job line is to the streamer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerRead {
    /// Not a marker: sent as it is.
    Line,
    /// A marker for add-on `id` at `value`.
    Marker {
        /// The add-on id.
        id: String,
        /// The flow, 0 to 100.
        value: u8,
    },
    /// It starts like a marker but breaks the grammar: sent on as a comment with a log line.
    Bad,
}

/// What `line` is.
#[must_use]
pub fn read_marker(line: &str) -> MarkerRead {
    let Some(rest) = line.strip_prefix(PREFIX) else {
        return MarkerRead::Line;
    };
    let parsed = (line.len() <= MAX_MARKER_BYTES)
        .then(|| rest.strip_suffix(')'))
        .flatten()
        .and_then(|body| body.split_once(' '))
        .filter(|(id, number)| {
            is_addon_id(id)
                && !number.is_empty()
                && number.bytes().all(|b| b.is_ascii_digit())
                && (number.len() == 1 || !number.starts_with('0'))
        })
        .and_then(|(id, number)| {
            let value: u8 = number.parse().ok().filter(|v| *v <= 100)?;
            Some((id.to_owned(), value))
        });
    match parsed {
        Some((id, value)) => MarkerRead::Marker { id, value },
        None => MarkerRead::Bad,
    }
}

/// Each add-on's last value in the job lines before line `line` (1-based), in the order the
/// add-ons first appear (Restart from line re-applies them, criterion 50).
#[must_use]
pub fn values_before(text: &str, line: u32) -> Vec<(String, u8)> {
    let mut values: Vec<(String, u8)> = Vec::new();
    let before = usize::try_from(line.saturating_sub(1)).unwrap_or(usize::MAX);
    for job_line in text.lines().take(before) {
        if let MarkerRead::Marker { id, value } = read_marker(job_line.trim()) {
            match values.iter_mut().find(|(known, _)| *known == id) {
                Some(entry) => entry.1 = value,
                None => values.push((id, value)),
            }
        }
    }
    values
}
