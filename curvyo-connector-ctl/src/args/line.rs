//! The split of one command's words by what that command takes.

use super::{Target, usage};
use crate::error::CtlError;

/// What one command takes: the options with a value, the flags without one, the most
/// positionals.
fn shape(command: &str) -> Option<(&'static [&'static str], &'static [&'static str], usize)> {
    Some(match command {
        "analyse" => (&["--accel", "--rapid"], &[], 1),
        "identify" | "ports" => (&["--insecure"], &[], 1),
        "apply-config" => (&["--insecure", "-f", "--fingerprint"], &[], 1),
        "enrol" => (&["--cloud"], &["--replace"], 1),
        "get-config" | "status" | "stop" | "unlock" | "clients" | "logout" | "whoami" | "cloud" => {
            (&[], &[], 1)
        }
        "confirm-start" | "revoke" | "fixed" => (&[], &[], 2),
        "jobs" | "audit" => (&["--last"], &[], 1),
        "pair" => (&["--name"], &["--owner"], 1),
        "reset" | "rotate" => (&["--confirm"], &[], 1),
        "log" => (&["--state-dir"], &[], 1),
        "login" => (&["--code"], &[], 1),
        "version" => (&[], &[], 0),
        "settings" => (
            &["--connector", "-f", "--commanded", "--measured", "--again"],
            &["--all", "--write", "--yes"],
            usize::MAX,
        ),
        "goto" => (&["--connector", "--x", "--y", "--z"], &[], usize::MAX),
        "hook" => (&["--connector", "--id", "--arg"], &[], usize::MAX),
        "jog" | "tools" => (&["--connector"], &[], usize::MAX),
        "points" => (
            &["--connector", "--x", "--y", "--z", "--axes", "--raise"],
            &["--here", "--lower"],
            usize::MAX,
        ),
        _ => return None,
    })
}

pub(super) struct Line {
    pub(super) values: Vec<(String, String)>,
    pub(super) flags: Vec<String>,
    pub(super) positionals: Vec<String>,
}

impl Line {
    pub(super) fn value(&self, option: &str) -> Option<String> {
        self.values
            .iter()
            .find(|(o, _)| o == option)
            .map(|(_, v)| v.clone())
    }

    /// Every value of a repeated option, in order.
    pub(super) fn all(&self, option: &str) -> Vec<String> {
        self.values
            .iter()
            .filter(|(o, _)| o == option)
            .map(|(_, v)| v.clone())
            .collect()
    }

    pub(super) fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }

    pub(super) fn first(&self) -> Option<String> {
        self.positionals.first().cloned()
    }
}

pub(super) fn split(command: &'static str, words: &[String]) -> Result<Line, CtlError> {
    let (with_value, flags, most) =
        shape(command).ok_or_else(|| CtlError::usage(format!("unknown command {command}")))?;
    let mut line = Line {
        values: Vec::new(),
        flags: Vec::new(),
        positionals: Vec::new(),
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if with_value.contains(&word.as_str()) {
            let value = words
                .next()
                .ok_or_else(|| usage(command, format!("{word} needs a value")))?;
            line.values.push((word.clone(), value.clone()));
        } else if flags.contains(&word.as_str()) {
            line.flags.push(word.clone());
        } else if word.starts_with('-') && word.len() > 1 {
            return Err(usage(command, format!("unknown option {word}")));
        } else if line.positionals.len() < most {
            line.positionals.push(word.clone());
        } else {
            return Err(usage(command, format!("unexpected argument {word}")));
        }
    }
    Ok(line)
}

pub(super) fn target(line: &Line) -> Target {
    match line.value("--insecure") {
        Some(address) => Target::Insecure(address),
        None => Target::Known(line.first()),
    }
}
