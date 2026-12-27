//! The refusal of an instruction the typed writers cannot say yet, by its place in the body.

use super::refusal::{Reason, Refusal};

/// What the typed writers cannot say: the instruction, the word and what is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    /// The index in the program's body.
    pub index: usize,
    /// The word, as the refusal names it.
    pub word: String,
    /// Why it is refused.
    pub reason: Reason,
}

impl Unsupported {
    /// `what` cannot be translated yet.
    #[must_use]
    pub fn new(index: usize, what: impl Into<String>) -> Self {
        let what = what.into();
        Self {
            index,
            word: what.clone(),
            reason: Reason::NotTranslated(what),
        }
    }

    /// Output `k` is not mapped on this machine.
    #[must_use]
    pub fn not_mapped(index: usize, k: u16) -> Self {
        Self {
            index,
            word: format!("output {k}"),
            reason: Reason::OutputNotMapped(k),
        }
    }

    /// The add-on `id` is not mapped on this machine.
    #[must_use]
    pub fn addon_not_mapped(index: usize, id: &str) -> Self {
        Self {
            index,
            word: format!("(curvyo addon {id})"),
            reason: Reason::AddonNotMapped(id.to_owned()),
        }
    }

    /// What the machine config cannot write for this job, in its own words.
    #[must_use]
    pub fn config(index: usize, text: String) -> Self {
        Self {
            index,
            word: text.clone(),
            reason: Reason::Config(text),
        }
    }

    /// `word` is outside `range`.
    #[must_use]
    pub fn out_of_range(index: usize, word: String, range: &str) -> Self {
        Self {
            index,
            reason: Reason::OutOfRange(word.clone(), range.to_owned()),
            word,
        }
    }

    /// The refusal for the line the instruction starts on.
    #[must_use]
    pub fn refusal(&self, line: u32) -> Refusal {
        Refusal::new(line, self.word.clone(), self.reason.clone())
    }
}
