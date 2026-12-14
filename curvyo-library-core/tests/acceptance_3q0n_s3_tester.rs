#![allow(clippy::assert_is_empty, clippy::unwrap_used, missing_docs)]
//! Acceptance tests of spec `3q0n` slice 3 (program lines) for `curvyo-library-core`: the flags of
//! S3-C2 (warn, never refuse), the `{name}` filling of S3-C6, the limits of ADR hg07 decision 1
//! (50 lines of 255 characters) and the typed-field rules (line endings, trailing blank lines).
//! Written from the specification and the ADR before the implementation's tests were read
//! (playbook: tester).

use curvyo_library_core::{
    Cut, LINE_LENGTH, LineFlag, MAX_CHARS, MAX_LINES, ProgramLines, field_flags, fill, flags,
    limited, lines_of, text_of,
};

const CNC: &[&str] = &["tool", "rpm"];
const LASER: &[&str] = &["s_max"];

fn has(line: &str, names: &[&str], want: &LineFlag) -> bool {
    flags(line, LINE_LENGTH, names).contains(want)
}

#[test]
fn s3_c2_a_clean_line_has_no_flag() {
    for line in [
        "",
        "G54",
        "M8",
        "G0 Z{tool}",
        "(setup) M3 S{rpm}",
        "; G91 in a comment",
        "G91.1",
    ] {
        let names = if line.contains("rpm") || line.contains("tool") {
            CNC
        } else {
            LASER
        };
        assert_eq!(flags(line, LINE_LENGTH, names), vec![], "{line:?}");
    }
}

#[test]
fn s3_c2_not_printable_ascii_is_flagged_in_every_spelling() {
    for line in [
        "G1 X1 ; \u{e9}",
        "\u{20ac}",
        "G54\t",
        "G54\r",
        "G54\n",
        "\u{18}",
        "\u{7f}",
        "G54\u{0}",
    ] {
        assert!(
            has(line, CNC, &LineFlag::NotAscii),
            "{line:?} must carry NotAscii"
        );
    }
}

#[test]
fn s3_c2_too_long_is_against_the_dialect_length_not_a_fixed_number() {
    let l79 = "G".repeat(79);
    let l80 = "G".repeat(80);
    assert!(!has(&l79, CNC, &LineFlag::TooLong { max: 79 }));
    assert!(has(&l80, CNC, &LineFlag::TooLong { max: 79 }));
    // a dialect with another length
    assert!(
        flags(&l80, 100, CNC)
            .iter()
            .all(|f| !matches!(f, LineFlag::TooLong { .. }))
    );
    assert!(flags(&l80, 50, CNC).contains(&LineFlag::TooLong { max: 50 }));
    // length is counted in characters, not bytes (the \u{e9} is two bytes, one character)
    let multi = "\u{e9}".repeat(79);
    let f = flags(&multi, LINE_LENGTH, CNC);
    assert!(!f.contains(&LineFlag::TooLong { max: 79 }), "{f:?}");
    assert!(f.contains(&LineFlag::NotAscii));
}

#[test]
fn s3_c2_unknown_names_are_flagged_once_per_name_and_known_names_are_not() {
    assert!(has("M3 S{foo}", CNC, &LineFlag::UnknownName("foo".into())));
    assert!(
        has("{s_max}", CNC, &LineFlag::UnknownName("s_max".into())),
        "laser name on a CNC line"
    );
    assert!(
        has("{tool}", LASER, &LineFlag::UnknownName("tool".into())),
        "CNC name on a laser line"
    );
    assert!(
        has("{TOOL}", CNC, &LineFlag::UnknownName("TOOL".into())),
        "names are case sensitive"
    );
    assert!(has(
        "{ tool }",
        CNC,
        &LineFlag::UnknownName(" tool ".into())
    ));
    assert!(has("{}", CNC, &LineFlag::UnknownName(String::new())));
    let f = flags("{x} {x} {tool} {y}", LINE_LENGTH, CNC);
    assert_eq!(
        f,
        vec![
            LineFlag::UnknownName("x".into()),
            LineFlag::UnknownName("y".into())
        ]
    );
    // an unclosed brace names nothing
    assert_eq!(flags("{tool", LINE_LENGTH, CNC), vec![]);
    assert_eq!(flags("tool}", LINE_LENGTH, CNC), vec![]);
}

#[test]
fn s3_c2_each_modal_change_is_flagged() {
    for word in ["G20", "G91", "G18", "G19", "G93"] {
        for line in [
            word.to_owned(),
            word.to_lowercase(),
            format!("{word} X1"),
            format!("G0 {word}"),
            format!("N10 {word}"),
            format!("{word} ; hi"),
        ] {
            assert!(
                flags(&line, LINE_LENGTH, CNC)
                    .iter()
                    .any(|f| matches!(f, LineFlag::ModalChange(w) if *w == word)),
                "{line:?} must flag {word}"
            );
        }
    }
}

#[test]
fn s3_c2_other_g_words_and_comments_are_not_modal_changes() {
    for line in [
        "G90",
        "G21",
        "G17",
        "G94",
        "G54",
        "G91.1",
        "G200",
        "G1910",
        "G0",
        "(G91)",
        "; G20",
        "(a) ; G91",
        "MG91",
    ] {
        assert!(
            !flags(line, LINE_LENGTH, CNC)
                .iter()
                .any(|f| matches!(f, LineFlag::ModalChange(_))),
            "{line:?} must not flag a modal change"
        );
    }
}

/// GRBL and `LinuxCNC` read a line without spaces (`G0G91`, `N10G91`) and `G 91` the same as
/// `G91`; a comment in parentheses ends at its `)`, the word after it still runs.
#[test]
fn s3_c2_modal_words_that_the_controller_still_reads_are_flagged() {
    let missed: Vec<&str> = [
        "G0G91",
        "N10G91",
        "G1X1G20",
        "G 91",
        "(setup) G91",
        "(a)(b)G20 X1",
        "G0 (x) G91",
    ]
    .into_iter()
    .filter(|line| {
        !flags(line, LINE_LENGTH, CNC)
            .iter()
            .any(|f| matches!(f, LineFlag::ModalChange(_)))
    })
    .collect();
    assert!(
        missed.is_empty(),
        "these run a modal change on the controller but carry no flag: {missed:?}"
    );
}

#[test]
fn s3_c2_a_line_may_carry_several_flags_and_field_flags_number_the_rows_from_1() {
    let lines = vec![
        "G54".to_owned(),
        "G91 {nope} \u{e9}".to_owned(),
        String::new(),
        "G20".to_owned(),
    ];
    let f = flags(&lines[1], LINE_LENGTH, CNC);
    assert!(f.contains(&LineFlag::NotAscii));
    assert!(f.contains(&LineFlag::UnknownName("nope".into())));
    assert!(f.contains(&LineFlag::ModalChange("G91")));
    let words = field_flags(&lines, LINE_LENGTH, CNC);
    assert_eq!(words.len(), 4);
    assert!(
        words[..3].iter().all(|w| w.starts_with("Line 2")),
        "{words:?}"
    );
    assert!(words[3].starts_with("Line 4"), "{words:?}");
    for f in f {
        assert_ne!(f.words(2), "");
    }
}

#[test]
fn s3_c2_flags_never_refuse_lines_of_text_can_hold_everything_typed() {
    // `lines_of` never drops a flagged line
    let text = "G91\n\u{e9}\n{nope}\nG0 X1";
    let (lines, cut) = lines_of(text);
    assert_eq!(lines, ["G91", "\u{e9}", "{nope}", "G0 X1"]);
    assert_eq!(cut, None);
    assert_eq!(text_of(&lines), text);
    // a `$` setting line and the real-time characters are only text here; the connector decides
    for line in ["$110=9999", "!", "~", "?", "$X", "$RST=*", "$N0=G91"] {
        let (l, cut) = lines_of(line);
        assert_eq!(l, [line]);
        assert_eq!(cut, None);
    }
}

#[test]
fn s3_c6_fill_replaces_only_the_listed_names_and_every_occurrence() {
    let v = [("tool", "3".to_owned()), ("rpm", "12000".to_owned())];
    assert_eq!(
        fill("T{tool} M6 S{rpm} ({tool}/{rpm})", &v),
        "T3 M6 S12000 (3/12000)"
    );
    assert_eq!(fill("G54", &v), "G54");
    assert_eq!(fill("", &v), "");
    // unknown names, other cases, spaces and unclosed braces stay as typed
    for line in [
        "{foo}", "{TOOL}", "{ tool }", "{tool", "tool}", "{{foo}}", "{}", "$tool", "%tool%",
    ] {
        let out = fill(line, &v);
        assert_eq!(out, line, "{line:?} is no variable");
    }
    // a name inside braces inside braces is the listed name
    assert_eq!(fill("{{tool}}", &v), "{3}");
    // no template language: no expressions, no arithmetic
    assert_eq!(fill("{tool+1}", &v), "{tool+1}");
    assert_eq!(fill("{tool:03}", &v), "{tool:03}");
}

#[test]
fn hg07_limits_are_50_lines_of_255_characters() {
    assert_eq!(MAX_LINES, 50);
    assert_eq!(MAX_CHARS, 255);
    let fifty = vec!["G54"; 50].join("\n");
    let (l, cut) = lines_of(&fifty);
    assert_eq!((l.len(), cut), (50, None));
    let fifty_one = vec!["G54"; 51].join("\n");
    let (l, cut) = lines_of(&fifty_one);
    assert_eq!((l.len(), cut), (50, Some(Cut::Lines)));
    let exact = "G".repeat(255);
    let (l, cut) = lines_of(&exact);
    assert_eq!((l[0].chars().count(), cut), (255, None));
    let long = "G".repeat(256);
    let (l, cut) = lines_of(&long);
    assert_eq!((l[0].chars().count(), cut), (255, Some(Cut::Chars)));
    // 255 multi-byte characters are within the limit (characters, not bytes)
    let wide = "\u{e9}".repeat(255);
    let (l, cut) = lines_of(&wide);
    assert_eq!((l[0].chars().count(), cut), (255, None));
    // both limits hit at once
    let both = format!("{}\n{}", "x".repeat(300), vec!["a"; 60].join("\n"));
    let (l, cut) = lines_of(&both);
    assert_eq!(l.len(), 50);
    assert_eq!(l[0].chars().count(), 255);
    assert!(cut.is_some());
    // the notice of the cut is a sentence
    assert!(!Cut::Lines.words().is_empty() && !Cut::Chars.words().is_empty());
    // a stored list is read within the limits too
    let stored: Vec<String> = (0..80).map(|_| "y".repeat(400)).collect();
    let held = limited(stored);
    assert_eq!(held.len(), 50);
    assert!(held.iter().all(|l| l.chars().count() == 255));
    // inside the limits `limited` changes nothing
    let ok = vec!["G54".to_owned(), String::new(), "M8".to_owned()];
    assert_eq!(limited(ok.clone()), ok);
}

#[test]
fn hg07_line_endings_and_trailing_blank_lines() {
    assert_eq!(lines_of("a\r\nb\r\nc").0, ["a", "b", "c"], "CRLF");
    assert_eq!(lines_of("a\nb\n").0, ["a", "b"], "one trailing break");
    assert_eq!(
        lines_of("a\nb\n\n\n").0,
        ["a", "b"],
        "several trailing blank lines"
    );
    assert_eq!(lines_of("a\r\n\r\n").0, ["a"]);
    assert_eq!(lines_of("").0, Vec::<String>::new());
    assert_eq!(lines_of("\n\n").0, Vec::<String>::new());
    // blank lines inside and in front are the maker's and are kept
    assert_eq!(lines_of("a\n\nb").0, ["a", "", "b"]);
    assert_eq!(lines_of("\na").0, ["", "a"]);
    // trailing blanks inside a line are as typed
    assert_eq!(lines_of("G54  \nM8\t").0, ["G54  ", "M8\t"]);
    // a lone CR is not a line break: the line keeps it and is flagged
    let (l, _) = lines_of("a\rb");
    assert_eq!(l, ["a\rb"]);
    assert!(flags(&l[0], LINE_LENGTH, CNC).contains(&LineFlag::NotAscii));
    // blank lines past the limit do not count as lines of the field
    let many = format!("a{}", "\n".repeat(100));
    let (l, cut) = lines_of(&many);
    assert_eq!((l.len(), cut), (1, None));
    // text_of and lines_of round trip
    for text in ["", "a", "a\nb", "a\n\nb", "\na"] {
        assert_eq!(text_of(&lines_of(text).0), text, "{text:?}");
    }
}

#[test]
fn s3_c4_empty_program_lines_are_empty() {
    let p = ProgramLines::default();
    assert!(p.is_empty());
    assert!(
        !ProgramLines {
            header: vec![String::new()],
            footer: vec![]
        }
        .is_empty(),
        "a held blank line is a line"
    );
    assert!(
        !ProgramLines {
            header: vec![],
            footer: vec!["M8".into()]
        }
        .is_empty()
    );
}
