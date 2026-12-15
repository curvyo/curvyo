//! Slice 10c, the Duet `config.g` model: S10c-C1 (rows, bytes, golden diff), S10c-C2 (the
//! override named), S10c-C8 (core covers parser, diff and the row model).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::ini::{Hold, IniError, unified_diff};
use curvyo_connector_core::{
    CONFIG_FORMAT, ConnectorConfig, ControllerConfig, KeyKind, SettingKey, SettingWrite,
    SettingsSource, WriteValue, apply_for, duet_config_g, duet_words, file_entry_of, parse_for,
    plan_for, review_for, rows_for,
};

const SOURCE: SettingsSource = SettingsSource::DuetConfigG;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/duet/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn key(text: &str) -> SettingKey {
    format!("duet:{text}").parse().unwrap()
}

fn row(k: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(k),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

#[test]
fn s10c_c01_each_parameter_of_a_recognised_line_is_a_row() {
    let table = rows_for(SOURCE, &fixture("config.g"));
    let get = |k: &str| table.get(&key(k)).map(ToString::to_string);
    assert_eq!(get("M92.X").as_deref(), Some("80.00"));
    assert_eq!(get("M92.Z").as_deref(), Some("400.00"));
    assert_eq!(get("M203.Y").as_deref(), Some("6000.00"));
    assert_eq!(get("M201.Z").as_deref(), Some("100.00"));
    assert_eq!(get("M566.X").as_deref(), Some("300.00"));
    // The two `M208` lines are two codes by their `S` word (`S0` is the code without `S`, `M208`)
    // and both stay rows.
    assert_eq!(get("M208S1.X").as_deref(), Some("0"));
    assert_eq!(get("M208S1.Y").as_deref(), Some("0"));
    assert_eq!(get("M208.X").as_deref(), Some("300"));
    assert_eq!(get("M208.Z").as_deref(), Some("100"));
    // Lower case reads as the same code and letter (the `M208` line with `s0` is written in
    // lower case); a line number in front (`N10 M92 ...`) is skipped.
    assert_eq!(get("M208.Y").as_deref(), Some("200"));
    // A line of another code has no row (M550, M906, G90).
    assert!(table.iter().all(|(k, _)| !k.to_string().contains("M550")));
    assert!(table.iter().all(|(k, _)| !k.to_string().contains("M906")));
    // Words and the key's kind.
    assert_eq!(
        file_entry_of(&key("M92.X")).unwrap().words,
        "X steps per mm"
    );
    assert_eq!(
        key("M208S1.Y").kind(),
        KeyKind::Duet {
            code: "M208S1".to_owned(),
            letter: 'Y'
        }
    );
    assert_eq!(duet_words("M92", 'X'), "M92 X");
    assert_eq!(duet_words("M208S1", 'Y'), "M208 S1 Y");
}

#[test]
fn s10c_c01_parse_then_write_nothing_gives_identical_bytes_and_a_change_is_a_golden_diff() {
    for name in ["config.g", "config_crlf.g"] {
        let text = fixture(name);
        assert_eq!(apply_for(SOURCE, &text, &[]).unwrap(), text, "{name}");
    }
    let text = fixture("config.g");
    let changed = apply_for(
        SOURCE,
        &text,
        &[row("M92.X", "80.50"), row("M201.X", "450")],
    )
    .unwrap();
    assert_eq!(changed, fixture("config_changed.g"));
    let diff = unified_diff(&text, &changed, "config.g");
    assert!(diff.contains("-N10 M92 X80.00 Y80.00 Z400.00"), "{diff}");
    assert!(diff.contains("+N10 M92 X80.50 Y80.00 Z400.00"), "{diff}");
    // CRLF text: line ends stay, only the value bytes change.
    let crlf = fixture("config_crlf.g");
    let out = apply_for(SOURCE, &crlf, &[row("M201.X", "700")]).unwrap();
    assert_eq!(out, crlf.replace("M201 X500.00", "M201 X700"));
}

#[test]
fn s10c_c01_comments_strings_and_odd_lines_are_kept_and_never_written() {
    // A `;` inside quotes is no comment; a comment hides what follows it.
    let text = "M550 P\"a;b\" ; M92 X1\nM92 X80 ; Y90\n";
    let table = rows_for(SOURCE, text);
    assert_eq!(table.len(), 1);
    assert_eq!(table.get(&key("M92.X")).unwrap().as_str(), "80");
    // An expression, a colon list, glued words and a string are rows to read, not numbers.
    let odd = "M92 X{global.x} Y80:80 Z80Y80\nM203 X6000\n";
    let doc = parse_for(SOURCE, odd);
    let get = |k: &str| doc.rows().get(&key(k)).map(ToString::to_string);
    assert_eq!(get("M92.X").as_deref(), Some("{global.x}"));
    assert_eq!(get("M92.Y").as_deref(), Some("80:80"));
    assert_eq!(get("M92.Z").as_deref(), Some("80Y80"));
    let plan = plan_for(
        SOURCE,
        odd,
        &[
            row("M92.X", "5"),
            row("M92.Y", "5"),
            row("M92.Z", "5"),
            row("M203.X", "7000"),
        ],
    );
    assert_eq!(plan.refused.len(), 3);
    assert_eq!(plan.open.len(), 1);
    // Parentheses start a comment too, so a word after one is never a row.
    assert!(
        rows_for(SOURCE, "M92 X1 (and Y2) Y3\n")
            .get(&key("M92.Y"))
            .is_none()
    );
}

#[test]
fn s10c_c01_checksums_blocks_and_repeats_are_read_only() {
    let text = "M92 X80*37\nM203 X1000\nif true\n  M201 X500\nM203 Y2000\n";
    let doc = duet_config_g::parse(text);
    assert_eq!(doc.hold(&key("M92.X")), Some(Hold::Checksum));
    assert_eq!(doc.hold(&key("M201.X")), Some(Hold::Conditional));
    // `M203` stands on two lines: every row of both is held.
    assert_eq!(doc.hold(&key("M203.X")), Some(Hold::Repeated));
    assert_eq!(doc.hold(&key("M203.Y")), Some(Hold::Repeated));
    assert!(matches!(
        apply_for(SOURCE, text, &[row("M92.X", "1")]),
        Err(IniError::Checksum(_))
    ));
    assert!(matches!(
        apply_for(SOURCE, text, &[row("M201.X", "1")]),
        Err(IniError::Conditional(_))
    ));
    assert!(matches!(
        apply_for(SOURCE, text, &[row("M203.X", "1")]),
        Err(IniError::Repeated(_))
    ));
    // The block ends at a line that is not indented deeper.
    assert!(doc.hold(&key("M203.Y")).is_some());
    // Everything stays as it was in the text.
    assert_eq!(apply_for(SOURCE, text, &[]).unwrap(), text);
}

#[test]
fn s10c_c01_hostile_values_and_keys_cannot_make_a_line() {
    for bad in ["1\nM92 X2", "1 ; x", "1;", "1 Y2", "{1}", "\"a\"", ""] {
        assert!(WriteValue::new(bad).is_err(), "{bad:?}");
    }
    for bad in [
        "duet:M92",
        "duet:M92.XY",
        "duet:X92.X",
        "duet:M92.x",
        "duet:M92.\n",
        "duet:M9 2.X",
    ] {
        assert!(bad.parse::<SettingKey>().is_err(), "{bad:?}");
    }
    assert!("duet:M569.1.P".parse::<SettingKey>().is_ok());
    assert!("duet:M208S1.X".parse::<SettingKey>().is_ok());
}

#[test]
fn s10c_c02_another_file_that_sets_the_same_parameter_is_named() {
    let main = parse_for(SOURCE, &fixture("config.g"));
    assert_eq!(main.includes(), ["macros/tools.g", "config-override.g"]);
    let others = vec![
        (
            "macros/tools.g".to_owned(),
            "M98 P\"x\"\nM203 Y9\n".to_owned(),
        ),
        (
            "config-override.g".to_owned(),
            "; override\nM92 X100.000 Y80\n".to_owned(),
        ),
    ];
    let found = duet_config_g::overrides(&main, &others);
    let x = found.iter().find(|o| o.key == key("M92.X")).unwrap();
    assert_eq!(x.file, "config-override.g");
    assert_eq!(x.value, "100.000");
    assert!(
        found
            .iter()
            .any(|o| o.key == key("M203.Y") && o.file == "macros/tools.g")
    );
    assert_eq!(
        duet_config_g::override_words(x),
        "config-override.g sets this again (100.000). A change in config.g may not be the one that runs."
    );
    // The row is still written in `config.g` only: the diff names config.g and no other file.
    let text = fixture("config.g");
    let review = review_for(SOURCE, &text, &[row("M92.X", "90")], "/sys/config.g").unwrap();
    assert!(review.starts_with("--- /sys/config.g\n+++ /sys/config.g\n"));
    assert!(!review.contains("config-override"));
}

#[test]
fn s10c_c08_a_generated_change_touches_only_the_changed_value() {
    let text = fixture("config.g");
    let mut seed = 0xd0e7_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as u32
    };
    let rows = rows_for(SOURCE, &text);
    let doc = parse_for(SOURCE, &text);
    for (k, v) in rows.iter() {
        if file_entry_of(k).is_none() || v.number().is_none() || doc.hold(k).is_some() {
            continue;
        }
        let value = format!("{}", 1 + next() % 5000);
        let write = SettingWrite {
            key: k.clone(),
            value: WriteValue::new(&value).unwrap(),
            base: None,
        };
        let out = apply_for(SOURCE, &text, &[write]).unwrap();
        let (old, new): (Vec<&str>, Vec<&str>) =
            (text.split('\n').collect(), out.split('\n').collect());
        assert_eq!(old.len(), new.len(), "{k}");
        let differing: Vec<_> = old.iter().zip(&new).filter(|(a, b)| a != b).collect();
        assert!(differing.len() <= 1, "{k}");
        for (a, b) in differing {
            assert_eq!(
                a.len().abs_diff(b.len()),
                v.as_str().len().abs_diff(value.len()),
                "{k}"
            );
        }
        assert_eq!(
            rows_for(SOURCE, &out).get(k).unwrap().as_str(),
            value,
            "{k}"
        );
    }
}

#[test]
fn s10c_c08_the_connector_config_names_the_kind_and_the_format_is_9() {
    assert_eq!(CONFIG_FORMAT, 9);
    assert!(ControllerConfig::KINDS.contains(&"duet-http"));
    let config: ConnectorConfig = serde_json::from_str(
        r#"{"format":9,"name":"router","controller":{"kind":"duet-http","host":"duet.local","config_g":"/opt/dsf/sd/sys/config.g"}}"#,
    )
    .unwrap();
    config.validate().unwrap();
    assert_eq!(config.needed_format(), 9);
    let bad: ConnectorConfig = serde_json::from_str(
        r#"{"format":9,"name":"r","controller":{"kind":"duet-http","host":"d","config_g":"sys/../config.g"}}"#,
    )
    .unwrap();
    assert!(bad.validate().is_err());
}

#[test]
fn s10c_c06_every_fact_has_an_entry_in_the_duet_column_from_the_object_model() {
    use curvyo_connector_core::facts::{Fact, FactColumn, Report, report_of};
    for fact in [
        Fact::Stopped,
        Fact::Position,
        Fact::Spindle,
        Fact::MotorsEnergised,
        Fact::ToolInSpindle,
        Fact::ProbePin,
        Fact::DoorOrEstop,
        Fact::Brake,
    ] {
        match report_of(FactColumn::Duet, fact) {
            Report::Reported(field) => assert!(field.starts_with("M409 "), "{fact:?}: {field}"),
            Report::NotReported => {}
        }
    }
    assert_eq!(
        report_of(FactColumn::Duet, Fact::ToolInSpindle),
        Report::Reported("M409 state.currentTool")
    );
    assert_eq!(
        report_of(FactColumn::Duet, Fact::Brake),
        Report::NotReported
    );
}

/// A line the model cannot read in full never vanishes: a code glued to its line number or to its
/// first parameter, or an `M208` with an `S` it does not know, holds every row of that code.
#[test]
fn s10c_c01_a_line_of_a_code_the_model_cannot_read_holds_the_code() {
    for (text, held) in [
        ("M92 X80\nM92X90\n", "M92.X"),
        ("M92 X80\nN10M92 X90\n", "M92.X"),
        ("m92 x80\nn10m92x90\n", "M92.X"),
        ("M208 X300\nM208 X5 S2\n", "M208.X"),
        ("M208 X0 S1\nM208 X5 S\n", "M208S1.X"),
        ("M203 X6000\nM203 X Y6000\n", "M203.X"),
    ] {
        let plan = plan_for(SOURCE, text, &[row(held, "85")]);
        assert_eq!(
            apply_for(SOURCE, text, &plan.open),
            Err(IniError::Repeated(key(held))),
            "{text:?}"
        );
    }
    // A code that only begins like a mapped one is another code: `M92` stays writable.
    let text = "M92 X80\nM201.1 X5\nM920 X5\n";
    let plan = plan_for(SOURCE, text, &[row("M92.X", "85")]);
    assert_eq!(
        apply_for(SOURCE, text, &plan.open).unwrap(),
        "M92 X85\nM201.1 X5\nM920 X5\n"
    );
}
