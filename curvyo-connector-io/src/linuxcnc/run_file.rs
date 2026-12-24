//! The file `LinuxCNC` opens for a run: the held job's text, or an entry file (the entry's lines,
//! then the job from its line, ADR 3vpj decision 9). The connector writes it itself, before `set
//! open`, so the job store's own thread cannot be late; an absolute path is compared with
//! `get program` to the byte.

use std::path::PathBuf;

use curvyo_connector_core::Job;

use super::run::LineMap;
use crate::settings_file::FileSystem;

/// The extension of the file `LinuxCNC` opens (S1-C30 checked `.ngc` and `.gcode` on the simulator).
pub const EXTENSION: &str = "ngc";

/// Where the run files are and how they are written.
pub(super) struct Runs {
    dir: PathBuf,
    fs: Box<dyn FileSystem>,
    last: Option<PathBuf>,
    /// Opens so far, after `born`: each file has a name of its own, so `get program` can never name
    /// an old one, also one a connector that ran before this start left.
    opened: u32,
    /// When these files began, in microseconds since the epoch.
    born: u128,
}

impl Runs {
    pub(super) fn new(dir: PathBuf, fs: Box<dyn FileSystem>) -> Self {
        Self {
            dir,
            fs,
            last: None,
            opened: 0,
            born: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_micros()),
        }
    }

    /// Writes the file of `job`, whole or from `from` with its entry lines first; the path and the
    /// map of file lines to job lines, or the words of what failed.
    pub(super) fn write(
        &mut self,
        job: &Job,
        from: Option<(u32, &[String])>,
    ) -> Result<(String, LineMap), String> {
        let dir = std::path::absolute(&self.dir)
            .map_err(|e| format!("Cannot write the job file: {e}"))?;
        self.fs
            .create_dir_all(&dir)
            .map_err(|e| format!("Cannot write the job file: {e}"))?;
        self.opened = self.opened.wrapping_add(1);
        let path = dir.join(format!(
            "run-{}-{:x}-{}.{EXTENSION}",
            job.job_id, self.born, self.opened
        ));
        let Some(path_text) = path.to_str().filter(|p| p.chars().all(|c| !c.is_control())) else {
            return Err("The job file's path is not plain text".to_owned());
        };
        let (text, map) = match from {
            None => (
                job.text.to_string(),
                LineMap {
                    entry_lines: 0,
                    from_line: 1,
                },
            ),
            Some((line, entry)) => entry_text(&job.text, line, entry),
        };
        let _ = self.fs.remove(&path);
        self.fs
            .write_new(&path, text.as_bytes())
            .map_err(|e| format!("Cannot write the job file: {e}"))?;
        // The previous file goes only now: a failed write leaves it, and no run names it again.
        if let Some(old) = self.last.replace(path.clone()) {
            let _ = self.fs.remove(&old);
        }
        Ok((path_text.to_owned(), map))
    }
}

/// The 1-based lines of `text` that hold an `M6` outside a comment: where a tool-change wait is
/// shown (never a reason for a wait; the controller's pin alone says that).
pub(super) fn m6_lines(text: &str) -> Vec<u32> {
    let mut lines = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let mut code = String::new();
        let mut depth = 0_u32;
        for c in raw.chars() {
            match c {
                ';' if depth == 0 => break,
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ if depth == 0 => code.push(c.to_ascii_uppercase()),
                _ => {}
            }
        }
        let has_m6 = code.match_indices('M').any(|(at, _)| {
            let digits: String = code[at + 1..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse::<u32>() == Ok(6)
        });
        if has_m6 && let Ok(n) = u32::try_from(index + 1) {
            lines.push(n);
        }
    }
    lines
}

/// The entry lines, then the job's lines from `from` on (1-based), each line ended.
fn entry_text(job: &str, from: u32, entry: &[String]) -> (String, LineMap) {
    let mut text = String::new();
    for line in entry {
        text.push_str(line);
        text.push('\n');
    }
    let skip = usize::try_from(from.saturating_sub(1)).unwrap_or(usize::MAX);
    for line in job.lines().skip(skip) {
        text.push_str(line);
        text.push('\n');
    }
    let entry_lines = u32::try_from(entry.len()).unwrap_or(u32::MAX);
    (
        text,
        LineMap {
            entry_lines,
            from_line: from.max(1),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::RealFs;
    use curvyo_connector_core::{Dialect, JobKind, JobMode};

    fn job() -> Job {
        Job {
            job_id: uuid::Uuid::from_u128(5),
            name: "part".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            text: "G0 X1\nG0 X2\n".into(),
        }
    }

    #[test]
    fn m6_lines_names_the_changes_and_not_comments_or_other_m_words() {
        let text = "G0 X1\nT2 M6\n(M6 later)\nM60\nm06 ; x\nG1 X2 M3\nM66 P0\nT1 M06\n";
        assert_eq!(m6_lines(text), [2, 5, 8]);
    }

    #[test]
    fn every_open_of_a_job_has_a_name_of_its_own_and_the_old_file_goes_after_the_new_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut runs = Runs::new(dir.path().to_path_buf(), Box::new(RealFs));
        let (first, _) = runs.write(&job(), None).unwrap();
        let (second, map) = runs
            .write(&job(), Some((2, &["G0 Z5".to_owned()])))
            .unwrap();
        assert_ne!(first, second, "a failed open must not find the old program");
        assert!(!std::path::Path::new(&first).exists());
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "G0 Z5\nG0 X2\n");
        assert_eq!(map.entry_lines, 1);
    }
}
