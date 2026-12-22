//! The words for how a program ended, from the numbers the app read off the process.

/// "exit code 101" or "signal 9"; `None` when the system gave neither (the app passes plain numbers,
/// the core knows no process types).
#[must_use]
pub fn exit_text(code: Option<i32>, signal: Option<i32>) -> Option<String> {
    match (code, signal) {
        (_, Some(signal)) => Some(format!("signal {signal}")),
        (Some(code), None) => Some(format!("exit code {code}")),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::exit_text;

    #[test]
    fn a_code_a_signal_or_nothing_has_its_words() {
        assert_eq!(exit_text(Some(101), None).as_deref(), Some("exit code 101"));
        assert_eq!(exit_text(Some(0), None).as_deref(), Some("exit code 0"));
        assert_eq!(exit_text(None, Some(9)).as_deref(), Some("signal 9"));
        assert_eq!(exit_text(None, None), None);
    }
}
