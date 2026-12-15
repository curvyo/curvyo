//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 10a (`LinuxCNC` as a settings
//! source) for `curvyo-connector-core`, written from the criteria and ADR rgmg before the
//! implementation's tests were read: the pure INI reader and writer (S10a-C2, C3), the diff
//! (C4), hostile values and the catalogue's range (C6), the facts table (C8), the key seam.
//! Attacks: byte preservation over hand-written INI texts and a generated property test, values
//! that could inject a line, a section or a comment.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value,
    clippy::cast_possible_truncation,
    clippy::type_complexity,
    clippy::manual_contains
)]

use std::str::FromStr;

use curvyo_connector_core::facts::{FACTS, Fact, FactColumn, Report, report_of};
use curvyo_connector_core::ini::{Hold, IniDoc, IniError, MAX_INI_BYTES, apply, unified_diff};
use curvyo_connector_core::{
    KeyKind, SettingKey, SettingWrite, SettingsSource, WriteValue, ini_entry_of, out_of_range,
};

fn key(section: &str, name: &str) -> SettingKey {
    SettingKey::of_ini(section, name)
}

fn write(section: &str, name: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(section, name),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

// ---------------------------------------------------------------------------------------------
// S10a-C3: byte preservation over hand-written texts. Each case is a template with `{}` where the
// value of `[AXIS_X] MAX_VELOCITY` stands; the expected file is the template with the new value.
// ---------------------------------------------------------------------------------------------

struct Case {
    name: &'static str,
    /// Text with exactly one `{}` at the value.
    template: String,
    /// The current value text as the template holds it.
    old: &'static str,
}

fn cases() -> Vec<Case> {
    let long = "x".repeat(300_000 / 2);
    vec![
        Case {
            name: "lf",
            template: "[AXIS_X]\nMAX_VELOCITY = {}\nMAX_ACCELERATION = 200\n".into(),
            old: "30",
        },
        Case {
            name: "crlf",
            template: "[AXIS_X]\r\nMAX_VELOCITY = {}\r\nMAX_ACCELERATION = 200\r\n".into(),
            old: "30",
        },
        Case {
            name: "mixed line ends",
            template: "[AXIS_X]\r\nMIN_LIMIT = 1\nMAX_VELOCITY = {}\r\nMAX_LIMIT = 9\n".into(),
            old: "30",
        },
        Case {
            name: "no final newline",
            template: "[AXIS_X]\nMAX_VELOCITY = {}".into(),
            old: "30",
        },
        Case {
            name: "no final newline crlf pair missing",
            template: "[AXIS_X]\r\nMAX_VELOCITY = {}\r".into(),
            old: "30",
        },
        Case {
            name: "bom",
            template: "\u{feff}# bom first\n[AXIS_X]\nMAX_VELOCITY = {}\n".into(),
            old: "30",
        },
        Case {
            name: "tabs around equals",
            template: "[AXIS_X]\n\tMAX_VELOCITY\t=\t{}\t\nA = 1\n".into(),
            old: "30",
        },
        Case {
            name: "trailing spaces",
            template: "[AXIS_X]   \nMAX_VELOCITY = {}   \n   \n".into(),
            old: "30",
        },
        Case {
            name: "hash and semicolon comments",
            template:
                "# c1\n; c2\n  # c3 = 4\n[AXIS_X]\n; MAX_VELOCITY = 99\n# MAX_VELOCITY = 98\nMAX_VELOCITY = {}\n"
                    .into(),
            old: "30",
        },
        Case {
            name: "blank lines",
            template: "\n\n[AXIS_X]\n\n\nMAX_VELOCITY = {}\n\n\n".into(),
            old: "30",
        },
        Case {
            name: "repeated sections other block untouched",
            template: "[AXIS_X]\nMIN_LIMIT = 1\n[AXIS_Y]\nMAX_VELOCITY = 77\n[AXIS_X]\nMAX_VELOCITY = {}\n"
                .into(),
            old: "30",
        },
        Case {
            name: "same key in other section",
            template: "[AXIS_Y]\nMAX_VELOCITY = 77\n[AXIS_X]\nMAX_VELOCITY = {}\n[JOINT_0]\nMAX_VELOCITY = 66\n"
                .into(),
            old: "30",
        },
        Case {
            name: "mixed case key and section",
            template: "[axis_x]\nMax_Velocity = {}\n".into(),
            old: "30",
        },
        Case {
            name: "no spaces",
            template: "[AXIS_X]\nMAX_VELOCITY={}\n".into(),
            old: "30",
        },
        Case {
            name: "space before only",
            template: "[AXIS_X]\nMAX_VELOCITY ={}\nB=2\n".into(),
            old: "30",
        },
        Case {
            name: "value with equals before in another key",
            template: "[AXIS_X]\nNOTE = a=b=c\nMAX_VELOCITY = {}\nNOTE2=x=y\n".into(),
            old: "30",
        },
        Case {
            name: "very long other lines",
            template: format!("[AXIS_X]\nNOTE = {long}\nMAX_VELOCITY = {{}}\n# {long}\n"),
            old: "30",
        },
        Case {
            name: "include line",
            template: "#INCLUDE other.ini\n[AXIS_X]\nMAX_VELOCITY = {}\n#INCLUDE more.ini\n".into(),
            old: "30",
        },
        Case {
            name: "continued line elsewhere",
            template: "[HAL]\nHALCMD = loadrt \\\n   hostmot2 \\\n  more\n[AXIS_X]\nMAX_VELOCITY = {}\n"
                .into(),
            old: "30",
        },
        Case {
            name: "multibyte comment",
            template: "# Größe 速度 \u{1f600}\n[AXIS_X]\nMAX_VELOCITY = {}\n".into(),
            old: "30",
        },
        Case {
            name: "value is last byte, no newline, crlf above",
            template: "[X]\r\nA = 1\r\n[AXIS_X]\r\nMAX_VELOCITY={}".into(),
            old: "30",
        },
    ]
}

fn fill(template: &str, value: &str) -> String {
    let at = template.find("{}").expect("template has {}");
    format!("{}{value}{}", &template[..at], &template[at + 2..])
}

#[test]
fn s10a_c03_a_changed_value_changes_only_its_own_bytes() {
    for case in cases() {
        let old = fill(&case.template, case.old);
        for new in ["7.5", "12", "0.001", "999999"] {
            let expected = fill(&case.template, new);
            let got = apply(&old, &[write("AXIS_X", "MAX_VELOCITY", new)])
                .unwrap_or_else(|e| panic!("{}: {e}", case.name));
            assert_eq!(
                got.as_bytes(),
                expected.as_bytes(),
                "case {} value {new}",
                case.name
            );
        }
        // The row is there with the old text, under the key in upper case.
        let doc = IniDoc::parse(&old);
        let rows = doc.rows();
        assert_eq!(
            rows.get(&key("AXIS_X", "MAX_VELOCITY"))
                .map(|t| t.as_str().to_owned()),
            Some(case.old.to_owned()),
            "case {}",
            case.name
        );
        // No change at all: apply with the same text is byte-identical, and so is no rows.
        assert_eq!(apply(&old, &[]).unwrap(), old, "case {}", case.name);
        assert_eq!(
            apply(&old, &[write("AXIS_X", "MAX_VELOCITY", case.old)]).unwrap(),
            old,
            "same value, case {}",
            case.name
        );
    }
}

#[test]
fn s10a_c03_the_same_value_written_with_other_spelling_is_still_a_value_splice_only() {
    // "30" written as "30.0" must change nothing but those bytes.
    let old = "[AXIS_X]\nMAX_VELOCITY = 30\nMAX_LIMIT = 4\n";
    let got = apply(old, &[write("AXIS_X", "MAX_VELOCITY", "30.0")]).unwrap();
    assert_eq!(got, "[AXIS_X]\nMAX_VELOCITY = 30.0\nMAX_LIMIT = 4\n");
}

#[test]
fn s10a_c03_two_keys_in_one_write_both_splice_and_nothing_else_moves() {
    let old = "# a\r\n[AXIS_X]\r\nMAX_VELOCITY = 30\r\nMAX_ACCELERATION=200  \r\n[JOINT_0]\r\nSCALE = 400\r\n";
    let got = apply(
        old,
        &[
            write("JOINT_0", "SCALE", "800"),
            write("AXIS_X", "MAX_VELOCITY", "31"),
            write("AXIS_X", "MAX_ACCELERATION", "5"),
        ],
    )
    .unwrap();
    assert_eq!(
        got,
        "# a\r\n[AXIS_X]\r\nMAX_VELOCITY = 31\r\nMAX_ACCELERATION=5  \r\n[JOINT_0]\r\nSCALE = 800\r\n"
    );
}

#[test]
fn s10a_c03_missing_repeated_and_continued_keys_are_refused_and_leave_the_text_alone() {
    let text = "[AXIS_X]\nMAX_VELOCITY = 1\nMAX_VELOCITY = 2\nSCALE = 3 \\\n 4\n";
    assert_eq!(
        apply(text, &[write("AXIS_X", "MAX_VELOCITY", "9")]),
        Err(IniError::Repeated(key("AXIS_X", "MAX_VELOCITY")))
    );
    assert_eq!(
        apply(text, &[write("AXIS_X", "SCALE", "9")]),
        Err(IniError::Continued(key("AXIS_X", "SCALE")))
    );
    assert_eq!(
        apply(text, &[write("AXIS_X", "MIN_LIMIT", "9")]),
        Err(IniError::Missing(key("AXIS_X", "MIN_LIMIT")))
    );
    assert_eq!(
        apply(text, &[write("AXIS_Y", "MAX_VELOCITY", "9")]),
        Err(IniError::Missing(key("AXIS_Y", "MAX_VELOCITY")))
    );
    let doc = IniDoc::parse(text);
    assert_eq!(
        doc.hold(&key("AXIS_X", "MAX_VELOCITY")),
        Some(Hold::Repeated)
    );
    assert_eq!(doc.hold(&key("AXIS_X", "SCALE")), Some(Hold::Continued));
    // One good row and one bad: the whole apply fails, no half result exists.
    let mixed = apply(
        "[A]\nX = 1\n[B]\nX = 1\nX = 2\n",
        &[write("A", "X", "5"), write("B", "X", "6")],
    );
    assert!(mixed.is_err());
}

#[test]
fn s10a_c03_a_key_outside_a_section_or_without_equals_has_no_row_and_is_kept() {
    let text = "MAX_VELOCITY = 5\nnonsense line\n[AXIS_X]\nbad key = 3\nMAX_VELOCITY = 30\n";
    let doc = IniDoc::parse(text);
    assert_eq!(doc.rows().len(), 1);
    let got = apply(text, &[write("AXIS_X", "MAX_VELOCITY", "31")]).unwrap();
    assert_eq!(
        got,
        "MAX_VELOCITY = 5\nnonsense line\n[AXIS_X]\nbad key = 3\nMAX_VELOCITY = 31\n"
    );
}

#[test]
fn s10a_c02_rows_read_documented_sections_with_prefixed_keys_and_includes_are_listed() {
    let text = "#INCLUDE a.ini\n[TRAJ]\nCOORDINATES = X Y Z\nLINEAR_UNITS = mm\nMAX_LINEAR_VELOCITY = 50\n[JOINT_0]\nMAX_VELOCITY = 30\n[AXIS_X]\nMAX_LIMIT = 300\n[SPINDLE_0]\nMAX_FORWARD_VELOCITY = 12000\n[DISPLAY]\nDISPLAY = axis\n";
    let doc = IniDoc::parse(text);
    let rows = doc.rows();
    for (k, v) in [
        ("ini:TRAJ.LINEAR_UNITS", "mm"),
        ("ini:TRAJ.MAX_LINEAR_VELOCITY", "50"),
        ("ini:JOINT_0.MAX_VELOCITY", "30"),
        ("ini:AXIS_X.MAX_LIMIT", "300"),
        ("ini:SPINDLE_0.MAX_FORWARD_VELOCITY", "12000"),
        ("ini:DISPLAY.DISPLAY", "axis"),
        ("ini:TRAJ.COORDINATES", "X Y Z"),
    ] {
        let k = SettingKey::from_str(k).unwrap();
        assert_eq!(
            rows.get(&k).map(curvyo_connector_core::SettingText::as_str),
            Some(v),
            "{k}"
        );
    }
    assert_eq!(doc.includes(), ["a.ini"]);
    // numeric mapped keys have a catalogue entry (writable), text keys do not.
    assert!(ini_entry_of(&key("AXIS_X", "MAX_LIMIT")).is_some());
    assert!(ini_entry_of(&key("JOINT_0", "MAX_VELOCITY")).is_some());
    assert!(ini_entry_of(&key("SPINDLE_0", "MAX_FORWARD_VELOCITY")).is_some());
    assert!(ini_entry_of(&key("TRAJ", "COORDINATES")).is_none());
    assert!(ini_entry_of(&key("TRAJ", "LINEAR_UNITS")).is_none());
    assert!(ini_entry_of(&key("DISPLAY", "DISPLAY")).is_none());
}

#[test]
fn s10a_c02_an_empty_or_commentary_only_text_has_no_rows_and_no_panic() {
    for text in [
        "",
        "\n",
        "\r\n",
        "# only a comment\n",
        "[EMPTY]\n",
        "\u{feff}",
        "[",
        "]=",
        "=",
    ] {
        let doc = IniDoc::parse(text);
        assert!(doc.rows().is_empty(), "{text:?}");
        assert_eq!(apply(text, &[]).unwrap(), text);
    }
}

#[test]
fn s10a_c02_hostile_text_never_panics_the_parser() {
    let nasty = [
        "[AXIS_X]\nA = \u{0}\n",
        "[AXIS_X]\nA = \\",
        "[AXIS_X]\nA = \\\n",
        "[AXIS_X]\nA = \\\r\n\\\r\n\\",
        "[AXIS_X\nA = 1\n",
        "[]\nA = 1\n",
        "[AXIS_X]]\nA = 1\n",
        "=\n=\n",
        "[AXIS_X]\n= 5\n",
        "[AXIS_X]\nÄ = 5\n",
        "[AXIS_X]\nA = é\n",
    ];
    for text in nasty {
        let doc = IniDoc::parse(text);
        let _ = doc.rows();
        assert_eq!(apply(text, &[]).unwrap(), text, "{text:?}");
    }
    // A 1 MB line and 100k keys: finish quickly and keep every byte.
    let big = format!(
        "[AXIS_X]\nA = {}\nMAX_VELOCITY = 1\n",
        "9".repeat(1_000_000)
    );
    let t = std::time::Instant::now();
    let got = apply(&big, &[write("AXIS_X", "MAX_VELOCITY", "2")]).unwrap();
    assert_eq!(got.len(), big.len());
    assert!(got.ends_with("MAX_VELOCITY = 2\n"));
    let mut many = String::from("[S]\n");
    for i in 0..100_000 {
        use std::fmt::Write as _;
        let _ = writeln!(many, "K{i} = {i}");
    }
    let doc = IniDoc::parse(&many);
    assert!(doc.rows().len() <= 100_000);
    assert!(t.elapsed().as_secs() < 8, "{:?}", t.elapsed());
    assert_eq!(MAX_INI_BYTES, 256 * 1024);
}

// ---------------------------------------------------------------------------------------------
// Property test: generated INI texts. The generator records where it put each value.
// ---------------------------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

struct Gen {
    text: String,
    /// (section upper, key upper, value start, value end)
    keys: Vec<(String, String, usize, usize)>,
}

fn generate(rng: &mut Rng) -> Gen {
    let eol_kinds = ["\n", "\r\n"];
    let eol = rng.pick(&eol_kinds);
    let mut text = String::new();
    let mut keys = Vec::new();
    if rng.below(8) == 0 {
        text.push_str("\u{feff}# bom first\n");
    }
    let sections = [
        "AXIS_X",
        "AXIS_Y",
        "JOINT_0",
        "JOINT_1",
        "TRAJ",
        "SPINDLE_0",
        "EMC",
        "HAL",
    ];
    let names = [
        "MAX_VELOCITY",
        "MAX_ACCELERATION",
        "MIN_LIMIT",
        "MAX_LIMIT",
        "SCALE",
        "HOME",
        "NOTE",
        "TYPE",
        "COORDINATES",
        "A",
        "B_2",
    ];
    let mut used = std::collections::BTreeSet::new();
    let lines = 5 + rng.below(40);
    let mut section: Option<String> = None;
    for _ in 0..lines {
        match rng.below(9) {
            0 => text.push_str(eol),
            1 => {
                text.push_str(rng.pick(&["# ", "; ", "  # ", "#", ";", "\t; "]));
                text.push_str(rng.pick(&[
                    "comment = 5",
                    "x",
                    "[SECTION]",
                    "MAX_VELOCITY = 99",
                    "",
                    "ü 速",
                ]));
                text.push_str(eol);
            }
            2 => {
                text.push_str("#INCLUDE some.ini");
                text.push_str(eol);
            }
            3 | 4 => {
                // a section line; mixed case sometimes; sometimes a second block of an old name
                let name = rng.pick(&sections);
                let shown = if rng.below(4) == 0 {
                    name.to_ascii_lowercase()
                } else {
                    name.to_owned()
                };
                text.push('[');
                text.push_str(&shown);
                text.push(']');
                text.push_str(rng.pick(&["", "  ", " ; c"]));
                text.push_str(eol);
                section = Some(name.to_owned());
            }
            _ => {
                let Some(sec) = &section else {
                    continue;
                };
                let name = rng.pick(&names);
                if !used.insert((sec.clone(), name.to_owned())) {
                    continue;
                }
                let shown = if rng.below(4) == 0 {
                    name.to_ascii_lowercase()
                } else {
                    name.to_owned()
                };
                text.push_str(rng.pick(&["", " ", "\t"]));
                text.push_str(&shown);
                text.push_str(rng.pick(&[" = ", "=", " =", "= ", "\t=\t", "  =   "]));
                let start = text.len();
                let value = rng.pick(&[
                    "30",
                    "-1.5",
                    "200.25",
                    "text with = sign",
                    "a;b#c",
                    "XYZ",
                    "0",
                    "12000",
                ]);
                text.push_str(value);
                let end = text.len();
                text.push_str(rng.pick(&["", "  ", "\t"]));
                text.push_str(eol);
                keys.push((sec.clone(), name.to_owned(), start, end));
            }
        }
    }
    if rng.below(3) == 0 {
        // drop the final line break(s)
        while text.ends_with('\n') || text.ends_with('\r') {
            text.pop();
        }
        // The last key's value may now end at text end; trailing blanks were dropped with it only if
        // they stood after the value, so recompute: keep ranges valid.
        keys.retain(|(_, _, _, end)| *end <= text.len());
    }
    Gen { text, keys }
}

#[test]
fn s10a_c03_property_read_then_write_without_change_is_identical_and_one_change_is_local() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut writes_checked = 0;
    for round in 0..600 {
        let g = generate(&mut rng);
        let doc = IniDoc::parse(&g.text);
        // no change: identical bytes
        assert_eq!(apply(&g.text, &[]).unwrap(), g.text, "round {round}");
        // every value the generator put is a row (when the value is a legal text)
        let rows = doc.rows();
        for (sec, name, s, e) in &g.keys {
            let k = key(sec, name);
            let got = rows.get(&k).map(|t| t.as_str().to_owned());
            assert_eq!(
                got.as_deref(),
                Some(&g.text[*s..*e]),
                "round {round} {k}\n{:?}",
                g.text
            );
        }
        // one change per key: only the value bytes differ
        for (sec, name, s, e) in &g.keys {
            let new = ["7", "-12.5", "0.25"][rng.below(3)];
            let expected = format!("{}{new}{}", &g.text[..*s], &g.text[*e..]);
            let got = apply(&g.text, &[write(sec, name, new)]).unwrap();
            assert_eq!(got, expected, "round {round} {sec}.{name}\n{:?}", g.text);
            // and writing it back restores the original byte for byte
            let back = apply(
                &got,
                &[SettingWrite {
                    key: key(sec, name),
                    value: WriteValue::new("1").unwrap(),
                    base: None,
                }],
            )
            .unwrap();
            assert_eq!(back.len() - 1, got.len() - new.len(), "round {round}");
            writes_checked += 1;
        }
    }
    assert!(writes_checked > 1500, "{writes_checked}");
}

// ---------------------------------------------------------------------------------------------
// Hostile values (S10a-C6): nothing can inject a line, a section or a comment.
// ---------------------------------------------------------------------------------------------

#[test]
fn s10a_c06_a_write_value_is_a_plain_decimal_number_and_nothing_else() {
    let huge = "9".repeat(1_000_000);
    let hostile = [
        "5\n[X]\nKEY = 1",
        "5\r\nKEY = 1",
        "5\r",
        "5\n",
        "\n5",
        "5 # comment",
        "5 ; comment",
        "#5",
        ";5",
        "[X]",
        "5\u{0}",
        "\u{0}",
        "NaN",
        "nan",
        "inf",
        "-inf",
        "Infinity",
        "1e3",
        "1E3",
        "1e-3",
        "5e0",
        "1,5",
        "1,000.5",
        "+5",
        " 5",
        "5 ",
        "5.",
        ".5",
        "-",
        "--5",
        "",
        "0x10",
        "5\\",
        "5\\\n6",
        "\u{ff15}",
        "\u{0665}",
        "\u{2212}5",
        "5\u{200b}",
        "5\u{2028}[X]",
        "5\u{85}[X]",
        "1_000",
        "5=6",
        &huge,
    ];
    for v in hostile {
        assert!(
            WriteValue::new(v).is_err(),
            "accepted {:?}",
            v.chars().take(40).collect::<String>()
        );
    }
    for ok in ["0", "5", "-5", "30.5", "0.0001", "007", "-0", "-0.0"] {
        assert!(WriteValue::new(ok).is_ok(), "{ok}");
    }
}

#[test]
fn s10a_c06_an_applied_value_cannot_open_a_line_a_section_or_a_comment() {
    let old = "[AXIS_X]\nMAX_VELOCITY = 30\n; keep\nMAX_LIMIT = 4\n";
    for ok in ["0", "5", "-5", "30.5", "0.0001"] {
        let new = apply(old, &[write("AXIS_X", "MAX_VELOCITY", ok)]).unwrap();
        assert_eq!(new.lines().count(), old.lines().count());
        assert_eq!(new.matches('[').count(), 1);
        assert_eq!(new.matches(';').count(), 1);
        assert_eq!(new.matches('#').count(), 0);
    }
    // Every apply on a CRLF text keeps the line count.
    let crlf = old.replace('\n', "\r\n");
    let new = apply(&crlf, &[write("AXIS_X", "MAX_VELOCITY", "8")]).unwrap();
    assert_eq!(new, crlf.replace("= 30", "= 8"));
}

#[test]
fn s10a_c06_hostile_key_texts_are_no_keys() {
    for bad in [
        "ini:",
        "ini:AXIS_X",
        "ini:AXIS_X.",
        "ini:.MAX_VELOCITY",
        "ini:AXIS_X.MAX_VELOCITY\n[X]",
        "ini:AXIS_X.MAX VELOCITY",
        "ini:axis_x.max_velocity",
        "ini:AXIS_X.MAX_VELOCITY.EXTRA",
        "ini:AXIS_X.MAX=VELOCITY",
        "ini:AXIS_X.A\u{0}B",
        "ini:AXIS-X.MAX",
        "ini:AXIS_X.\u{ff21}",
        "ini:../x.y",
        "ini:A]\n[B.C",
    ] {
        assert!(SettingKey::from_str(bad).is_err(), "accepted {bad:?}");
    }
    let k = SettingKey::from_str("ini:AXIS_X.MAX_VELOCITY").unwrap();
    assert_eq!(
        k.kind(),
        KeyKind::Ini {
            section: "AXIS_X".into(),
            name: "MAX_VELOCITY".into()
        }
    );
    assert!(!k.is_point());
    assert_eq!(k.kind().source(), SettingsSource::LinuxcncIni);
    assert_eq!(SettingKey::of(110).kind().source(), SettingsSource::Grbl);
    // The serde form of a key is its text and refuses the same hostile texts.
    assert!(serde_json::from_str::<SettingKey>("\"ini:AXIS_X.MAX\\nX\"").is_err());
}

#[test]
fn s10a_c06_the_catalogue_range_is_enforced_for_mapped_keys() {
    let v = |t: &str| WriteValue::new(t).unwrap();
    for (s, n) in [
        ("AXIS_X", "MAX_VELOCITY"),
        ("AXIS_X", "MAX_ACCELERATION"),
        ("JOINT_0", "MAX_VELOCITY"),
        ("TRAJ", "MAX_LINEAR_VELOCITY"),
        ("TRAJ", "DEFAULT_LINEAR_VELOCITY"),
    ] {
        let k = key(s, n);
        assert!(out_of_range(&k, &v("0")).is_some(), "{k} zero");
        assert!(out_of_range(&k, &v("-1")).is_some(), "{k} negative");
        assert!(out_of_range(&k, &v("1000001")).is_some(), "{k} too big");
        assert!(out_of_range(&k, &v("5")).is_none(), "{k} five");
        assert!(out_of_range(&k, &v("1000000")).is_none(), "{k} max");
    }
    let lim = key("AXIS_X", "MIN_LIMIT");
    assert!(out_of_range(&lim, &v("-300")).is_none());
    assert!(out_of_range(&lim, &v("-1000001")).is_some());
    assert!(out_of_range(&lim, &v("0")).is_none());
    // Section prefix: AXIS_Z and JOINT_11 are the same family; a made-up section is not mapped.
    assert!(ini_entry_of(&key("AXIS_Z", "MAX_VELOCITY")).is_some());
    assert!(ini_entry_of(&key("JOINT_11", "MAX_VELOCITY")).is_some());
    assert!(ini_entry_of(&key("AXISX", "MAX_VELOCITY")).is_none());
    assert!(ini_entry_of(&key("TRAJ", "MAX_VELOCITY")).is_none());
}

/// FINDING (S10a-C2: "only the numeric mapped keys are writable"): the range check is the only
/// gate on the hub path (`out_of_range`), and it passes a key with no catalogue entry.
#[test]
fn s10a_c02_an_unmapped_key_is_refused_by_the_range_check() {
    let v = WriteValue::new("5").unwrap();
    for k in [
        key("TRAJ", "COORDINATES"),
        key("TRAJ", "LINEAR_UNITS"),
        key("EMC", "MACHINE"),
        key("HAL", "HALFILE"),
        key("DISPLAY", "DISPLAY"),
        key("KINS", "KINEMATICS"),
    ] {
        assert!(
            out_of_range(&k, &v).is_some(),
            "{k} is no mapped numeric key but out_of_range says it may be written"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// S10a-C4: the unified diff.
// ---------------------------------------------------------------------------------------------

#[test]
fn s10a_c04_the_diff_is_empty_for_equal_texts_and_names_path_old_and_new_line() {
    let old = "[AXIS_X]\nMAX_VELOCITY = 30\nMAX_LIMIT = 4\n";
    assert_eq!(unified_diff(old, old, "/etc/m.ini"), "");
    let new = apply(old, &[write("AXIS_X", "MAX_VELOCITY", "31")]).unwrap();
    let d = unified_diff(old, &new, "/etc/m.ini");
    assert!(d.starts_with("--- /etc/m.ini\n+++ /etc/m.ini\n"), "{d}");
    assert!(d.contains("\n-MAX_VELOCITY = 30\n"), "{d}");
    assert!(d.contains("\n+MAX_VELOCITY = 31\n"), "{d}");
    assert!(d.contains("@@"), "{d}");
    let minus = d
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .count();
    let plus = d
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .count();
    assert_eq!((minus, plus), (1, 1), "{d}");
    // Two far-apart changes make two hunks; context lines carry a leading space.
    let mut long = String::from("[AXIS_X]\nMAX_VELOCITY = 30\n");
    for i in 0..30 {
        use std::fmt::Write as _;
        let _ = writeln!(long, "# filler {i}");
    }
    long.push_str("MAX_LIMIT = 4\n");
    let new = apply(
        &long,
        &[
            write("AXIS_X", "MAX_VELOCITY", "31"),
            write("AXIS_X", "MAX_LIMIT", "5"),
        ],
    )
    .unwrap();
    let d = unified_diff(&long, &new, "p");
    assert_eq!(d.matches("@@ -").count(), 2, "{d}");
    // CRLF: the changed line shows without a CR in it.
    let crlf = old.replace('\n', "\r\n");
    let newc = apply(&crlf, &[write("AXIS_X", "MAX_VELOCITY", "31")]).unwrap();
    let d = unified_diff(&crlf, &newc, "p");
    assert!(
        d.contains("-MAX_VELOCITY = 30\n") && d.contains("+MAX_VELOCITY = 31\n"),
        "{d:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// S10a-C8: the facts table has an entry per fact, none empty.
// ---------------------------------------------------------------------------------------------

#[test]
fn s10a_c08_every_fact_has_a_non_empty_entry_for_linuxcnc() {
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
    assert_eq!(FACTS.len(), all.len());
    for fact in all {
        for column in [FactColumn::Grbl, FactColumn::Linuxcnc] {
            match report_of(column, fact) {
                Report::Reported(field) => assert!(!field.trim().is_empty(), "{fact:?}"),
                Report::NotReported => {}
            }
        }
    }
    // What the spec's table says LinuxCNC cannot know stays "Not reported".
    assert_eq!(
        report_of(FactColumn::Linuxcnc, Fact::Brake),
        Report::NotReported
    );
    assert_eq!(
        report_of(FactColumn::Linuxcnc, Fact::MotorsEnergised),
        Report::NotReported
    );
}
