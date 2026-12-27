//! The lines of the Output check that name one operation each (`ux-notes.md` 11.4, S2b-C5): every
//! operation whose output the machine lacks is a line of its own, beside Export's first refusal.

use super::operation_outputs::{OutputUse, missing_text};
use crate::session::Session;

impl Session {
    /// The lines of the Output check for `refusal`, the one sentence Export is refused with: one
    /// line per operation whose output the config lacks or, with no config held, per operation
    /// (UX 11.4); any other refusal is one line, the connector's first.
    pub(in crate::session) fn output_refusal_lines(
        &self,
        id: &str,
        uses: &[OutputUse],
        refusal: String,
    ) -> Vec<String> {
        let lacking: Vec<String> = match self.config_whole(id) {
            None => uses.iter().map(missing).collect(),
            Some(config) => uses
                .iter()
                .filter(|u| u.output.words(&config.outputs).is_err())
                .map(missing)
                .collect(),
        };
        if lacking.is_empty() {
            vec![refusal]
        } else {
            lacking
        }
    }
}

/// The sentence of the output `used` switches and the machine lacks.
fn missing(used: &OutputUse) -> String {
    missing_text(&used.name, used.output.output)
}
