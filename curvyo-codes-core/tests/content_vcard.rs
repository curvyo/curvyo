//! Criteria 16 to 25 of `specs/0170-qr-studio`: the vCard of a Contact. The goldens of
//! `fixtures/content/contact/` are walked by `content_goldens.rs` and read back by `content_decoder.rs`;
//! this file adds folding at every position, the escaping, the versions, the automatic formatted name
//! and the round trip through a test-only parser that is independent of the crate's reader.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_codes_core::content::{
    Contact, Content, VcardVersion, automatic_name, build, fold, normalised_birthday, unfold,
};
use curvyo_extension_core::{Entry, ParamValue};
use proptest::prelude::*;
use support::vcard::{all, parse};

use super::content_goldens::{fields_of_file, vectors};

fn entry(kind: &str, key: &str, text: &str) -> Entry {
    Entry {
        kind: Some(kind.to_owned()),
        fields: vec![(key.to_owned(), text.to_owned())],
    }
}

fn card_of(contact: Contact) -> String {
    build(&Content::Contact(Box::new(contact))).unwrap().text
}

fn named(version: VcardVersion) -> Contact {
    Contact {
        version,
        given: "Maria".into(),
        family: "Muster".into(),
        ..Contact::empty()
    }
}

#[test]
fn folding_never_splits_a_character_and_no_physical_line_is_over_75_octets() {
    // Lines of 1, 2, 3 and 4-byte characters, at every length from 0 to 160 characters: the fold
    // lands at every possible position relative to a character boundary.
    for ch in ['a', '\u{e4}', '\u{4f60}', '\u{1f44b}'] {
        for count in 0..160 {
            let line = format!("NOTE:{}", ch.to_string().repeat(count));
            let folded = fold(&line);
            for (at, physical) in folded.split("\r\n").enumerate() {
                assert!(
                    physical.len() <= 75,
                    "{count} x {ch:?}: line {at} has {}",
                    physical.len()
                );
                if at > 0 {
                    assert!(physical.starts_with(' '));
                }
            }
            assert_eq!(
                unfold(&folded),
                line,
                "{count} x {ch:?} unfolds to the line"
            );
        }
    }
}

proptest! {
    #[test]
    fn folding_any_text_unfolds_to_it_and_respects_the_width(text in "[^\\r\\n]{0,300}") {
        let folded = fold(&text);
        for physical in folded.split("\r\n") {
            prop_assert!(physical.len() <= 75);
        }
        prop_assert_eq!(unfold(&folded), text);
    }
}

#[test]
fn text_values_are_escaped_in_every_component_and_the_separators_are_not() {
    let mut contact = named(VcardVersion::V3);
    contact.family = "Mu;ster, \\Jr".into();
    contact.organisation = "A;B".into();
    contact.department = "C,D".into();
    contact.note = "one\r\ntwo\rthree\nfour".into();
    contact.addresses = vec![Entry {
        kind: Some("work".into()),
        fields: vec![("street".into(), "Weg 1; Haus, 2".into())],
    }];
    let text = card_of(contact);
    assert!(
        text.contains("\r\nN:Mu\\;ster\\, \\\\Jr;Maria;;;\r\n"),
        "{text}"
    );
    assert!(text.contains("\r\nORG:A\\;B;C\\,D\r\n"), "{text}");
    assert!(
        text.contains("\r\nNOTE:one\\ntwo\\nthree\\nfour\r\n"),
        "{text}"
    );
    assert!(
        text.contains("ADR;TYPE=WORK:;;Weg 1\\; Haus\\, 2;;;;\r\n"),
        "{text}"
    );
}

#[test]
fn the_card_parses_back_to_the_entered_fields_in_both_versions() {
    for version in VcardVersion::ALL {
        let mut contact = named(version);
        contact.nickname = "Mia, the \"Boss\"".into();
        contact.organisation = "Curvyo; Inc".into();
        contact.note = "caf\u{e9} \u{1f44b}\nsecond; line, with \\ backslash ".repeat(4);
        contact.phones = vec![
            entry("mobile", "number", "+49 170 1"),
            entry("work", "number", "030 2"),
        ];
        contact.emails = vec![
            entry("home", "email_ignored", "x"),
            entry("work", "address", "a@b.de"),
        ];
        contact.websites = vec![entry("other", "url", "https://example.com/a,b;c")];
        let text = card_of(contact.clone());
        let card = parse(&text);
        let one = |name: &str| {
            all(&card, name)
                .into_iter()
                .map(support::vcard::Property::text)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            one("VERSION"),
            [if version == VcardVersion::V3 {
                "3.0"
            } else {
                "4.0"
            }]
        );
        assert_eq!(all(&card, "N")[0].parts(), ["Muster", "Maria", "", "", ""]);
        assert_eq!(one("FN"), ["Maria Muster"]);
        assert_eq!(one("NICKNAME"), [contact.nickname.clone()]);
        assert_eq!(all(&card, "ORG")[0].parts(), ["Curvyo; Inc"]);
        assert_eq!(one("NOTE"), [contact.note.clone()]);
        assert_eq!(one("TEL"), ["+49 170 1", "030 2"]);
        assert_eq!(
            one("EMAIL"),
            ["a@b.de"],
            "an entry with no address is left out"
        );
        assert_eq!(
            all(&card, "URL")[0].raw,
            "https://example.com/a,b;c",
            "a URI is not escaped"
        );
    }
}

#[test]
fn the_versions_differ_in_case_the_birthday_and_the_photo() {
    let mut v3 = named(VcardVersion::V3);
    v3.birthday = "1980-05-17".into();
    v3.photo = "https://example.com/p.jpg".into();
    v3.phones = vec![entry("mobile", "number", "1"), entry("fax", "number", "2")];
    let mut v4 = v3.clone();
    v4.version = VcardVersion::V4;
    let (a, b) = (card_of(v3), card_of(v4));
    assert!(a.contains("TEL;TYPE=CELL,PREF:1\r\n") && a.contains("TEL;TYPE=FAX:2\r\n"));
    assert!(b.contains("TEL;TYPE=cell;PREF=1:1\r\n") && b.contains("TEL;TYPE=fax:2\r\n"));
    assert!(a.contains("BDAY:1980-05-17\r\n") && b.contains("BDAY:19800517\r\n"));
    assert!(a.contains("PHOTO;VALUE=uri:https://example.com/p.jpg\r\n"));
    assert!(b.contains("PHOTO:https://example.com/p.jpg\r\n"));
    assert!(a.contains("\r\nN:Muster;Maria;;;\r\n") && b.contains("\r\nN:Muster;Maria;;;\r\n"));
}

#[test]
fn a_single_entry_is_not_marked_preferred() {
    let mut contact = named(VcardVersion::V3);
    contact.phones = vec![entry("work", "number", "1")];
    assert!(card_of(contact).contains("TEL;TYPE=WORK:1\r\n"));
}

#[test]
fn the_formatted_name_is_automatic_from_the_parts_then_the_organisation() {
    let mut contact = Contact::empty();
    contact.prefix = "Dr.".into();
    contact.given = "Maria".into();
    contact.additional = "Anna".into();
    contact.family = "Muster".into();
    contact.suffix = "Jr.".into();
    assert_eq!(automatic_name(&contact), "Dr. Maria Anna Muster Jr.");
    contact.formatted = "Overridden".into();
    assert!(card_of(contact.clone()).contains("\r\nFN:Overridden\r\n"));
    contact.formatted = String::new();
    assert!(card_of(contact).contains("\r\nFN:Dr. Maria Anna Muster Jr.\r\n"));
    let mut firm = Contact::empty();
    firm.organisation = "Curvyo".into();
    assert_eq!(automatic_name(&firm), "Curvyo");
}

#[test]
fn a_birthday_typed_in_the_accepted_forms_is_written_back_as_iso_text() {
    for (typed, iso) in [
        ("1980-05-17", "1980-05-17"),
        ("19800517", "1980-05-17"),
        ("17.05.1980", "1980-05-17"),
        ("7.5.1980", "1980-05-07"),
        ("--05-17", "--05-17"),
        ("--0517", "--05-17"),
        ("2024-02-29", "2024-02-29"),
        ("--02-29", "--02-29"),
    ] {
        assert_eq!(normalised_birthday(typed).as_deref(), Some(iso), "{typed}");
    }
    for typed in [
        "2023-02-29",
        "1900-02-29",
        "2021-13-01",
        "2021-00-10",
        "2021-04-31",
        "",
        "May",
        "1980-5-17",
    ] {
        assert_eq!(normalised_birthday(typed), None, "{typed}");
    }
}

#[test]
fn the_card_never_drops_a_filled_field_to_fit_and_every_physical_line_is_short() {
    let mut contact = named(VcardVersion::V4);
    contact.note = "x".repeat(900);
    contact.phones = (0..8)
        .map(|n| entry("work", "number", &format!("+49 30 {n}")))
        .collect();
    let text = card_of(contact);
    parse(&text);
    assert!(text.len() > 900);
}

/// The texts of the entries of a stored list, the empty ones left out.
fn list(fields: &std::collections::BTreeMap<String, ParamValue>, key: &str) -> Vec<Entry> {
    match fields.get(key) {
        Some(ParamValue::Entries(entries)) => entries
            .iter()
            .filter(|entry| !entry.is_empty())
            .cloned()
            .collect(),
        _ => Vec::new(),
    }
}

// One long list of property checks, one per line of the card; splitting it would hide the table.
#[allow(clippy::too_many_lines)]
#[test]
fn every_golden_card_unfolds_and_parses_with_the_independent_parser_to_the_entered_fields() {
    let mut seen = 0;
    for vector in vectors("valid")
        .into_iter()
        .filter(|v| v.ty == curvyo_codes_core::content::ContentType::Contact)
    {
        let fields = fields_of_file(&vector.path);
        let t = |key: &str| match fields.get(key) {
            Some(ParamValue::Text(text) | ParamValue::Choice(text)) => text.clone(),
            _ => String::new(),
        };
        let payload = std::fs::read_to_string(vector.path.with_extension("payload")).unwrap();
        // `parse` checks every physical line is at most 75 octets, the fold and the end of the card.
        let card = parse(&payload);
        let name = &vector.name;
        let v4 = t("contact_format") == "v4";
        let first = |property: &str| all(&card, property).first().map(|p| p.text());
        assert_eq!(
            first("VERSION").as_deref(),
            Some(if v4 { "4.0" } else { "3.0" }),
            "{name}"
        );
        let parts = [
            t("contact_family"),
            t("contact_given"),
            t("contact_additional"),
            t("contact_prefix"),
            t("contact_suffix"),
        ];
        let named = parts.iter().any(|part| !part.is_empty());
        match all(&card, "N").first() {
            Some(n) => assert_eq!(n.parts(), parts, "{name} N"),
            None => assert!(
                v4 && !named,
                "{name}: N is left out only in 4.0 without a name"
            ),
        }
        let derived = [
            t("contact_prefix"),
            t("contact_given"),
            t("contact_additional"),
            t("contact_family"),
            t("contact_suffix"),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
        let expected_fn = if !t("contact_formatted").is_empty() {
            t("contact_formatted")
        } else if derived.is_empty() {
            t("contact_organisation")
        } else {
            derived
        };
        assert_eq!(
            first("FN").as_deref(),
            Some(expected_fn.as_str()),
            "{name} FN"
        );
        assert_eq!(
            first("NICKNAME").unwrap_or_default(),
            t("contact_nickname"),
            "{name}"
        );
        assert_eq!(
            first("TITLE").unwrap_or_default(),
            t("contact_title"),
            "{name}"
        );
        assert_eq!(
            first("ROLE").unwrap_or_default(),
            t("contact_role"),
            "{name}"
        );
        assert_eq!(
            first("NOTE").unwrap_or_default(),
            t("contact_note"),
            "{name} NOTE"
        );
        let org: Vec<String> = all(&card, "ORG")
            .first()
            .map(|p| p.parts())
            .unwrap_or_default();
        let wanted_org: Vec<String> = [t("contact_organisation"), t("contact_department")]
            .into_iter()
            .take(if t("contact_department").is_empty() {
                1
            } else {
                2
            })
            .collect();
        assert_eq!(
            org,
            if wanted_org == [String::new()] {
                Vec::<String>::new()
            } else {
                wanted_org
            },
            "{name} ORG"
        );
        let texts = |property: &str| {
            all(&card, property)
                .iter()
                .map(|p| p.text())
                .collect::<Vec<_>>()
        };
        let numbers = |key: &str, field: &str| {
            list(&fields, key)
                .iter()
                .map(|e| e.text(field).trim().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            texts("TEL"),
            numbers("contact_phones", "number"),
            "{name} TEL"
        );
        assert_eq!(
            texts("EMAIL"),
            numbers("contact_emails", "address"),
            "{name} EMAIL"
        );
        assert_eq!(
            all(&card, "URL")
                .iter()
                .map(|p| p.raw.clone())
                .collect::<Vec<_>>(),
            numbers("contact_websites", "url"),
            "{name} URL"
        );
        let addresses: Vec<Vec<String>> = all(&card, "ADR").iter().map(|p| p.parts()).collect();
        let wanted: Vec<Vec<String>> = list(&fields, "contact_addresses")
            .iter()
            .map(|e| {
                [
                    "pobox", "extended", "street", "city", "region", "postal", "country",
                ]
                .iter()
                .map(|k| e.text(k).to_owned())
                .collect()
            })
            .collect();
        assert_eq!(addresses, wanted, "{name} ADR");
        let birthday = t("contact_birthday");
        let bday = first("BDAY");
        match (birthday.as_str(), bday) {
            ("", got) => assert_eq!(got, None, "{name}"),
            (typed, Some(got)) => {
                let iso = normalised_birthday(typed).unwrap();
                let expected = match (iso.strip_prefix("--"), v4) {
                    (Some(day), _) => format!("--{}", day.replace('-', "")),
                    (None, true) => iso.replace('-', ""),
                    (None, false) => iso,
                };
                assert_eq!(got, expected, "{name} BDAY");
            }
            (_, None) => panic!("{name}: no BDAY"),
        }
        assert_eq!(
            all(&card, "PHOTO")
                .first()
                .map(|p| p.raw.clone())
                .unwrap_or_default(),
            t("contact_photo"),
            "{name} PHOTO"
        );
        let social = list(&fields, "contact_social");
        assert_eq!(
            all(&card, "X-SOCIALPROFILE").len(),
            social.len(),
            "{name} social"
        );
        seen += 1;
    }
    assert!(seen >= 15, "{seen} cards");
}
