//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 1 written by the tester from the
//! criteria alone (S1-C5, S1-C11, S1-C13, S1-C6 value rule): the value shape that may reach a
//! controller, the settings file, the diff tolerance and the role check.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    ErrorCode, Message, Mode, Role, SettingKey, SettingText, SettingWrite, SettingsTable,
    WriteValue, admit, diff, read_text, write_rows, write_text,
};

fn table(rows: &[(u16, &str)]) -> SettingsTable {
    let mut t = SettingsTable::default();
    for (n, v) in rows {
        t.insert(SettingKey::of(*n), SettingText::new(v).unwrap());
    }
    t
}

fn golden() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/machine_settings_grbl.txt"
    );
    std::fs::read_to_string(path).unwrap()
}

/// S1-C6, "values that are not decimal numbers must never reach the controller".
#[test]
fn a_written_value_is_a_plain_decimal_number_and_nothing_else() {
    for good in ["0", "10", "-1", "0.010", "-0.5", "12000", "007"] {
        assert!(WriteValue::new(good).is_ok(), "{good:?} is a number");
    }
    let too_long = "1".repeat(33);
    let bad = [
        "",
        "-",
        ".",
        ".5",
        "5.",
        "+5",
        "1e3",
        "1E3",
        "0x10",
        "NaN",
        "inf",
        "1 2",
        " 1",
        "1 ",
        "1\n$H",
        "1\r",
        "1;$H",
        "1=2",
        "$110",
        "1,5",
        "!",
        "~",
        "?",
        "\u{18}",
        "\u{85}",
        "1\u{0}",
        "--1",
        "1.2.3",
        "１２",
        "Ortur Wi-Fi",
        too_long.as_str(),
    ];
    for text in bad {
        assert!(WriteValue::new(text).is_err(), "{text:?} must be refused");
    }
    assert!(
        WriteValue::new(&"1".repeat(32)).is_ok(),
        "32 bytes is the limit"
    );
}

/// The wire cannot carry a bad value either: the message does not even parse.
#[test]
fn a_write_message_with_a_bad_value_does_not_deserialize() {
    let ok = r#"{"type":"write_settings","rows":[{"key":"$110","value":"700"}]}"#;
    let parsed: Result<Message, _> = serde_json::from_str(ok);
    // The tag spelling is the implementation's; only assert what we can know: a good and a bad
    // row differ in parseability when the good one parses at all.
    if parsed.is_ok() {
        for bad in ["1\\n$H", "1;$H", "abc", "1e3", "$H"] {
            let text = ok.replace("700", bad);
            assert!(
                serde_json::from_str::<Message>(&text).is_err(),
                "{bad:?} parsed"
            );
        }
    }
    let row: Result<SettingWrite, _> = serde_json::from_str(r#"{"key":"$110","value":"1\n$H"}"#);
    assert!(row.is_err(), "a row with a line break in its value parses");
    let row: Result<SettingWrite, _> = serde_json::from_str(r#"{"key":"$110","value":"700"}"#);
    assert!(row.is_ok());
    let row: Result<SettingWrite, _> = serde_json::from_str(r#"{"key":"x110","value":"700"}"#);
    assert!(row.is_err(), "a key that is no setting number parses");
}

#[test]
fn a_key_is_a_dollar_number_in_range() {
    for good in ["110", "$110", " $0 ", "65535"] {
        assert!(good.parse::<SettingKey>().is_ok(), "{good:?}");
    }
    for bad in ["", "$", "$-1", "65536", "$1 10", "11x", "$$", "-1", "$1.5"] {
        assert!(bad.parse::<SettingKey>().is_err(), "{bad:?}");
    }
}

/// S1-C11: Save writes `$n=v` lines sorted by number; Load of that file gives the same table.
#[test]
fn save_is_sorted_by_number_and_loads_back_the_same() {
    let t = table(&[
        (300, "Ortur Wi-Fi"),
        (110, "500.000"),
        (11, "0.010"),
        (0, "10"),
    ]);
    let text = write_text(&t, None);
    assert_eq!(text, "$0=10\n$11=0.010\n$110=500.000\n$300=Ortur Wi-Fi\n");
    let back = read_text(&text);
    assert_eq!(back.table, t);
    assert!(back.skipped_lines.is_empty(), "settings check");
}

/// S1-C11 golden: the real `$$` of the Ortur (with status lines and `ok`) loads; saving it gives
/// only `$n=v` lines, sorted, and loading that again changes nothing.
#[test]
fn the_golden_dollar_dollar_of_the_ortur_loads_and_round_trips() {
    let loaded = read_text(&golden());
    assert!(
        loaded.skipped_lines.is_empty(),
        "{:?}",
        loaded.skipped_lines
    );
    assert!(loaded.table.len() >= 30, "{}", loaded.table.len());
    assert_eq!(
        loaded.table.get(&SettingKey::of(110)).unwrap().as_str(),
        "20040.000"
    );
    assert_eq!(
        loaded.table.get(&SettingKey::of(300)).unwrap().as_str(),
        "Ortur Wi-Fi"
    );
    let saved = write_text(&loaded.table, None);
    let numbers: Vec<u16> = saved
        .lines()
        .map(|l| {
            l.strip_prefix('$')
                .unwrap()
                .split('=')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "{numbers:?}");
    assert_eq!(read_text(&saved).table, loaded.table);
    assert!(
        diff(&loaded.table, &read_text(&saved).table).is_empty(),
        "settings check"
    );
}

/// S1-C11: blank lines and `;` comments are ignored; broken lines are skipped, never fatal, and
/// never turn into a row.
#[test]
fn a_broken_file_is_read_as_far_as_it_goes() {
    let text =
        "; mine\n\n$110=500\n\u{0}\u{1}garbage\n$=5\n$x=1\n$7\n$99999=1\n$111=7\u{7}\n$120 = 30 \n";
    let read = read_text(text);
    assert_eq!(read.table, table(&[(110, "500"), (120, "30")]));
    assert!(!read.skipped_lines.is_empty(), "settings check");
    let empty = read_text("");
    assert!(empty.table.is_empty() && empty.skipped_lines.is_empty());
    let binary = read_text("\u{0}\u{1}\u{2}\u{ff}\n\u{7f}");
    assert!(binary.table.is_empty());
    let huge = format!("$110={}\n", "9".repeat(300));
    assert!(
        read_text(&huge).table.is_empty(),
        "a value over 255 bytes is no row"
    );
}

/// S1-C5/S1-C11/S1-C18: a row is changed when it differs beyond the tolerance, and only then.
#[test]
fn diff_has_a_tolerance_of_half_a_last_printed_digit() {
    let base = table(&[(11, "0.010"), (12, "0.002"), (110, "500.000"), (300, "A")]);
    let other = table(&[(11, "0.0104"), (12, "0.0026"), (110, "500"), (300, "a")]);
    let keys: Vec<String> = diff(&base, &other)
        .iter()
        .map(|c| c.key.to_string())
        .collect();
    assert_eq!(
        keys,
        ["$12", "$300"],
        "0.0004 is the same, 0.0006 is not, text is exact"
    );
    // Negative and zero forms.
    let a = table(&[(1, "0"), (2, "-0.5")]);
    let b = table(&[(1, "0.000"), (2, "-0.500")]);
    assert!(diff(&a, &b).is_empty(), "settings check");
}

/// S1-C18: a row only the controller has is not a change; a row only the file has is, with no
/// old value.
#[test]
fn diff_ignores_rows_the_file_does_not_name() {
    let base = table(&[(110, "500"), (111, "500")]);
    let other = table(&[(110, "500"), (130, "300")]);
    let changes = diff(&base, &other);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].key, SettingKey::of(130));
    assert!(changes[0].from.is_none());
}

/// S1-C17: import writes only differing rows and never a text that is no number.
#[test]
fn import_rows_are_the_differing_numbers_only() {
    let read = table(&[(110, "500.000"), (111, "500"), (300, "A"), (32, "0")]);
    let wanted = table(&[
        (110, "500"),
        (111, "6e2"),
        (300, "B"),
        (32, "1"),
        (120, "10"),
    ]);
    let out = write_rows(&read, &wanted);
    let sent: Vec<(String, String)> = out
        .rows
        .iter()
        .map(|r| (r.key.to_string(), r.value.as_str().to_owned()))
        .collect();
    assert_eq!(
        sent,
        [("$32".into(), "1".into()), ("$120".into(), "10".into())]
    );
    let skipped: Vec<String> = out.skipped.iter().map(ToString::to_string).collect();
    assert_eq!(skipped, ["$111", "$300"]);
    assert_eq!(out.rows[0].base.as_ref().unwrap().as_str(), "0");
}

/// S1-C13: only an owner writes; a member gets `OwnerRequired`, an unpaired client the pairing
/// error; reading stays open to a member.
#[test]
fn a_member_cannot_write_settings_but_reads() {
    let write = Message::WriteSettings {
        rows: Vec::new(),
        reason: None,
        file_base: None,
    };
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &write),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &write), Ok(()));
    assert_eq!(
        admit(Mode::Configured, None, &write),
        Err(ErrorCode::PairingRequired)
    );
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &Message::ReadSettings),
        Ok(())
    );
}
