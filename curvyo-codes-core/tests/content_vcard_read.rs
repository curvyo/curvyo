//! Criterion 24 of `specs/0170-qr-studio`: the reader of a vCard text, behind a type pick, Edit raw and
//! Import into the form. It places what the form has, names every line it cannot place (property
//! names only) and gives the bytes again for what it reads exactly.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{
    Contact, Content, ContentType, VcardVersion, build, import, read_exact,
};
use curvyo_extension_core::Entry;
use std::fmt::Write;

use proptest::prelude::*;

use super::content_goldens::vectors;

fn text_of(contact: &Contact) -> String {
    build(&Content::Contact(Box::new(contact.clone())))
        .unwrap()
        .text
}

#[test]
fn every_valid_golden_card_reads_back_to_the_same_bytes() {
    let mut seen = 0;
    for vector in vectors("valid")
        .into_iter()
        .filter(|vector| vector.ty == ContentType::Contact)
    {
        let payload = std::fs::read_to_string(vector.path.with_extension("payload")).unwrap();
        let read = read_exact(ContentType::Contact, &payload);
        // A card whose email or website is no valid one still reads: the bytes are the same.
        assert!(read.is_some(), "{} does not read back exactly", vector.name);
        let found = import(&payload).unwrap();
        assert!(
            found.not_kept.is_empty(),
            "{}: {:?}",
            vector.name,
            found.not_kept
        );
        seen += 1;
    }
    assert!(seen >= 15);
}

#[test]
fn the_fields_are_placed_with_their_types_and_the_formatted_name_stays_automatic() {
    let payload = "BEGIN:VCARD\r\nVERSION:4.0\r\nN:Muster;Maria;;Dr.;\r\nFN:Dr. Maria Muster\r\n\
        TEL;TYPE=cell,voice:+49 1\r\nTEL;TYPE=work:+49 2\r\nEMAIL;TYPE=home:m@x.de\r\n\
        ADR;TYPE=work:;;Weg 1;Berlin;;10115;DE\r\nURL:https://x.de\r\nBDAY:19800517\r\n\
        X-SOCIALPROFILE;TYPE=github:https://github.com/m\r\nEND:VCARD\r\n";
    let found = import(payload).unwrap();
    let card = &found.contact;
    assert_eq!(card.version, VcardVersion::V4);
    assert_eq!(
        (
            card.family.as_str(),
            card.given.as_str(),
            card.prefix.as_str()
        ),
        ("Muster", "Maria", "Dr.")
    );
    assert_eq!(card.formatted, "", "the derived name is not a setting");
    assert_eq!(card.phones[0].kind.as_deref(), Some("mobile"));
    assert_eq!(card.phones[1].kind.as_deref(), Some("work"));
    assert_eq!(card.emails[0].kind.as_deref(), Some("home"));
    assert_eq!(card.addresses[0].text("street"), "Weg 1");
    assert_eq!(card.birthday, "1980-05-17");
    assert_eq!(card.social[0].kind.as_deref(), Some("github"));
    assert_eq!(found.not_kept.len(), 0);
    assert_eq!(
        read_exact(ContentType::Contact, payload),
        None,
        "TYPE=voice would be dropped"
    );
}

#[test]
fn a_line_that_cannot_be_placed_is_named_never_valued() {
    let payload = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Muster;;;;\r\nFN:Muster\r\nREV:20200101\r\n\
        UID:secret-1234\r\nX-ABC:hidden value\r\nPHOTO;ENCODING=b;TYPE=JPEG:AAAA\r\n\
        NOTE:one\r\nNOTE:two\r\nEND:VCARD\r\n";
    let found = import(payload).unwrap();
    assert_eq!(found.not_kept, ["REV", "UID", "X-ABC", "PHOTO", "NOTE"]);
    assert_eq!(found.contact.note, "one");
}

#[test]
fn entries_over_the_cap_are_not_kept() {
    let mut payload = String::from("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:A\r\n");
    for n in 0..10 {
        let _ = write!(payload, "TEL:{n}\r\n");
    }
    payload.push_str("END:VCARD\r\n");
    let found = import(&payload).unwrap();
    assert_eq!(found.contact.phones.len(), 8);
    assert_eq!(found.not_kept, ["TEL", "TEL"]);
}

#[test]
fn text_that_is_no_card_is_not_read_and_a_folded_card_is_unfolded() {
    assert_eq!(import("hello"), None);
    assert_eq!(import("BEGIN:VCALENDAR\r\nEND:VCALENDAR"), None);
    let folded = "BEGIN:VCARD\nVERSION:3.0\nFN:Ma\n ria\n\t Muster\nEND:VCARD\n";
    assert_eq!(import(folded).unwrap().contact.formatted, "Maria Muster");
}

#[test]
fn a_card_with_an_unescaped_comma_list_reads_but_is_not_exact() {
    // "a,b" in NICKNAME is a list to other writers; we write it escaped, so the bytes differ.
    let payload = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:A;;;;\r\nFN:A\r\nNICKNAME:a,b\r\nEND:VCARD\r\n";
    assert_eq!(import(payload).unwrap().contact.nickname, "a,b");
    assert_eq!(read_exact(ContentType::Contact, payload), None);
}

fn entry(kind: &str, key: &str, text: &str) -> Entry {
    Entry {
        kind: Some(kind.to_owned()),
        fields: vec![(key.to_owned(), text.to_owned())],
    }
}

proptest! {
    #[test]
    fn a_built_card_reads_back_exactly(
        given in "[A-Za-z\u{e4}\u{4f60} ;,\\\\]{1,12}",
        family in "[A-Za-z\u{1f44b}]{0,6}",
        note in "[A-Za-z \u{e4}\u{1f44b};,\\\\\\n]{0,150}",
        phone in "[0-9 +()-]{1,15}",
        v4 in any::<bool>(),
        two in any::<bool>(),
    ) {
        prop_assume!(!given.trim().is_empty() && !phone.trim().is_empty());
        prop_assume!(!given.contains(' ') || given.trim() == given);
        let mut card = Contact::empty();
        card.version = if v4 { VcardVersion::V4 } else { VcardVersion::V3 };
        card.given = given;
        card.family = family;
        card.note = note;
        card.phones = vec![entry("mobile", "number", phone.trim())];
        if two {
            card.phones.push(entry("work", "number", "1"));
        }
        let text = text_of(&card);
        let read = read_exact(ContentType::Contact, &text);
        prop_assert!(read.is_some(), "{text:?}");
        let Some(Content::Contact(again)) = read else { panic!() };
        prop_assert_eq!(text_of(&again), text);
    }
}
