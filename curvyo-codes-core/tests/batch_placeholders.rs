//! Criterion 64 of `specs/0170-qr-studio` (ADR 0109 decision 4): the grammar as a table.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::batch::placeholders::{Lookup, PlaceholderFault, render};

fn resolve(name: &str) -> Lookup<'static> {
    match name {
        "serial" => Lookup::Value("42".into()),
        "name" => Lookup::Value("Ö {serial} }".into()),
        "date" => Lookup::DateMissing,
        _ => Lookup::Unknown,
    }
}

#[test]
fn the_grammar() {
    let cases = [
        ("", ""),
        ("no braces ä", "no braces ä"),
        ("{serial}", "42"),
        ("a{serial}b{serial}c", "a42b42c"),
        ("{{", "{"),
        ("}}", "}"),
        ("{{serial}}", "{serial}"),
        ("{{{serial}}}", "{42}"),
        ("{{{{serial}}}}", "{{serial}}"),
        ("{name}", "Ö {serial} }"),
    ];
    for (template, expected) in cases {
        assert_eq!(
            render(template, &mut resolve).unwrap(),
            expected,
            "{template}"
        );
    }
}

#[test]
fn every_fault_has_its_offset() {
    let cases = [
        ("{serial", PlaceholderFault::Unclosed, 0),
        ("ab {", PlaceholderFault::Unclosed, 3),
        ("a}", PlaceholderFault::LoneBrace, 1),
        ("{}", PlaceholderFault::Empty, 0),
        ("ö{Serial}", PlaceholderFault::Unknown, 2),
        ("{date:%d}", PlaceholderFault::Unknown, 0),
        ("{date}", PlaceholderFault::DateMissing, 0),
        ("{se\u{7}rial}", PlaceholderFault::Unknown, 0),
    ];
    for (template, fault, offset) in cases {
        let found = render(template, &mut resolve).unwrap_err();
        assert_eq!((found.fault, found.offset), (fault, offset), "{template}");
    }
}
