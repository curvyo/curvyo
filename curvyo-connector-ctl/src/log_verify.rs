//! `log verify` (`specs/yccg-cloud` criterion 89): the hash chain of `admin.log` and `jobs.log`,
//! read from the state directory on the connector's host.

use std::fmt::Write as _;
use std::path::Path;

use curvyo_connector_core::log_chain::{self, BreakKind, Report};

use crate::error::CtlError;

/// The state directory of the systemd service (`StateDirectory=curvyo-connector`).
pub const SERVICE_STATE_DIR: &str = "/var/lib/curvyo-connector";

/// The two logs, in the order they are reported.
const LOGS: [&str; 2] = ["admin.log", "jobs.log"];

/// One log's line: "admin.log: 12 lines, chain intact (lines 1 to 3 before chaining)".
#[must_use]
pub fn report_line(file: &str, report: &Report) -> String {
    let mut text = format!("{file}: {} lines", report.lines);
    if !report.chained {
        let _ = write!(text, ", not chained yet");
        return text;
    }
    match &report.first_break {
        None => {
            let _ = write!(text, ", chain intact");
            if report.before_chaining > 0 {
                let _ = write!(
                    text,
                    " (lines 1 to {} before chaining)",
                    report.before_chaining
                );
            }
        }
        Some(found) => {
            let kind = match found.kind {
                BreakKind::Changed => "changed",
                BreakKind::Removed => "removed",
                BreakKind::Inserted => "inserted",
            };
            let _ = write!(text, ", chain broken at line {}: {kind}", found.line);
        }
    }
    text
}

/// `log verify [--state-dir <dir>]`: one line per log; refused (exit 1) when a chain is broken.
///
/// # Errors
/// A file that cannot be read, or a broken chain.
pub fn verify(dir: &Path) -> Result<String, CtlError> {
    let mut text = String::new();
    let mut broken = false;
    for file in LOGS {
        let path = dir.join(file);
        let content = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = writeln!(text, "{file}: not written yet");
                continue;
            }
            Err(e) => return Err(CtlError::refused(format!("{}: {e}", path.display()))),
        };
        let report = log_chain::verify(&content);
        broken |= !report.intact();
        let _ = writeln!(text, "{}", report_line(file, &report));
    }
    if broken {
        Err(CtlError::refused(text.trim_end().to_owned()))
    } else {
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../curvyo-connector-core/tests/fixtures/log_chain"
    );

    fn line_of(fixture: &str) -> String {
        let text = std::fs::read_to_string(Path::new(FIXTURES).join(fixture)).unwrap();
        report_line("admin.log", &log_chain::verify(&text))
    }

    /// Criterion 89: the words of an intact, a changed, a removed and an inserted chain.
    #[test]
    fn d1_the_report_names_the_first_break_and_its_kind() {
        assert!(line_of("admin_chained.log").contains(", chain intact"));
        assert!(line_of("admin_changed.log").ends_with("chain broken at line 3: changed"));
        assert!(line_of("admin_removed.log").ends_with("chain broken at line 4: removed"));
        assert!(line_of("admin_inserted.log").ends_with("chain broken at line 5: inserted"));
    }

    #[test]
    fn d1_a_directory_with_a_changed_log_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = Path::new(FIXTURES);
        std::fs::copy(
            fixture.join("admin_chained.log"),
            dir.path().join("admin.log"),
        )
        .unwrap();
        let ok = verify(dir.path()).unwrap();
        assert!(ok.contains("admin.log: ") && ok.contains("jobs.log: not written yet"));
        std::fs::copy(
            fixture.join("admin_changed.log"),
            dir.path().join("admin.log"),
        )
        .unwrap();
        let refused = verify(dir.path()).unwrap_err().to_string();
        assert!(
            refused.contains("chain broken at line 3: changed"),
            "{refused}"
        );
    }
}
