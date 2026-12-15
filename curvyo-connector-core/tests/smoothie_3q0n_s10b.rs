//! Slice 10b, the Smoothieware config model: S10b-C1 (rows, bytes), S10b-C2 (the review is key,
//! old, new), S10b-C7 (core covers parser and diff, the project format does not change).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::ini::{Hold, IniError, RowFate, fate};
use curvyo_connector_core::{
    CONFIG_FORMAT, ConnectorConfig, ControllerConfig, KeyKind, SettingKey, SettingWrite,
    SettingsSource, WriteValue, apply_for, file_entry_of, key_changes, out_of_range, parse_for,
    plan_for, review_for, rows_for, smoothie_config,
};

const SOURCE: SettingsSource = SettingsSource::SmoothieConfig;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/smoothie/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn key(name: &str) -> SettingKey {
    format!("smoothie:{name}").parse().unwrap()
}

fn row(name: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(name),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

#[test]
fn s10b_c01_rows_are_keys_with_words_and_unknown_keys_are_read_only() {
    let text = fixture("config.txt");
    let table = rows_for(SOURCE, &text);
    let get = |name: &str| table.get(&key(name)).map(ToString::to_string);
    // The trailing comment is no part of the value.
    assert_eq!(get("alpha_steps_per_mm").as_deref(), Some("80"));
    assert_eq!(get("alpha_max_rate").as_deref(), Some("30000.0"));
    assert_eq!(get("junction_deviation").as_deref(), Some("0.05"));
    // A commented-out key is no key; a key with no value is none either.
    assert_eq!(get("beta_max"), None);
    // Mapped keys have words, a group and a unit; pins and text keys are listed, never mapped.
    let steps = file_entry_of(&key("alpha_steps_per_mm")).unwrap();
    assert_eq!(steps.words, "X steps per mm");
    assert_eq!(steps.unit.label(), "steps/mm");
    for pin in [
        "alpha_step_pin",
        "alpha_dir_pin",
        "alpha_min_endstop",
        "uart0.baud_rate",
    ] {
        assert!(get(pin).is_some(), "{pin} is listed");
        assert!(file_entry_of(&key(pin)).is_none(), "{pin} is not mapped");
    }
    assert_eq!(get("alpha_dir_pin").as_deref(), Some("0.5!"));
    assert_eq!(
        get("temperature_control.hotend.enable").as_deref(),
        Some("false")
    );
    // The kind of the key is the Smoothie one, from its text alone.
    assert_eq!(
        key("alpha_min").kind(),
        KeyKind::Smoothie("alpha_min".to_owned())
    );
    assert_eq!(key("alpha_min").kind().source(), SOURCE);
}

#[test]
fn s10b_c01_a_pin_that_reads_like_a_number_is_never_written() {
    let text = fixture("config.txt");
    let doc = parse_for(SOURCE, &text);
    // `alpha_step_pin 2.0` is a plain number in the file, but no catalogue entry maps it.
    let pin = row("alpha_step_pin", "3.1");
    assert!(matches!(fate(&doc, &pin), RowFate::Refused(_)));
    assert!(out_of_range(&pin.key, &pin.value).is_some());
    let plan = plan_for(SOURCE, &text, &[pin, row("alpha_dir_pin", "1")]);
    assert_eq!(plan.open, Vec::new());
    assert_eq!(plan.refused.len(), 2);
}

#[test]
fn s10b_c01_parse_then_write_nothing_gives_identical_bytes() {
    for name in ["config.txt", "config_crlf.txt"] {
        let text = fixture(name);
        assert_eq!(apply_for(SOURCE, &text, &[]).unwrap(), text, "{name}");
        // Writing the value a key already has changes nothing, and the plan keeps it out.
        let same = row("alpha_steps_per_mm", "80.000");
        assert_eq!(
            plan_for(SOURCE, &text, std::slice::from_ref(&same)).open,
            Vec::new()
        );
    }
}

#[test]
fn s10b_c01_one_changed_row_changes_only_its_value_and_keeps_the_trailing_comment() {
    let text = fixture("config.txt");
    let changed = apply_for(
        SOURCE,
        &text,
        &[
            row("alpha_steps_per_mm", "80.5"),
            row("acceleration", "2500"),
        ],
    )
    .unwrap();
    assert_eq!(changed, fixture("config_changed.txt"));
    // The blanks before the comment and the comment itself are byte for byte; the column moves.
    assert!(changed.contains("80.5               # Steps per mm for alpha stepper"));
    // The same on CRLF text: only the value bytes differ, every line end stays.
    let crlf = fixture("config_crlf.txt");
    let changed = apply_for(SOURCE, &crlf, &[row("acceleration", "2500")]).unwrap();
    assert_eq!(changed, crlf.replace("3000 ", "2500 "));
}

#[test]
fn s10b_c01_a_repeated_key_and_a_value_with_a_blank_are_read_only() {
    let text = "alpha_steps_per_mm 80\nalpha_steps_per_mm 90 # again\nacceleration 3000 4000\n";
    let doc = smoothie_config::parse(text);
    assert_eq!(doc.hold(&key("alpha_steps_per_mm")), Some(Hold::Repeated));
    assert!(matches!(
        apply_for(SOURCE, text, &[row("alpha_steps_per_mm", "81")]),
        Err(IniError::Repeated(_))
    ));
    // "3000 4000" is text with a blank in it: listed, not a number, so never written.
    assert_eq!(
        rows_for(SOURCE, text)
            .get(&key("acceleration"))
            .unwrap()
            .as_str(),
        "3000 4000"
    );
    let plan = plan_for(SOURCE, text, &[row("acceleration", "10")]);
    assert_eq!(plan.refused.len(), 1);
}

#[test]
fn s10b_c01_hostile_text_cannot_make_a_line_or_a_comment() {
    // The value side: only a plain number is a value at all.
    for bad in [
        "1\nbeta_steps_per_mm 5",
        "1 # x",
        "1\r\n",
        "1 2",
        "#1",
        "$100=1",
        "1;2",
        "",
    ] {
        assert!(WriteValue::new(bad).is_err(), "{bad:?}");
    }
    let entry = file_entry_of(&key("acceleration")).unwrap();
    assert!(entry.check("5\nalpha_dir_pin 9").is_err());
    // The key side: it goes into a `config-set` line, so no blank, `#` or line break.
    for bad in [
        "smoothie:a b",
        "smoothie:a#b",
        "smoothie:a\nb",
        "smoothie:",
        "smoothie:a\rb",
        "smoothie:é",
    ] {
        assert!(bad.parse::<SettingKey>().is_err(), "{bad:?}");
    }
    // A hostile line in a file is no key either.
    let text = "evil\u{0}key 5\nok_key 6\n";
    let table = rows_for(SOURCE, text);
    assert_eq!(table.len(), 1);
}

#[test]
fn s10b_c02_the_review_is_key_old_new_not_a_file_diff() {
    let text = fixture("config.txt");
    let rows = [
        row("alpha_steps_per_mm", "80.5"),
        row("acceleration", "2500"),
    ];
    let changes = key_changes(SOURCE, &text, &rows);
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (
            changes[0].key.to_string(),
            changes[0].from.as_str(),
            changes[0].to.as_str()
        ),
        ("smoothie:alpha_steps_per_mm".to_owned(), "80", "80.5")
    );
    let review = review_for(SOURCE, &text, &rows, "/sd/config").unwrap();
    assert_eq!(
        review,
        "smoothie:alpha_steps_per_mm: 80 -> 80.5\nsmoothie:acceleration: 3000 -> 2500\n"
    );
    // The file is not a whole-file write; the other two sources are.
    assert!(!SOURCE.is_whole_file());
    assert!(SettingsSource::DuetConfigG.is_whole_file());
    // A row that cannot be written stops the review, as it stops the write.
    assert!(review_for(SOURCE, &text, &[row("not_there", "1")], "/sd/config").is_err());
}

#[test]
fn s10b_c07_a_generated_change_touches_only_the_changed_value() {
    // A deterministic generator (no dependency): every mapped numeric row, a value in range.
    let text = fixture("config.txt");
    let mut seed = 0x5eed_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as u32
    };
    let rows = rows_for(SOURCE, &text);
    for (k, v) in rows.iter() {
        let Some(entry) = file_entry_of(k) else {
            continue;
        };
        if v.number().is_none() {
            continue;
        }
        let value = format!("{}.{}", 1 + next() % 900, next() % 99 + 1);
        if entry.check(&value).is_err() {
            continue;
        }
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
        assert_eq!(differing.len(), 1, "{k}");
        // The changed line differs in the value only: everything after the old value is kept.
        let (a, b) = differing[0];
        let tail = a.split_once(v.as_str()).unwrap().1;
        assert!(b.ends_with(tail), "{k}: {a:?} -> {b:?}");
        assert_eq!(rows_for(SOURCE, &out).get(k).unwrap().as_str(), value);
    }
}

#[test]
fn s10b_c07_the_connector_config_names_the_kinds_and_the_format_is_9() {
    assert_eq!(CONFIG_FORMAT, 9);
    let mk = |kind: &str| {
        format!(
            "format = 9\nname = \"laser\"\nowner = \"Marc\"\n\n[controller]\nkind = \"{kind}\"\nport = 23\nhost = \"10.0.0.7\"\n"
        )
    };
    assert!(ControllerConfig::KINDS.contains(&"smoothie-serial"));
    assert!(ControllerConfig::KINDS.contains(&"smoothie-tcp"));
    let _ = mk("smoothie-tcp");
    let config: ConnectorConfig = serde_json::from_str(
        r#"{"format":9,"name":"laser","controller":{"kind":"smoothie-tcp","host":"10.0.0.7","port":23}}"#,
    )
    .unwrap();
    config.validate().unwrap();
    assert_eq!(config.needed_format(), 9);
    assert_eq!(config.controller.kind(), "smoothie-tcp");
    // The path that goes into a `cat` line takes no blank, line break or `..`.
    for bad in [
        "/sd/con fig",
        "/sd/../x",
        "sd/config",
        "/sd/config\ncat x",
        "/sd/",
    ] {
        let text = format!(
            r#"{{"format":9,"name":"l","controller":{{"kind":"smoothie-tcp","host":"h","port":23,"config_file":{bad:?}}}}}"#
        );
        let config: ConnectorConfig = serde_json::from_str(&text).unwrap();
        assert!(config.validate().is_err(), "{bad:?}");
    }
    // A file written before this slice loads as it did.
    let old: ConnectorConfig =
        serde_json::from_str(r#"{"format":8,"name":"a","controller":{"kind":"fake"}}"#).unwrap();
    old.validate().unwrap();
}

#[test]
fn s10b_c05_every_fact_has_an_entry_in_the_smoothie_column_and_none_is_empty() {
    use curvyo_connector_core::facts::{FACTS_FIRMWARE, Fact, FactColumn, Report, report_of};
    let all = [
        Fact::Stopped,
        Fact::Position,
        Fact::Spindle,
        Fact::MotorsEnergised,
        Fact::ToolInSpindle,
        Fact::ProbePin,
        Fact::DoorOrEstop,
        Fact::Brake,
    ];
    assert_eq!(FACTS_FIRMWARE.len(), all.len());
    for fact in all {
        assert_eq!(
            FACTS_FIRMWARE.iter().filter(|(f, _, _)| *f == fact).count(),
            1
        );
        if let Report::Reported(field) = report_of(FactColumn::Smoothie, fact) {
            assert!(!field.is_empty(), "{fact:?}");
        }
    }
    // `M114` and `M119` are the two commands the documentation gives a fact for; the rest is the
    // operator's word. Not covered: the live half (simulator not integrated, issue 58).
    assert_eq!(
        report_of(FactColumn::Smoothie, Fact::Position),
        Report::Reported("M114")
    );
    assert_eq!(
        report_of(FactColumn::Smoothie, Fact::ProbePin),
        Report::Reported("M119 probe line")
    );
    assert_eq!(
        report_of(FactColumn::Smoothie, Fact::Stopped),
        Report::NotReported
    );
}
