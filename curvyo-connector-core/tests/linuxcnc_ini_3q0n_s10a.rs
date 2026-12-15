//! Slice 10a, the INI model: criteria S10a-C2 (rows), S10a-C3 (bytes), the diff and the seam.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::ini::{IniDoc, IniError, apply, unified_diff};
use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, KeyKind, SettingKey, SettingWrite, SettingsSource,
    WriteValue, ini_entry_of, out_of_range,
};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/linuxcnc/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn row(key: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key.parse().unwrap(),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

fn key(text: &str) -> SettingKey {
    text.parse().unwrap()
}

#[test]
fn s10a_c02_rows_are_named_keys_and_unknown_keys_are_listed() {
    let doc = IniDoc::parse(&fixture("sample.ini"));
    let table = doc.rows();
    let get = |k: &str| table.get(&key(k)).map(ToString::to_string);
    assert_eq!(get("ini:JOINT_0.MAX_VELOCITY").as_deref(), Some("30.0"));
    assert_eq!(get("ini:AXIS_X.MAX_VELOCITY").as_deref(), Some("30"));
    assert_eq!(get("ini:TRAJ.MAX_LINEAR_VELOCITY").as_deref(), Some("50"));
    assert_eq!(
        get("ini:SPINDLE_0.MAX_FORWARD_VELOCITY").as_deref(),
        Some("12000")
    );
    assert_eq!(get("ini:TRAJ.LINEAR_UNITS").as_deref(), Some("mm"));
    // A `#` and a `;` inside a value belong to the value; a lower-case name reads upper case.
    assert_eq!(
        get("ini:JOINT_0.MAX_VELOCITY_NOTE").as_deref(),
        Some("see # this and ; that")
    );
    assert_eq!(doc.includes(), ["extra.inc"]);
    // Mapped numeric keys are in the catalogue, the text keys and unknown keys are not.
    assert!(ini_entry_of(&key("ini:AXIS_X.MAX_VELOCITY")).is_some());
    assert!(ini_entry_of(&key("ini:JOINT_0.MAX_LIMIT")).is_some());
    assert!(ini_entry_of(&key("ini:TRAJ.COORDINATES")).is_none());
    assert!(ini_entry_of(&key("ini:EMC.MACHINE")).is_none());
}

#[test]
fn s10a_c02_empty_and_odd_text_gives_no_rows_and_never_fails() {
    assert!(IniDoc::parse("").rows().is_empty());
    assert!(IniDoc::parse("no sections here\nA = 1\n").rows().is_empty());
    assert!(IniDoc::parse("[X\nA=1\n").rows().is_empty());
    let long = format!("[S]\nA = {}\n", "x".repeat(300));
    assert!(
        IniDoc::parse(&long).rows().is_empty(),
        "a value over 255 bytes has no row"
    );
}

#[test]
fn s10a_c02_a_repeated_key_and_a_continued_value_are_read_only() {
    let text = fixture("sample.ini");
    let err = apply(&text, &[row("ini:HAL.HALFILE", "1")]).unwrap_err();
    assert!(matches!(err, IniError::Repeated(_)));
    let err = apply(&text, &[row("ini:HAL.HALCMD", "1")]).unwrap_err();
    assert!(matches!(err, IniError::Continued(_)));
    let err = apply(&text, &[row("ini:AXIS_Y.MAX_VELOCITY", "1")]).unwrap_err();
    assert!(matches!(err, IniError::Missing(_)));
    // The same key in two blocks of one section name is repeated too.
    let two = "[S]\nA=1\n[T]\nA=2\n[S]\nA=3\n";
    assert!(apply(two, &[row("ini:S.A", "9")]).is_err());
    assert_eq!(
        apply(two, &[row("ini:T.A", "9")]).unwrap(),
        "[S]\nA=1\n[T]\nA=9\n[S]\nA=3\n"
    );
}

#[test]
fn s10a_c03_no_change_is_the_same_bytes_and_one_change_is_one_value() {
    for (name, changed, eol) in [
        ("sample.ini", "sample_changed.ini", "\n"),
        ("sample_crlf.ini", "sample_changed_crlf.ini", "\r\n"),
    ] {
        let text = fixture(name);
        assert_eq!(apply(&text, &[]).unwrap(), text);
        let doc = IniDoc::parse(&text);
        assert_eq!(text.matches(eol).count(), text.matches('\n').count());
        // Writing a key its own value is no change either, whatever the blanks around it.
        let same = apply(&text, &[row("ini:TRAJ.DEFAULT_LINEAR_VELOCITY", "10")]).unwrap();
        assert_eq!(same, text);
        assert!(!doc.rows().is_empty());
        let out = apply(
            &text,
            &[
                row("ini:TRAJ.MAX_LINEAR_VELOCITY", "55.5"),
                row("ini:JOINT_0.MAX_VELOCITY", "40"),
            ],
        )
        .unwrap();
        assert_eq!(out, fixture(changed));
    }
}

#[test]
fn s10a_c03_the_diff_of_the_changed_fixture_is_the_golden() {
    let diff = unified_diff(
        &fixture("sample.ini"),
        &fixture("sample_changed.ini"),
        "mill.ini",
    );
    assert_eq!(diff, fixture("sample.diff"));
    assert_eq!(unified_diff("a\n", "a\n", "x"), "");
}

#[test]
fn s10a_keys_carry_their_source_and_are_never_points() {
    let k = key("ini:AXIS_X.MAX_VELOCITY");
    assert_eq!(
        k.kind(),
        KeyKind::Ini {
            section: "AXIS_X".into(),
            name: "MAX_VELOCITY".into()
        }
    );
    assert_eq!(k.kind().source(), SettingsSource::LinuxcncIni);
    assert!(!k.is_point());
    assert!(key("G54").is_point() && key("active-system").is_point() && !key("$110").is_point());
    for bad in [
        "ini:",
        "ini:AXIS_X",
        "ini:axis_x.max",
        "ini:A.B.C",
        "ini:A B.C",
    ] {
        assert!(bad.parse::<SettingKey>().is_err(), "{bad}");
    }
    // A set of rows with an INI key passes the request check (it is no point).
    assert!(curvyo_connector_core::check_rows(&[row("ini:AXIS_X.MAX_VELOCITY", "1")]).is_ok());
}

#[test]
fn s10a_the_range_of_a_known_key_is_checked() {
    let v = |t| WriteValue::new(t).unwrap();
    let k = key("ini:AXIS_X.MAX_VELOCITY");
    assert!(out_of_range(&k, &v("30")).is_none());
    assert_eq!(
        out_of_range(&k, &v("0")).unwrap(),
        "More than 0 and up to 1,000,000"
    );
    assert!(out_of_range(&key("ini:AXIS_X.MIN_LIMIT"), &v("-5")).is_none());
    assert!(out_of_range(&key("ini:EMC.UNKNOWN"), &v("0")).is_some());
}

#[test]
fn s10a_the_config_kind_needs_format_eight_and_a_quoted_ini_lock_key_too() {
    let config = |controller: &str, locks: &str| {
        format!(r#"{{"format":8,"name":"m","controller":{controller}{locks}}}"#)
    };
    let text = config(
        r#"{"kind":"linuxcnc-rsh","port":5007,"ini":"/home/cnc/mill.ini"}"#,
        "",
    );
    let c: ConnectorConfig = serde_json::from_str(&text).unwrap();
    assert_eq!(c.needed_format(), 8);
    assert!(c.validate().is_ok());
    assert!(matches!(
        &c.controller,
        ControllerConfig::LinuxcncRsh { host, .. } if host == "127.0.0.1"
    ));
    assert_eq!(c.controller.describe(), "LinuxCNC on 127.0.0.1:5007");
    for bad in ["relative/mill.ini", "/a/../b.ini", "/a/b/", "/a\u{0}b"] {
        let text = config(
            &format!(
                r#"{{"kind":"linuxcnc-rsh","port":1,"ini":{}}}"#,
                serde_json::to_string(bad).unwrap()
            ),
            "",
        );
        let c: ConnectorConfig = serde_json::from_str(&text).unwrap();
        assert!(c.validate().is_err(), "{bad}");
    }
    let locked = config(
        r#"{"kind":"fake"}"#,
        r#","locks":{"ini:AXIS_X.MAX_VELOCITY":{}}"#,
    );
    let c: ConnectorConfig = serde_json::from_str(&locked).unwrap();
    assert_eq!(c.needed_format(), 8);
}

#[test]
fn s10a_c04_one_numeric_comparison_for_the_diff_and_the_connector() {
    use curvyo_connector_core::ini::{NOT_NUMERIC, plan};
    let text = "[AXIS_X]\nMAX_VELOCITY = 30\n[TRAJ]\nCOORDINATES = X Y Z\n";
    // 30 and 30.0 are one value: no row, no diff.
    let p = plan(text, &[row("ini:AXIS_X.MAX_VELOCITY", "30.0")]);
    assert!(p.open.is_empty() && p.refused.is_empty());
    let p = plan(
        text,
        &[
            row("ini:AXIS_X.MAX_VELOCITY", "31"),
            row("ini:TRAJ.COORDINATES", "5"),
        ],
    );
    assert_eq!(p.open.len(), 1);
    assert_eq!(p.refused[0].1, NOT_NUMERIC);
}

#[test]
fn s10a_c02_a_mapped_key_whose_value_is_not_a_plain_number_is_not_written() {
    use curvyo_connector_core::ini::plan;
    let text = "[AXIS_X]\nMAX_VELOCITY = 5 # fast\n";
    let p = plan(text, &[row("ini:AXIS_X.MAX_VELOCITY", "6")]);
    assert_eq!(p.open, []);
    assert_eq!(p.refused.len(), 1);
}

#[test]
fn s10a_c02_a_byte_order_mark_does_not_hide_the_first_section() {
    let text = "\u{feff}[AXIS_X]\nMAX_VELOCITY = 30\n";
    let doc = IniDoc::parse(text);
    assert_eq!(doc.rows().len(), 1);
    let new = apply(text, &[row("ini:AXIS_X.MAX_VELOCITY", "31")]).unwrap();
    assert_eq!(new, "\u{feff}[AXIS_X]\nMAX_VELOCITY = 31\n");
}
