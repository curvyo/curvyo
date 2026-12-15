//! Our own parsing of the console's answers (the words are unverified, see `console.rs`).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{SettingKey, SettingWrite, WriteValue};

use super::console::{self, Answers, MAX_ANSWER};

fn row(key: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: format!("smoothie:{key}").parse::<SettingKey>().unwrap(),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

#[test]
fn s10b_c03_an_answer_ends_at_the_line_ok_and_keeps_the_bytes_before_it() {
    let mut answers = Answers::default();
    assert_eq!(answers.feed(b"a 1\r\nb").unwrap(), None);
    assert_eq!(
        answers.feed(b" 2\r\nok\r\nrest").unwrap(),
        Some(b"a 1\r\nb 2\r\n".to_vec())
    );
    // A line that merely starts with ok, or holds ok, is part of the answer.
    assert_eq!(answers.feed(b"").unwrap(), None);
    answers.clear();
    assert_eq!(
        answers.feed(b"okay\r\nnot ok\r\nok\n").unwrap(),
        Some(b"okay\r\nnot ok\r\n".to_vec())
    );
    // An answer too long for a config is an error, not a buffer that grows.
    answers.clear();
    assert!(answers.feed(&vec![b'x'; MAX_ANSWER + 1]).is_err());
}

#[test]
fn s10b_c03_a_read_back_is_the_last_word_of_the_line_that_holds_the_key() {
    let answer = b"alpha_steps_per_mm is set to 80.5\r\n";
    assert_eq!(
        console::value_of(answer, "alpha_steps_per_mm")
            .unwrap()
            .as_str(),
        "80.5"
    );
    assert!(console::took(answer, &row("alpha_steps_per_mm", "80.500")).is_ok());
    let err = console::took(answer, &row("alpha_steps_per_mm", "81")).unwrap_err();
    assert_eq!(
        err,
        "alpha_steps_per_mm reads back 80.5, sent 81. Write stopped."
    );
    assert!(console::took(b"nothing\r\n", &row("acceleration", "1")).is_err());
    assert_eq!(
        console::error_line(b"error: no such key\r\n").as_deref(),
        Some("error: no such key")
    );
    assert_eq!(console::error_line(b"fine\r\n"), None);
}

#[test]
fn s10b_c03_the_lines_sent_are_the_three_console_commands_and_stop() {
    assert_eq!(console::cat("/sd/config"), "cat /sd/config\r\n");
    assert_eq!(
        console::config_set("alpha_steps_per_mm", "80.5"),
        "config-set sd alpha_steps_per_mm 80.5\r\n"
    );
    assert_eq!(
        console::config_get("acceleration"),
        "config-get sd acceleration\r\n"
    );
    assert_eq!(console::STOP, "M112\r\n");
    assert_eq!(
        console::console_key(&"smoothie:alpha_min".parse().unwrap()),
        "alpha_min"
    );
}
