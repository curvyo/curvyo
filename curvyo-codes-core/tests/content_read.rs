//! Criteria 7 and 8 of `specs/0170-qr-studio`: the readers. `read` is lenient (a type pick, the
//! scanner line), `read_exact` returns fields only when building them gives the same bytes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{Content, ContentType, build, read, read_exact};

use super::content_goldens::vectors;

#[test]
fn every_valid_payload_reads_back_exactly_in_its_own_type() {
    for vector in vectors("valid") {
        let payload = build(&vector.content).unwrap().text;
        // The JSON reader only reads text that parses: a type pick must not fill the form with a
        // URL, so the vectors that are no JSON (a warning, or Validate off) stay Raw text.
        if vector.ty == ContentType::Json
            && curvyo_codes_core::content::json_error(&payload).is_some()
        {
            assert_eq!(read_exact(vector.ty, &payload), None);
            continue;
        }
        let found = read_exact(vector.ty, &payload)
            .unwrap_or_else(|| panic!("{}/{} does not read back", vector.ty.id(), vector.name));
        assert_eq!(
            build(&found).unwrap().text,
            payload,
            "{}/{}",
            vector.ty.id(),
            vector.name
        );
    }
}

#[test]
fn the_lenient_reader_fills_a_form_from_a_payload_of_the_type() {
    assert_eq!(
        read(ContentType::Url, "https://example.com/x"),
        Some(Content::Url {
            address: "https://example.com/x".into()
        })
    );
    assert_eq!(
        read(ContentType::Phone, "tel:+49%2030%201"),
        Some(Content::Phone {
            number: "+49 30 1".into()
        })
    );
    assert_eq!(
        read(ContentType::Phone, "030 123-456"),
        Some(Content::Phone {
            number: "030 123-456".into()
        }),
        "a plain number reads as a phone number"
    );
    assert_eq!(
        read(
            ContentType::Email,
            "mailto:a@b.de,c@d.de?CC=e@f.de&subject=Hi%20there&body=x%0D%0Ay"
        ),
        Some(Content::Email {
            to: "a@b.de,c@d.de".into(),
            cc: "e@f.de".into(),
            bcc: String::new(),
            subject: "Hi there".into(),
            body: "x\ny".into()
        })
    );
    assert_eq!(
        read(ContentType::Sms, "sms:+49123?body=Hi%20%C3%BC"),
        Some(Content::Sms {
            number: "+49123".into(),
            message: "Hi \u{fc}".into()
        })
    );
    assert_eq!(
        read(ContentType::Text, "anything\r\nat all"),
        Some(Content::Text {
            text: "anything\r\nat all".into()
        })
    );
}

#[test]
fn a_payload_of_another_type_reads_as_nothing() {
    assert_eq!(read(ContentType::Url, "hello world"), None);
    assert_eq!(
        read(ContentType::Url, "https://a b"),
        None,
        "no space in a link"
    );
    assert_eq!(read(ContentType::Phone, "hello"), None);
    assert_eq!(read(ContentType::Phone, "mailto:a@b.de"), None);
    assert_eq!(read(ContentType::Email, "https://example.com"), None);
    assert_eq!(read(ContentType::Sms, "tel:+49123"), None);
}

#[test]
fn a_payload_the_type_would_write_differently_is_not_read_exactly() {
    for (ty, payload) in [
        (ContentType::Url, "https://example.com/a b"),
        (ContentType::Url, "HTTPS://example.com"),
        (ContentType::Url, "  https://example.com"),
        (ContentType::Email, "mailto:a@b.de?x-custom=1"),
        (ContentType::Email, "mailto:a@b.de?body=a%0Ab"),
        (ContentType::Phone, "tel:+49 30"),
        (ContentType::Sms, "sms:+49123?body=a%0D%0Ab"),
        (ContentType::Text, "a\r\nb"),
        (ContentType::Text, ""),
    ] {
        assert_eq!(read_exact(ty, payload), None, "{payload:?}");
    }
}

#[test]
fn the_url_suggestion_rule_is_whether_the_url_type_writes_the_same_bytes() {
    assert!(read_exact(ContentType::Url, "https://example.com").is_some());
    let reads = read(ContentType::Url, "https://example.com/\u{fc}").unwrap();
    assert!(build(&reads).is_ok());
    assert!(
        read_exact(ContentType::Url, "https://example.com/\u{fc}").is_none(),
        "the URL type would percent-encode the umlaut"
    );
}
