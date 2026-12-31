//! The `--machine` option, which stands before or after the command and which only the commands
//! about a machine take (`specs/0177` criterion 32).

use super::usage;
use crate::error::CtlError;
use crate::help::command_help;

const OPTION: &str = "--machine";

/// The commands that act on one machine.
const ON_A_MACHINE: [&str; 12] = [
    "status",
    "confirm-start",
    "stop",
    "unlock",
    "jobs",
    "points",
    "goto",
    "hook",
    "jog",
    "settings",
    "tools",
    "fixed",
];

/// The words of a line without `--machine <name|id>`, and its value.
///
/// # Errors
/// A usage error: no value, the option twice, or a command that takes no machine.
pub fn take_machine(words: &[String]) -> Result<(Vec<String>, Option<String>), CtlError> {
    let mut rest = Vec::with_capacity(words.len());
    let mut machine = None;
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word != OPTION {
            rest.push(word.clone());
        } else if machine.is_some() {
            return Err(CtlError::usage("--machine is given twice"));
        } else {
            let value = words
                .next()
                .ok_or_else(|| CtlError::usage("--machine needs a value"))?;
            machine = Some(value.clone());
        }
    }
    if machine.is_some()
        && let Some(help) = rest.first().and_then(|w| command_help(w))
        && !ON_A_MACHINE.contains(&help.name)
    {
        return Err(usage(
            help.name,
            format!("{} takes no --machine", help.name),
        ));
    }
    Ok((rest, machine))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// Criterion 32: the option stands anywhere, once, with a value.
    #[test]
    fn c32_machine_stands_before_or_after_the_command() {
        for line in ["--machine Router stop", "stop --machine Router"] {
            let (rest, machine) = take_machine(&words(line)).unwrap();
            assert_eq!((rest, machine.as_deref()), (words("stop"), Some("Router")));
        }
        for line in ["stop --machine", "--machine a stop --machine b"] {
            assert_eq!(take_machine(&words(line)).unwrap_err().exit_code(), 2);
        }
    }
}
