//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slices 10b (Smoothieware) and 10c (Duet,
//! `config.g`) for `curvyo-connector-core`, written from the criteria and ADR xc9v before the
//! implementation's tests were read: the two byte-preserving parsers and their write gate
//! (S10b-C1, C2, C5, C7; S10c-C1, C2, C6, C8). A corrupted firmware config means a machine that
//! moves wrong, so the attacks are byte preservation over hand-written and generated texts and
//! values that could inject a line, a comment, a second token or a second code.
//!
//! The gate of a write is `plan_for` (what is refused or already held) followed by `apply_for`
//! (the splice, which refuses a held line); `change` below is both, as the connector runs them.
#![allow(
    clippy::assert_is_empty,
    clippy::redundant_closure_for_method_calls,
    clippy::case_sensitive_file_extension_comparisons,
    clippy::format_push_string,
    clippy::manual_string_new,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::needless_pass_by_value,
    clippy::cast_possible_truncation,
    clippy::type_complexity,
    clippy::manual_contains
)]

use std::collections::BTreeMap;
use std::str::FromStr;

use curvyo_connector_core::facts::{Fact, FactColumn, Report, report_of};
use curvyo_connector_core::{
    SettingKey, SettingWrite, SettingsSource, WriteValue, apply_for, duet_words, file_entry_of,
    key_changes, out_of_range, plan_for, review_for, rows_for,
};

const SMOOTHIE: SettingsSource = SettingsSource::SmoothieConfig;
const DUET: SettingsSource = SettingsSource::DuetConfigG;

fn sk(name: &str) -> SettingKey {
    SettingKey::of_smoothie(name)
}

fn dk(code: &str, letter: char) -> SettingKey {
    SettingKey::of_duet(code, letter)
}

fn w(key: SettingKey, value: &str) -> SettingWrite {
    SettingWrite {
        key,
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

/// The write as the connector runs it: the plan, then the splice of the rows still open. `Err`
/// is a write that does not happen (a refused row, a held line), `Ok` the new text.
fn change(source: SettingsSource, text: &str, rows: &[SettingWrite]) -> Result<String, String> {
    let plan = plan_for(source, text, rows);
    if let Some((key, why)) = plan.refused.first() {
        return Err(format!("{key} refused: {why}"));
    }
    apply_for(source, text, &plan.open).map_err(|e| e.to_string())
}

fn value_of(source: SettingsSource, text: &str, key: &SettingKey) -> Option<String> {
    rows_for(source, text)
        .get(key)
        .map(|t| t.as_str().to_owned())
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

// ---------------------------------------------------------------------------------------------
// Smoothieware (S10b-C1): byte preservation over hand-written texts. `{}` stands where the value
// of `alpha_steps_per_mm` is; the expected text is the template with the new value.
// ---------------------------------------------------------------------------------------------

fn smoothie_cases() -> Vec<(&'static str, String, &'static str)> {
    let long_comment = "x".repeat(200_000);
    let long_value = format!("pin_note {}", "9".repeat(100_000));
    vec![
        (
            "trailing comment, two spaces",
            "alpha_steps_per_mm   {}   # steps per mm of X\nbeta_steps_per_mm 80\n".into(),
            "80",
        ),
        (
            "tabs and trailing comment",
            "alpha_steps_per_mm\t\t{}\t# c\n".into(),
            "80",
        ),
        (
            "comment glued to the value",
            "alpha_steps_per_mm {}# glued\n".into(),
            "80",
        ),
        (
            "hash with nothing after",
            "alpha_steps_per_mm {} #\n".into(),
            "80",
        ),
        (
            "full line comments, blanks, indented key",
            "# top\n\n   \n  # indented comment\n\talpha_steps_per_mm {}  # c\n\n# end".into(),
            "80",
        ),
        (
            "crlf",
            "# c\r\nalpha_steps_per_mm {} # c\r\nbeta_steps_per_mm 80\r\n".into(),
            "80",
        ),
        (
            "mixed line ends",
            "a 1\r\nalpha_steps_per_mm {}\nb 2\r\n".into(),
            "80",
        ),
        (
            "no final newline",
            "beta_steps_per_mm 80\nalpha_steps_per_mm {}".into(),
            "80",
        ),
        (
            "no final newline with comment",
            "alpha_steps_per_mm {} # last".into(),
            "80",
        ),
        (
            "bom",
            "\u{feff}# bom first\nalpha_steps_per_mm {}  # c\n".into(),
            "80",
        ),
        (
            "commented out twin above",
            "# alpha_steps_per_mm 99\n#alpha_steps_per_mm 98\nalpha_steps_per_mm {}\n".into(),
            "80",
        ),
        (
            "similar keys around",
            "alpha_steps_per_mm_x 7\nalpha_steps_per_mm {}\nxalpha_steps_per_mm 8\nalpha_steps 9\n"
                .into(),
            "80",
        ),
        (
            "unicode in comment",
            "alpha_steps_per_mm {}  # \u{fc}ber \u{901f}\u{5ea6} \u{1f527}\n".into(),
            "80",
        ),
        (
            "very long comment line",
            format!("alpha_steps_per_mm {{}}  # {long_comment}\n# {long_comment}\n"),
            "80",
        ),
        (
            "very long other value (no row)",
            format!("{long_value}\nalpha_steps_per_mm {{}}\n"),
            "80",
        ),
        (
            "decimal and negative old value",
            "alpha_steps_per_mm {}   # c\n".into(),
            "80.250",
        ),
        (
            "equal sign in comment",
            "alpha_steps_per_mm {} # a=b # c\n".into(),
            "80",
        ),
        (
            "key repeated in a comment after the value",
            "alpha_steps_per_mm {} # alpha_steps_per_mm 5\n".into(),
            "80",
        ),
    ]
}

#[test]
fn s10b_c01_one_changed_value_changes_only_that_values_bytes() {
    let key = sk("alpha_steps_per_mm");
    for (name, template, old) in smoothie_cases() {
        let text = template.replace("{}", old);
        assert_eq!(
            value_of(SMOOTHIE, &text, &key).as_deref(),
            Some(old),
            "{name}: read"
        );
        for new in ["125.5", "7", "1000000", "0.001"] {
            let got = change(SMOOTHIE, &text, &[w(key.clone(), new)]);
            if old == new {
                continue;
            }
            assert_eq!(got, Ok(template.replace("{}", new)), "{name} -> {new}");
        }
        // Writing what is there writes nothing: no open row, identical bytes.
        let same = w(key.clone(), old.trim_start_matches('-'));
        let plan = plan_for(SMOOTHIE, &text, &[w(key.clone(), old)]);
        assert!(plan.open.is_empty(), "{name}: same value is open");
        assert!(plan.refused.is_empty(), "{name}: same value is refused");
        let _ = same;
        assert_eq!(
            change(SMOOTHIE, &text, &[w(key.clone(), old)]),
            Ok(text.clone()),
            "{name}: same value"
        );
        // Numerically the same value in other digits: still nothing.
        if old == "80" {
            for same in ["80.0", "80.000"] {
                assert!(
                    plan_for(SMOOTHIE, &text, &[w(key.clone(), same)])
                        .open
                        .is_empty(),
                    "{name}: {same}"
                );
            }
        }
    }
}

#[test]
fn s10b_c01_the_fixture_style_text_reads_into_rows_named_by_key_and_parses_back_identically() {
    let text = "# Smoothieboard config\nalpha_steps_per_mm 80   # X\nbeta_steps_per_mm  80\ngamma_steps_per_mm 1600\n\nalpha_step_pin 2.0^   # pin\nalpha_dir_pin  0.5!\nuart0.baud_rate 115200\ndefault_feed_rate 4000\nacceleration 3000\nalpha_max 200\nalpha_min 0\n";
    let table = rows_for(SMOOTHIE, text);
    for (k, v) in [
        ("alpha_steps_per_mm", "80"),
        ("beta_steps_per_mm", "80"),
        ("gamma_steps_per_mm", "1600"),
        ("alpha_dir_pin", "0.5!"),
        ("uart0.baud_rate", "115200"),
        ("default_feed_rate", "4000"),
        ("alpha_min", "0"),
    ] {
        assert_eq!(
            table.get(&sk(k)).map(|t| t.as_str()),
            Some(v),
            "row smoothie:{k}"
        );
    }
    // A commented key has no row.
    assert!(rows_for(SMOOTHIE, "# alpha_min 5\n").is_empty());
    // Every row of the text, written with the value it already has, changes nothing.
    let rows: Vec<SettingWrite> = table
        .iter()
        .filter_map(|(k, t)| WriteValue::new(t.as_str()).ok().map(|v| (k.clone(), v)))
        .map(|(key, value)| SettingWrite {
            key,
            value,
            base: None,
        })
        .collect();
    assert!(!rows.is_empty());
    assert_eq!(apply_for(SMOOTHIE, text, &rows).unwrap(), text);
    assert_eq!(
        change(
            SMOOTHIE,
            text,
            &rows
                .iter()
                .filter(|r| file_entry_of(&r.key).is_some())
                .cloned()
                .collect::<Vec<_>>()
        )
        .unwrap(),
        text,
        "no change identical"
    );
    // Rows are named in words with the key as secondary text: the catalogue knows the mapped ones.
    for k in ["alpha_steps_per_mm", "acceleration", "alpha_min"] {
        let entry = file_entry_of(&sk(k)).unwrap_or_else(|| panic!("{k} is not mapped"));
        assert!(!entry.words.trim().is_empty());
        assert_ne!(entry.words, k, "the row's name is words, not the key");
    }
    // A row for an unknown key exists (read-only), but is no catalogue entry.
    assert!(file_entry_of(&sk("uart0.baud_rate")).is_none());
}

#[test]
fn s10b_c01_a_key_the_catalogue_does_not_map_or_whose_value_is_no_plain_number_is_never_written() {
    let refused_texts = [
        // mapped key, value that is not a plain number
        "alpha_steps_per_mm 80mm\n",
        "alpha_steps_per_mm 80 90\n",
        "alpha_steps_per_mm abc\n",
        "alpha_steps_per_mm nan\n",
        "alpha_steps_per_mm inf\n",
        "alpha_steps_per_mm 1e999\n",
        "alpha_steps_per_mm 0x50\n",
        "alpha_steps_per_mm 80,5\n",
        "alpha_steps_per_mm 80!\n",
        "alpha_steps_per_mm 2.0^\n",
        // the key as it is cased in the firmware only
        "ALPHA_STEPS_PER_MM 80\n",
    ];
    let key = sk("alpha_steps_per_mm");
    for text in refused_texts {
        assert!(
            change(SMOOTHIE, text, &[w(key.clone(), "81")]).is_err(),
            "written over {text:?}"
        );
    }
    // keys that read like numbers but are not mapped (pins, baud rate): refused per row
    let text = "alpha_step_pin 2.0\nuart0.baud_rate 115200\ndefault_feed_rate 4000\n";
    for k in ["alpha_step_pin", "uart0.baud_rate", "nothing_here"] {
        let got = change(SMOOTHIE, text, &[w(sk(k), "5")]);
        assert!(got.is_err(), "{k} was written: {got:?}");
        let plan = plan_for(SMOOTHIE, text, &[w(sk(k), "5")]);
        assert!(
            plan.open.is_empty() && plan.refused.len() == 1,
            "{k}: {plan:?}"
        );
    }
    // a key without a value has no row and cannot be written
    assert!(change(SMOOTHIE, "alpha_steps_per_mm\n", &[w(key.clone(), "5")]).is_err());
    assert!(change(SMOOTHIE, "", &[w(key.clone(), "5")]).is_err());
    // a mapped plain number stays writable next to refused rows (per row, not all or nothing is
    // judged by `plan`: the refused row is listed, the other is open)
    let plan = plan_for(
        SMOOTHIE,
        text,
        &[
            w(sk("alpha_step_pin"), "5"),
            w(sk("default_feed_rate"), "5000"),
        ],
    );
    assert_eq!(plan.refused.len(), 1);
    assert_eq!(plan.open.len(), 1);
    assert_eq!(
        apply_for(SMOOTHIE, text, &plan.open).unwrap(),
        "alpha_step_pin 2.0\nuart0.baud_rate 115200\ndefault_feed_rate 5000\n"
    );
}

#[test]
fn s10b_c01_a_key_that_stands_twice_is_read_only_and_the_other_keys_stay_writable() {
    let text = "alpha_steps_per_mm 80\nbeta_steps_per_mm 90 # b\nalpha_steps_per_mm 100\n";
    assert!(change(SMOOTHIE, text, &[w(sk("alpha_steps_per_mm"), "81")]).is_err());
    assert_eq!(
        change(SMOOTHIE, text, &[w(sk("beta_steps_per_mm"), "91")]).unwrap(),
        "alpha_steps_per_mm 80\nbeta_steps_per_mm 91 # b\nalpha_steps_per_mm 100\n"
    );
    // A write of both fails as a whole: no half-written text is produced.
    let both = [
        w(sk("beta_steps_per_mm"), "91"),
        w(sk("alpha_steps_per_mm"), "81"),
    ];
    assert!(change(SMOOTHIE, text, &both).is_err());
}

#[test]
fn s10b_c01_two_changes_at_once_touch_only_their_two_values() {
    let text = "alpha_steps_per_mm 80  # x\nbeta_steps_per_mm 80\t# y\ngamma_steps_per_mm 1600\n";
    let got = change(
        SMOOTHIE,
        text,
        &[
            w(sk("gamma_steps_per_mm"), "400"),
            w(sk("alpha_steps_per_mm"), "100.5"),
        ],
    )
    .unwrap();
    assert_eq!(
        got,
        "alpha_steps_per_mm 100.5  # x\nbeta_steps_per_mm 80\t# y\ngamma_steps_per_mm 400\n"
    );
}

#[test]
fn s10b_c02_the_review_is_key_old_new_not_a_file_diff() {
    let text = "alpha_steps_per_mm 80 # c\nbeta_steps_per_mm 90\n";
    let rows = [
        w(sk("alpha_steps_per_mm"), "81"),
        w(sk("beta_steps_per_mm"), "91.5"),
    ];
    let review = review_for(SMOOTH_SRC, text, &rows, "config").unwrap();
    let lines: Vec<&str> = review.lines().collect();
    assert_eq!(lines.len(), 2, "one line per key: {review}");
    assert!(
        lines[0].contains("alpha_steps_per_mm")
            && lines[0].contains("80")
            && lines[0].contains("81")
    );
    assert!(
        lines[1].contains("beta_steps_per_mm")
            && lines[1].contains("90")
            && lines[1].contains("91.5")
    );
    assert!(
        !review.contains("@@") && !review.contains("--- "),
        "{review}"
    );
    let changes = key_changes(SMOOTHIE, text, &rows);
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].from, "80");
    assert_eq!(changes[0].to, "81");
    // a row the file cannot take refuses the review, no preview of an impossible write
    let twice = "alpha_steps_per_mm 1\nalpha_steps_per_mm 2\n";
    assert!(review_for(SMOOTH_SRC, twice, &rows[..1], "config").is_err());
}

const SMOOTH_SRC: SettingsSource = SMOOTHIE;

// ---------------------------------------------------------------------------------------------
// Hostile values and ranges (both sources)
// ---------------------------------------------------------------------------------------------

#[test]
fn s10bc_hostile_values_are_no_value_so_nothing_can_inject_a_line_comment_or_token() {
    let mega = "9".repeat(1_000_000);
    let hostile: Vec<String> = [
        "5\nbeta_steps_per_mm 1",
        "5\r\nM999",
        "5\n",
        "5\r",
        "\n5",
        "5 # evil",
        "5#evil",
        "5;evil",
        "5 6",
        "5\t6",
        " 5",
        "5 ",
        "NaN",
        "nan",
        "inf",
        "-inf",
        "Infinity",
        "1e3",
        "1E3",
        "1e-3",
        "5e0",
        "+5",
        "0x10",
        "1,5",
        "1.5.2",
        "--5",
        "5-",
        ".5",
        "5.",
        "-",
        "",
        "{move.axes[0].max}",
        "5*71",
        "5\u{0}",
        "\u{663}",
        "5\u{ff10}",
        "X5",
        "5:5",
        "\"5\"",
        "5\u{2028}M999",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .chain(std::iter::once(mega))
    .collect();
    for v in &hostile {
        assert!(
            WriteValue::new(v).is_err(),
            "{:?} is accepted as a value",
            v.chars().take(40).collect::<String>()
        );
    }
    for good in ["0", "5", "-5", "5.5", "-0.25", "000123", "80.000"] {
        assert!(WriteValue::new(good).is_ok(), "{good}");
    }
    // Keys that are no key: nothing parses into a row that could name a second code or key.
    for bad in [
        "smoothie:",
        "smoothie:a b",
        "smoothie:a#b",
        "smoothie:a\nb",
        "smoothie:a\rb",
        "smoothie:a=b",
        "smoothie:a;b",
        "smoothie:\u{fc}ber",
        "duet:M92",
        "duet:M92.",
        "duet:M92.XY",
        "duet:M92.X\nM999",
        "duet:M92.X M999",
        "duet:M92.1",
        "duet:X.X",
        "duet:M92.X;M999",
        "duet:M 92.X",
        "duet:M92S.X",
    ] {
        let parsed = SettingKey::from_str(bad);
        assert!(parsed.is_err(), "{bad:?} parsed as {parsed:?}");
    }
    let long = format!("smoothie:{}", "a".repeat(200));
    assert!(SettingKey::from_str(&long).is_err());
    assert!(SettingKey::from_str("smoothie:alpha_steps_per_mm").is_ok());
    assert!(SettingKey::from_str("duet:M92.X").is_ok());
    assert!(SettingKey::from_str("duet:M208S1.X").is_ok());
}

#[test]
fn s10bc_ranges_are_enforced_by_the_catalogue_for_both_sources() {
    let rejected = [
        ("smoothie:alpha_steps_per_mm", "0"),
        ("smoothie:alpha_steps_per_mm", "-1"),
        ("smoothie:alpha_steps_per_mm", "1000001"),
        ("smoothie:acceleration", "0"),
        ("smoothie:default_feed_rate", "0"),
        ("smoothie:alpha_min", "-100001"),
        ("smoothie:alpha_max", "100001"),
        ("smoothie:z_junction_deviation", "-0.1"),
        ("smoothie:alpha_homing_retract_mm", "-1"),
        ("duet:M92.X", "0"),
        ("duet:M92.X", "-80"),
        ("duet:M203.Y", "0"),
        ("duet:M203.Y", "1000001"),
        ("duet:M201.Z", "0"),
        ("duet:M566.X", "-1"),
        ("duet:M566.X", "1000001"),
        ("duet:M208.X", "-100001"),
        ("duet:M208S1.Z", "100001"),
    ];
    for (key, value) in rejected {
        let key = SettingKey::from_str(key).unwrap();
        let v = WriteValue::new(value).unwrap();
        assert!(
            out_of_range(&key, &v).is_some(),
            "{key} = {value} is allowed"
        );
    }
    let accepted = [
        ("smoothie:alpha_steps_per_mm", "1000000"),
        ("smoothie:alpha_steps_per_mm", "0.001"),
        ("smoothie:z_junction_deviation", "0"),
        ("smoothie:alpha_min", "-100000"),
        ("smoothie:alpha_max", "100000"),
        ("duet:M92.X", "80"),
        ("duet:M566.X", "0"),
        ("duet:M208.X", "-100000"),
        ("duet:M208S1.Z", "-5"),
    ];
    for (key, value) in accepted {
        let key = SettingKey::from_str(key).unwrap();
        let v = WriteValue::new(value).unwrap();
        assert_eq!(out_of_range(&key, &v), None, "{key} = {value}");
    }
    // A write the range refuses is refused by the plan, and nothing is spliced.
    let text = "alpha_steps_per_mm 80\n";
    let plan = plan_for(SMOOTHIE, text, &[w(sk("alpha_steps_per_mm"), "0")]);
    assert!(plan.open.is_empty());
    assert_eq!(plan.refused.len(), 1);
    let text = "M92 X80 Y80\nM208 X300 Y200\n";
    let plan = plan_for(DUET, text, &[w(dk("M208", 'X'), "-100001")]);
    assert!(plan.open.is_empty());
    assert_eq!(plan.refused.len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Smoothieware: generated texts. Read then no change is identical; one change makes every other
// byte identical. The generator knows where it put each value.
// ---------------------------------------------------------------------------------------------

struct SmGen {
    eol: &'static str,
    /// Each line is a literal or a mapped line with a value inside.
    lines: Vec<SmLine>,
    final_newline: bool,
}

enum SmLine {
    Literal(String),
    /// prefix, key, spacing, value, suffix, writable
    Mapped {
        prefix: String,
        key: String,
        gap: String,
        value: String,
        suffix: String,
        writable: bool,
    },
}

impl SmGen {
    fn text(&self, replace: Option<(usize, &str)>) -> String {
        let mut out = String::new();
        let n = self.lines.len();
        for (i, line) in self.lines.iter().enumerate() {
            match line {
                SmLine::Literal(s) => out.push_str(s),
                SmLine::Mapped {
                    prefix,
                    key,
                    gap,
                    value,
                    suffix,
                    ..
                } => {
                    out.push_str(prefix);
                    out.push_str(key);
                    out.push_str(gap);
                    match replace {
                        Some((at, v)) if at == i => out.push_str(v),
                        _ => out.push_str(value),
                    }
                    out.push_str(suffix);
                }
            }
            if i + 1 < n || self.final_newline {
                out.push_str(self.eol);
            }
        }
        out
    }
}

fn smoothie_generate(rng: &mut Rng) -> SmGen {
    let mapped = [
        "alpha_steps_per_mm",
        "beta_steps_per_mm",
        "gamma_steps_per_mm",
        "default_feed_rate",
        "acceleration",
        "alpha_max_rate",
        "alpha_min",
        "alpha_max",
        "junction_deviation",
        "alpha_fast_homing_rate_mm_s",
    ];
    let unmapped = [
        "alpha_step_pin 2.0^",
        "uart0.baud_rate 115200",
        "temperature_control.hotend.enable true",
        "# alpha_steps_per_mm 5",
        "#acceleration 7",
        "",
        "   ",
        "\t# tab comment alpha_min 3",
        "extruder.hotend.steps_per_mm 140",
        "  # \u{fc}ber",
    ];
    let mut used = Vec::new();
    let mut lines = Vec::new();
    for _ in 0..(4 + rng.below(30)) {
        if rng.below(3) == 0 {
            lines.push(SmLine::Literal(rng.pick(&unmapped).to_owned()));
            continue;
        }
        let key = rng.pick(&mapped);
        let dup = used.contains(&key);
        used.push(key);
        let (value, plain) = match rng.below(8) {
            0 => ("80mm".to_owned(), false),
            1 => ("1 2".to_owned(), false),
            2 => ("abc".to_owned(), false),
            3 if key.ends_with("_min") => {
                (format!("-{}.{}", rng.below(500), rng.below(1000)), true)
            }
            4 => (format!("{}", 1 + rng.below(9000)), true),
            _ => (
                format!("{}.{:03}", 1 + rng.below(5000), rng.below(1000)),
                true,
            ),
        };
        let writable = plain && !dup;
        lines.push(SmLine::Mapped {
            prefix: rng.pick(&["", "", "  ", "\t"]).to_owned(),
            key: key.to_owned(),
            gap: rng.pick(&[" ", "  ", "\t", " \t ", "        "]).to_owned(),
            value,
            suffix: rng
                .pick(&["", "", " # c", "\t# c k", "# g", "   #", " # a # b"])
                .to_owned(),
            writable,
        });
    }
    // The first duplicate also makes the earlier line unwritable.
    let keys: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| match l {
            SmLine::Mapped { key, .. } => Some((i, key.clone())),
            SmLine::Literal(_) => None,
        })
        .collect();
    for (i, key) in &keys {
        if keys.iter().filter(|(_, k)| k == key).count() > 1
            && let SmLine::Mapped { writable, .. } = &mut lines[*i]
        {
            *writable = false;
        }
    }
    SmGen {
        eol: rng.pick(&["\n", "\r\n"]),
        lines,
        final_newline: rng.below(3) != 0,
    }
}

#[test]
fn s10b_c01_generated_texts_read_no_change_identical_one_change_everything_else_identical() {
    let mut rng = Rng(0x5eed_0b10_0001);
    let mut writes = 0;
    let mut refusals = 0;
    for case in 0..400 {
        let g = smoothie_generate(&mut rng);
        let text = g.text(None);
        let table = rows_for(SMOOTHIE, &text);
        for (i, line) in g.lines.iter().enumerate() {
            let SmLine::Mapped {
                key,
                value,
                writable,
                ..
            } = line
            else {
                continue;
            };
            let k = sk(key);
            // read: the first line of the key shows (the value as written, trimmed)
            if value.len() <= 255
                && g.lines
                    .iter()
                    .position(|l| matches!(l, SmLine::Mapped { key: k2, .. } if k2 == key))
                    == Some(i)
            {
                assert_eq!(
                    table.get(&k).map(|t| t.as_str()),
                    Some(value.as_str()),
                    "case {case} read {key}\n{text:?}"
                );
            }
            if *writable {
                // no change: identical
                assert_eq!(
                    change(SMOOTHIE, &text, &[w(k.clone(), value)]).as_deref(),
                    Ok(text.as_str()),
                    "case {case} no change {key}"
                );
                // one change: every other byte identical
                let new = "7.25";
                if value != new {
                    let got = change(SMOOTHIE, &text, &[w(k, new)]);
                    assert_eq!(
                        got.as_deref(),
                        Ok(g.text(Some((i, new))).as_str()),
                        "case {case} change {key}\n{text:?}"
                    );
                    writes += 1;
                }
            } else {
                let got = change(SMOOTHIE, &text, &[w(k, "7.25")]);
                assert!(
                    got.is_err(),
                    "case {case} wrote {key} = {value}\n{text:?}\n{got:?}"
                );
                refusals += 1;
            }
        }
    }
    assert!(writes > 200 && refusals > 50, "{writes} {refusals}");
}

// ---------------------------------------------------------------------------------------------
// Duet `config.g` (S10c-C1)
// ---------------------------------------------------------------------------------------------

const FIXTURE_LIKE: &str = "; Configuration file for a mill\r\nG21 ; mm\r\nM550 P\"a;b\"           ; name with a semicolon\r\nM584 X0 Y1 Z2\r\nM92 X80 Y80 Z400 E420:420  ; steps per mm\r\nM203 X6000 Y6000 Z180\r\nM201 X500 Y500 Z20\r\nM566 X300 Y300 Z30\r\nM208 X0 Y0 Z0 S1\r\nM208 X300 Y200 S0\r\nM98 P\"macros/start.g\"\r\n";

#[test]
fn s10c_c01_every_parameter_of_a_recognised_line_is_a_row_with_code_and_parameter_in_words() {
    let table = rows_for(DUET, FIXTURE_LIKE);
    for (code, letter, value) in [
        ("M92", 'X', "80"),
        ("M92", 'Z', "400"),
        ("M203", 'X', "6000"),
        ("M203", 'Z', "180"),
        ("M201", 'Y', "500"),
        ("M566", 'Z', "30"),
        ("M208S1", 'Z', "0"),
    ] {
        assert_eq!(
            table.get(&dk(code, letter)).map(|t| t.as_str()),
            Some(value),
            "duet:{code}.{letter}"
        );
    }
    // The other lines (M550, M584, G21, M98) have no row.
    for (key, _) in table.iter() {
        let s = key.as_str();
        assert!(
            [
                "duet:M92.",
                "duet:M203.",
                "duet:M201.",
                "duet:M566.",
                "duet:M208"
            ]
            .iter()
            .any(|p| s.starts_with(p)),
            "unexpected row {s}"
        );
    }
    // Secondary text and names in words.
    assert_eq!(duet_words("M92", 'X'), "M92 X");
    assert_eq!(duet_words("M208S1", 'Z'), "M208 S1 Z");
    for key in [
        dk("M92", 'X'),
        dk("M203", 'Z'),
        dk("M201", 'Y'),
        dk("M566", 'X'),
        dk("M208S1", 'X'),
        dk("M208", 'Y'),
    ] {
        let entry = file_entry_of(&key).unwrap_or_else(|| panic!("{key} unmapped"));
        assert!(!entry.words.trim().is_empty());
    }
    // Parse then write with no change gives identical bytes, for every row.
    let rows: Vec<SettingWrite> = table
        .iter()
        .filter_map(|(k, t)| WriteValue::new(t.as_str()).ok().map(|v| (k.clone(), v)))
        .map(|(key, value)| SettingWrite {
            key,
            value,
            base: None,
        })
        .collect();
    assert!(rows.len() >= 12);
    assert_eq!(apply_for(DUET, FIXTURE_LIKE, &rows).unwrap(), FIXTURE_LIKE);
    let mapped: Vec<SettingWrite> = rows
        .iter()
        .filter(|r| file_entry_of(&r.key).is_some())
        .cloned()
        .collect();
    assert!(mapped.len() >= 10);
    assert_eq!(change(DUET, FIXTURE_LIKE, &mapped).unwrap(), FIXTURE_LIKE);
}

/// `{}` stands at the value of the row under test; `row` is `code.letter`.
fn duet_writable_cases() -> Vec<(&'static str, String, (&'static str, char), &'static str)> {
    vec![
        ("plain", "M92 X{} Y80 Z400\n".into(), ("M92", 'X'), "80"),
        (
            "colon list on the same line, X",
            "M92 X{} Y80 Z400 E420:420\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "colon list on the same line, Z",
            "M92 X80 Y80 Z{} E420:420 ; c\n".into(),
            ("M92", 'Z'),
            "400",
        ),
        (
            "m203 mm/min",
            "M203 X6000 Y6000 Z{}\n".into(),
            ("M203", 'Z'),
            "180",
        ),
        ("m201", "M201 X{} Y500 Z20\n".into(), ("M201", 'X'), "500"),
        ("m566", "M566 X300 Y{} Z30\n".into(), ("M566", 'Y'), "300"),
        (
            "m208 s1",
            "M208 X0 Y0 Z{} S1\n".into(),
            ("M208S1", 'Z'),
            "0",
        ),
        (
            "m208 no s is the upper limit",
            "M208 X300 Y{}\n".into(),
            ("M208", 'Y'),
            "200",
        ),
        ("lower case", "m92 x{} y80\n".into(), ("M92", 'X'), "80"),
        ("any order", "M92 Z400 Y80 X{}\n".into(), ("M92", 'X'), "80"),
        (
            "comment after the line",
            "M92 X{} Y80 ; steps/mm X=99\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "comment glued without a blank",
            "M92 X{};Y99\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "star in the comment is no checksum",
            "M92 X{} ; sum*71\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "quoted semicolon on another line",
            "M550 P\"a;b\" ; name\nM92 X{}\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "line number",
            "N10 M92 X{} Y80\n".into(),
            ("M92", 'X'),
            "80",
        ),
        ("tabs", "M92\tX{}\tY80\n".into(), ("M92", 'X'), "80"),
        (
            "extra blanks",
            "M92   X{}     Y80   \n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "crlf",
            "; c\r\nM92 X{} Y80\r\nM203 X1 Y2\r\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "mixed line ends",
            "G90\r\nM92 X{} Y80\nM203 X1 Y2\r\n".into(),
            ("M92", 'X'),
            "80",
        ),
        ("no final newline", "M92 X80 Y{}".into(), ("M92", 'Y'), "80"),
        (
            "indented outside a block",
            "  M92 X{} Y80\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "negative old value",
            "M208 X{} Y200 S1\n".into(),
            ("M208S1", 'X'),
            "-5",
        ),
        ("bom", "\u{feff}; c\nM92 X{}\n".into(), ("M92", 'X'), "80"),
        (
            "include and other lines around",
            "M98 P\"macros/home.g\"\nM584 X0 Y1\nM92 X{}\nM501\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "commented twin above",
            "; M92 X999\n;M92 X998\nM92 X{}\n".into(),
            ("M92", 'X'),
            "80",
        ),
        (
            "very long comment",
            format!("M92 X{{}} ; {}\n", "x".repeat(200_000)),
            ("M92", 'X'),
            "80",
        ),
        (
            "after a closed block",
            "if exists(sys/x.g)\n  echo \"x\"\nM92 X{}\n".into(),
            ("M92", 'X'),
            "80",
        ),
    ]
}

#[test]
fn s10c_c01_a_change_touches_only_that_parameters_value_bytes() {
    for (name, template, (code, letter), old) in duet_writable_cases() {
        let text = template.replace("{}", old);
        let key = dk(code, letter);
        assert_eq!(
            value_of(DUET, &text, &key).as_deref(),
            Some(old),
            "{name}: read"
        );
        for new in ["125.5", "7", "99999"] {
            if old == new {
                continue;
            }
            assert_eq!(
                change(DUET, &text, &[w(key.clone(), new)]),
                Ok(template.replace("{}", new)),
                "{name} -> {new}"
            );
        }
        assert_eq!(
            change(DUET, &text, &[w(key.clone(), old)]),
            Ok(text.clone()),
            "{name}: same value"
        );
        assert!(
            plan_for(DUET, &text, &[w(key.clone(), old)])
                .open
                .is_empty(),
            "{name}: same value open"
        );
    }
}

#[test]
fn s10c_c01_m208_with_an_explicit_s0_stays_writable_as_the_upper_limit() {
    // The file of the task: `M208 X300 Y200 S0` is the upper limit written with its S word.
    let text = "M208 X0 Y0 Z0 S1\nM208 X300 Y200 S0\n";
    let table = rows_for(DUET, text);
    let upper: Vec<&SettingKey> = table
        .iter()
        .map(|(k, _)| k)
        .filter(|k| k.as_str().starts_with("duet:M208") && !k.as_str().starts_with("duet:M208S1"))
        .collect();
    assert!(!upper.is_empty(), "no row for the line with S0: {table:?}");
    for key in upper {
        let got = change(DUET, text, &[w(key.clone(), "310")]);
        assert!(
            got.is_ok(),
            "{key} (the line `M208 X300 Y200 S0`) is a row but cannot be written: {got:?}"
        );
        assert_eq!(
            got.unwrap().lines().count(),
            2,
            "{key}: only one value changes"
        );
    }
    // Both spellings of the upper limit are one code for the duplicate check.
    let twice = "M208 X300 Y200\nM208 S0 X310\n";
    for (key, _) in rows_for(DUET, twice).iter() {
        if key.as_str().ends_with(".X") && !key.as_str().contains("S1") {
            assert!(
                change(DUET, twice, &[w(key.clone(), "320")]).is_err(),
                "{key}: the same limit is set on two lines, a write is silently overridden"
            );
        }
    }
}

#[test]
fn s10c_c01_lines_the_gate_must_not_write_are_read_only() {
    let held: Vec<(&str, &str, (&str, char))> = vec![
        ("checksum", "N10 M92 X80 Y80*71\n", ("M92", 'X')),
        ("checksum on the X word", "M92 Y80 X80*71\n", ("M92", 'Y')),
        (
            "checksum after a blank",
            "N5 M203 X6000 Y6000 *12\n",
            ("M203", 'X'),
        ),
        (
            "checksum before a comment",
            "M92 X80 Y80*71 ; c\n",
            ("M92", 'Y'),
        ),
        (
            "repeated code, first",
            "M92 X80 Y80\nM92 X90\n",
            ("M92", 'X'),
        ),
        ("repeated code, y", "M92 X80 Y80\nM92 X90\n", ("M92", 'Y')),
        (
            "repeated code, second",
            "M92 X80 Y80\nM92 X90\n",
            ("M92", 'X'),
        ),
        (
            "repeated code in a comment-free far line",
            "M203 X1\nG90\nG91\nM203 Y2\n",
            ("M203", 'X'),
        ),
        (
            "expression",
            "M203 X{move.axes[0].max} Y6000\n",
            ("M203", 'X'),
        ),
        (
            "expression with blanks",
            "M203 X{1 + 2} Y6000\n",
            ("M203", 'X'),
        ),
        ("quoted string", "M92 X\"80\"\n", ("M92", 'X')),
        ("colon list", "M92 X80:80\n", ("M92", 'X')),
        ("unit glued", "M92 X80mm\n", ("M92", 'X')),
        ("not a number", "M92 Xabc\n", ("M92", 'X')),
        (
            "if block",
            "if exists(sys/x.g)\n  M203 X6000\n",
            ("M203", 'X'),
        ),
        (
            "else block",
            "if false\n  G90\nelse\n  M203 X6000\n",
            ("M203", 'X'),
        ),
        (
            "elif block",
            "if false\n  G90\nelif true\n\tM203 X6000\n",
            ("M203", 'X'),
        ),
        (
            "while block with tabs",
            "while iterations < 3\n\tM203 X6000\n",
            ("M203", 'X'),
        ),
        ("block with crlf", "if true\r\n  M92 X80\r\n", ("M92", 'X')),
        (
            "deeper block",
            "if true\n  if true\n    M92 X80\n",
            ("M92", 'X'),
        ),
        (
            "block after a comment line and a blank line",
            "if true\n  ; c\n\n  M92 X80\n",
            ("M92", 'X'),
        ),
        (
            "nested: the while body after an inner if closed",
            "while true\n  if x\n    G90\n  M203 X6000\n",
            ("M203", 'X'),
        ),
        (
            "an if with an upper-case word",
            "IF true\n  M92 X80\n",
            ("M92", 'X'),
        ),
    ];
    let mut written: Vec<String> = Vec::new();
    for (name, text, (code, letter)) in held {
        let key = dk(code, letter);
        let got = change(DUET, text, &[w(key.clone(), "123")]);
        if got.is_ok() {
            written.push(format!("{name}: {code}.{letter} was written: {got:?}"));
        }
    }
    assert!(written.is_empty(), "{written:#?}");
    // Lines outside the block stay writable (the block ends at the lower indent).
    let text = "if true\n  M92 X80\nM203 X6000\n";
    assert_eq!(
        change(DUET, text, &[w(dk("M203", 'X'), "123")]).unwrap(),
        "if true\n  M92 X80\nM203 X123\n"
    );
    // A held line next to a free one: the free one writes and the held one's bytes stay.
    let text = "N1 M92 X80*30\nM203 X6000 Y6000\n";
    assert_eq!(
        change(DUET, text, &[w(dk("M203", 'Y'), "5000")]).unwrap(),
        "N1 M92 X80*30\nM203 X6000 Y5000\n"
    );
}

/// FINDING (if it fails): a parameter twice on one line (`M92 X80 X90`) is not held; a write
/// changes the first and the second stays, which the firmware may read as the value that runs.
#[test]
fn s10c_c01_a_parameter_twice_on_one_line_is_read_only() {
    let text = "M92 X80 Y80 X90\n";
    let got = change(DUET, text, &[w(dk("M92", 'X'), "85")]);
    assert!(
        got.is_err(),
        "X was written although it stands twice: {got:?}"
    );
}

#[test]
fn s10c_c01_other_parameters_of_a_line_with_an_expression_or_list_are_judged_per_parameter() {
    let text = "M92 X{a b} Y80 Z400 E420:420\n";
    let table = rows_for(DUET, text);
    // the expression and the list are read-only rows
    assert!(change(DUET, text, &[w(dk("M92", 'X'), "81")]).is_err());
    assert!(change(DUET, text, &[w(dk("M92", 'E'), "81")]).is_err());
    // Y is a plain number: written, or refused as a whole line; if it writes, only Y changes.
    assert_eq!(table.get(&dk("M92", 'Y')).map(|t| t.as_str()), Some("80"));
    if let Ok(new) = change(DUET, text, &[w(dk("M92", 'Y'), "81")]) {
        assert_eq!(new, "M92 X{a b} Y81 Z400 E420:420\n");
    }
}

#[test]
fn s10c_c01_hostile_texts_never_panic_and_stay_byte_identical_on_a_no_change() {
    let texts = [
        "".to_owned(),
        "\n\n\n".to_owned(),
        "M92".to_owned(),
        "M92 X".to_owned(),
        "M92 X ".to_owned(),
        "M92 X{".to_owned(),
        "M92 X}".to_owned(),
        "M92 X\"".to_owned(),
        "M92 X\"80".to_owned(),
        "M92 X80 ; \"".to_owned(),
        "M92 X80 (".to_owned(),
        "M92 (X80)".to_owned(),
        "(M92 X80)".to_owned(),
        "M92 X80 Y\u{fc}".to_owned(),
        "N M92 X80".to_owned(),
        "N10".to_owned(),
        "N10 N11 M92 X80".to_owned(),
        "M208 S".to_owned(),
        "M208 Sx X1".to_owned(),
        "M208 S1 S0 X1".to_owned(),
        "M208 S99999999999999999999 X1".to_owned(),
        "m208 s1 x5".to_owned(),
        "*".to_owned(),
        "M92 X80*".to_owned(),
        "M92 X80 *71".to_owned(),
        "\u{feff}".to_owned(),
        "M92 X80\u{0}Y1".to_owned(),
        format!("M92 X{}", "9".repeat(100_000)),
        format!("M92 X80 {}", "Y1 ".repeat(50_000)),
        "if\n".to_owned(),
        "while\n  M92 X80\n".to_owned(),
        "\t\t\n\t M92 X1\n".to_owned(),
    ];
    for text in &texts {
        let table = rows_for(DUET, text);
        let rows: Vec<SettingWrite> = table
            .iter()
            .filter_map(|(k, t)| WriteValue::new(t.as_str()).ok().map(|v| (k.clone(), v)))
            .map(|(key, value)| SettingWrite {
                key,
                value,
                base: None,
            })
            .collect();
        if let Ok(same) = apply_for(DUET, text, &rows) {
            assert_eq!(&same, text);
        }
        for row in &rows {
            // Whatever a row does, one write never changes bytes outside one value.
            if let Ok(new) = change(DUET, text, &[w(row.key.clone(), "5")]) {
                let (a, b) = (text.as_bytes(), new.as_bytes());
                let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
                let suf = a[pre..]
                    .iter()
                    .rev()
                    .zip(b[pre..].iter().rev())
                    .take_while(|(x, y)| x == y)
                    .count();
                let old_mid = &text[pre..text.len() - suf.min(text.len() - pre)];
                assert!(
                    old_mid.len() <= 20 || text.len() > 1000,
                    "{:?} changed {old_mid:?}",
                    text.chars().take(60).collect::<String>()
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Duet: generated texts. The generator knows each line's value position and whether the line is
// held (repeated code, checksum, inside a block).
// ---------------------------------------------------------------------------------------------

struct DuLine {
    /// The line without its end: prefix, then the value, then suffix.
    pre: String,
    value: Option<String>,
    post: String,
    key: Option<SettingKey>,
    writable: bool,
}

fn duet_generate(rng: &mut Rng) -> (String, Vec<DuLine>, &'static str, bool) {
    let eol = rng.pick(&["\n", "\r\n"]);
    let mut lines: Vec<DuLine> = Vec::new();
    let codes: [(&str, &str, &[char]); 5] = [
        ("M92", "M92", &['X', 'Y', 'Z', 'E']),
        ("M203", "M203", &['X', 'Y', 'Z']),
        ("M201", "M201", &['X', 'Y', 'Z']),
        ("M566", "M566", &['X', 'Y', 'Z']),
        ("M208", "M208", &['X', 'Y', 'Z']),
    ];
    let mut used: Vec<String> = Vec::new();
    let mut in_block = false;
    for _ in 0..(3 + rng.below(25)) {
        match rng.below(10) {
            0 => lines.push(lit("")),
            1 => lines.push(lit("; M92 X999 comment")),
            2..=4 => {
                // a line at indent 0 ends a block
                in_block = false;
                lines.push(lit(match rng.below(3) {
                    0 => "G21",
                    1 => "M550 P\"a;b\" ; name",
                    _ => "M98 P\"macros/x.g\"",
                }));
            }
            5 if rng.below(4) == 0 => {
                lines.push(lit(rng.pick(&[
                    "if true",
                    "while iterations < 2",
                    "if exists(a.g)",
                ])));
                in_block = true;
            }
            _ => {
                let (name, _, letters) = codes[rng.below(codes.len())];
                let s1 = name == "M208" && rng.below(2) == 0;
                let code_key = if s1 {
                    "M208S1".to_owned()
                } else {
                    name.to_owned()
                };
                let dup = used.contains(&code_key);
                used.push(code_key.clone());
                let lower = rng.below(5) == 0;
                let letter = letters[rng.below(letters.len())];
                let checksum = rng.below(8) == 0;
                let indent = if in_block { "  " } else { rng.pick(&["", ""]) };
                let mut pre = format!(
                    "{indent}{}{}{} ",
                    rng.pick(&["", "", "N12 "]),
                    if lower {
                        name.to_ascii_lowercase()
                    } else {
                        name.to_owned()
                    },
                    rng.pick(&["", ""])
                );
                // other letters before
                for l in letters {
                    if *l != letter && rng.below(2) == 0 && *l != 'E' {
                        pre.push_str(&format!("{}{} ", l, 1 + rng.below(900)));
                    }
                }
                pre.push(if lower {
                    letter.to_ascii_lowercase()
                } else {
                    letter
                });
                let value = format!("{}", 1 + rng.below(9000));
                let mut post = String::new();
                if s1 {
                    post.push_str(" S1");
                }
                if checksum || rng.below(3) == 0 {
                    post.push_str(" E420:420");
                }
                if checksum {
                    post.push_str("*71");
                }
                post.push_str(rng.pick(&["", "", " ; c", ";c", "\t; c*5"]));
                let mapped_letter = letter != 'E';
                lines.push(DuLine {
                    pre,
                    value: Some(value),
                    post,
                    key: Some(SettingKey::of_duet(&code_key, letter)),
                    writable: mapped_letter && !dup && !checksum && !in_block,
                });
            }
        }
    }
    // a repeated code makes the earlier line unwritable too
    let keys: Vec<String> = lines
        .iter()
        .filter_map(|l| {
            l.key
                .as_ref()
                .map(|k| k.as_str().rsplit_once('.').unwrap().0.to_owned())
        })
        .collect();
    for l in &mut lines {
        if let Some(k) = &l.key {
            let code = k.as_str().rsplit_once('.').unwrap().0;
            if keys.iter().filter(|c| *c == code).count() > 1 {
                l.writable = false;
            }
        }
    }
    let final_newline = rng.below(3) != 0;
    let text = render(&lines, eol, None, final_newline);
    (text, lines, eol, final_newline)
}

fn lit(s: &str) -> DuLine {
    DuLine {
        pre: s.to_owned(),
        value: None,
        post: String::new(),
        key: None,
        writable: false,
    }
}

fn render(
    lines: &[DuLine],
    eol: &str,
    replace: Option<(usize, &str)>,
    final_newline: bool,
) -> String {
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        out.push_str(&l.pre);
        if let Some(v) = &l.value {
            match replace {
                Some((at, new)) if at == i => out.push_str(new),
                _ => out.push_str(v),
            }
        }
        out.push_str(&l.post);
        if i + 1 < lines.len() || final_newline {
            out.push_str(eol);
        }
    }
    out
}

#[test]
fn s10c_c01_generated_texts_read_no_change_identical_one_change_everything_else_identical() {
    let mut rng = Rng(0x5eed_0c10_0002);
    let (mut writes, mut refusals) = (0, 0);
    for case in 0..500 {
        let (text, lines, eol, final_newline) = duet_generate(&mut rng);
        for (i, l) in lines.iter().enumerate() {
            let (Some(key), Some(value)) = (&l.key, &l.value) else {
                continue;
            };
            if l.writable {
                assert_eq!(
                    value_of(DUET, &text, key).as_deref(),
                    Some(value.as_str()),
                    "case {case}: read {key}\n{text:?}"
                );
                assert_eq!(
                    change(DUET, &text, &[w(key.clone(), value)]).as_deref(),
                    Ok(text.as_str()),
                    "case {case}: no change {key}"
                );
                let new = "7.5";
                let expected = render(&lines, eol, Some((i, new)), final_newline);
                assert_eq!(
                    change(DUET, &text, &[w(key.clone(), new)]).as_deref(),
                    Ok(expected.as_str()),
                    "case {case}: change {key}\n{text:?}"
                );
                writes += 1;
            } else if !key.as_str().contains(".E") {
                let got = change(DUET, &text, &[w(key.clone(), "7.5")]);
                assert!(
                    got.is_err(),
                    "case {case}: {key} is held but was written\n{text:?}\n{got:?}"
                );
                refusals += 1;
            }
        }
    }
    assert!(writes > 300 && refusals > 100, "{writes} {refusals}");
}

// ---------------------------------------------------------------------------------------------
// Facts (S10b-C5 / S10c-C6, the table half): one entry per fact and kind, never empty.
// ---------------------------------------------------------------------------------------------

#[test]
fn s10b_c05_s10c_c06_every_fact_has_a_cell_for_smoothie_and_duet_and_none_is_blank() {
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
    let mut reported: BTreeMap<&str, usize> = BTreeMap::new();
    for fact in all {
        for (name, column) in [
            ("smoothie", FactColumn::Smoothie),
            ("duet", FactColumn::Duet),
        ] {
            match report_of(column, fact) {
                Report::Reported(field) => {
                    assert!(!field.trim().is_empty(), "{name} {fact:?}");
                    *reported.entry(name).or_default() += 1;
                }
                Report::NotReported => {}
            }
        }
    }
    // What neither firmware can know stays "Not reported", as the spec's table says.
    for column in [FactColumn::Smoothie, FactColumn::Duet] {
        assert_eq!(report_of(column, Fact::Brake), Report::NotReported);
        assert_eq!(
            report_of(column, Fact::MotorsEnergised),
            Report::NotReported
        );
    }
    // Smoothieware's `M119` carries the probe state.
    assert!(
        matches!(report_of(FactColumn::Smoothie, Fact::ProbePin), Report::Reported(f) if f.contains("M119"))
    );
    assert!(reported.get("duet").copied().unwrap_or(0) >= 4);
}

#[test]
fn s10c_c06_second_position_is_not_a_duet_row_and_the_catalogue_has_no_point_keys() {
    // The Duet catalogue maps steps, speeds, accelerations, jerk and limits only: no G30 / G28.
    for (code, _, _) in curvyo_connector_core::DUET_CATALOGUE {
        assert!(
            ["M92", "M203", "M201", "M566", "M208", "M208S1"].contains(code),
            "{code}"
        );
    }
    assert!(
        SettingKey::from_str("duet:G30.X").is_err() || file_entry_of(&dk("G30", 'X')).is_none()
    );
    assert!(rows_for(DUET, "G30 X1 Y2\nG28 X0\n").is_empty());
}

/// FINDING (if it fails): a checksum glued to the `S` word (`M208 X5 S1*71`, where a checksum
/// always follows the last word) makes the whole line vanish from the model, so the earlier
/// `M208 ... S1` line is not seen as repeated and a write to it is silently overridden.
#[test]
fn s10c_c01_a_checksum_on_the_s_word_does_not_hide_a_repeated_m208() {
    let text = "M208 X0 Y0 Z0 S1\nM208 X5 Y5 S1*71\n";
    let got = change(DUET, text, &[w(dk("M208S1", 'X'), "7")]);
    assert!(
        got.is_err(),
        "M208 S1 stands on two lines, the later one wins on the machine: {got:?}"
    );
}
