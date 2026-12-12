//! The last ten Mark done of a task, newest first (`specs/zxzg-machine-maintenance` MM9, Frage
//! ckqt B).

use serde::{Deserialize, Serialize};

/// The most entries a task keeps.
pub const HISTORY_LEN: usize = 10;

/// One Mark done: when, the counter then and the interval then, both in the task's unit step
/// (seconds and tenths of an hour, or days and days). The unit is the task's, which never changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneEntry {
    /// When, an RFC 3339 stamp the caller passed in.
    pub at: String,
    /// What the counter read then.
    pub counted: u64,
    /// The interval of that time.
    pub interval: u32,
}

/// Puts `entry` first and drops what is beyond the last ten.
pub(super) fn record(history: &mut Vec<DoneEntry>, entry: DoneEntry) {
    history.insert(0, entry);
    history.truncate(HISTORY_LEN);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_first_and_an_eleventh_drops_the_oldest() {
        let mut history = Vec::new();
        for n in 0..11_u32 {
            record(
                &mut history,
                DoneEntry {
                    at: format!("t{n}"),
                    counted: u64::from(n),
                    interval: 1,
                },
            );
        }
        assert_eq!(history.len(), HISTORY_LEN);
        assert_eq!(history[0].at, "t10");
        assert_eq!(history[9].at, "t1");
    }
}
