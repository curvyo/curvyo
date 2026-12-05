//! Properties of the content builders and readers (`specs/0170-qr-studio` task 1.5, 1.6):
//! determinism, percent-encoding that inverts, and `read_exact(build(x))` giving the bytes again.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{
    Content, ContentType, build, host_to_ascii, percent_decode, percent_encode, read_exact,
};
use proptest::prelude::*;

fn assert_round_trip(content: &Content) -> Result<(), TestCaseError> {
    let Ok(payload) = build(content) else {
        return Ok(());
    };
    prop_assert_eq!(&build(content).unwrap(), &payload, "determinism");
    let again = read_exact(content.content_type(), &payload.text);
    prop_assert!(again.is_some(), "{:?} does not read back", payload.text);
    prop_assert_eq!(build(&again.unwrap()).unwrap().text, payload.text);
    Ok(())
}

proptest! {
    #[test]
    fn percent_encoding_inverts(text in "\\PC{0,40}") {
        prop_assert_eq!(percent_decode(&percent_encode(&text, "")), text);
    }

    #[test]
    fn percent_encoding_of_a_kept_set_inverts_too(text in "[ -~\u{e4}\u{1f44b}]{0,40}") {
        prop_assert_eq!(percent_decode(&percent_encode(&text, "@:/?")), text);
    }

    #[test]
    fn a_text_reads_back(text in "[^\\r]{1,40}") {
        assert_round_trip(&Content::Text { text })?;
    }

    #[test]
    fn a_url_reads_back_and_has_no_space_or_non_ascii_in_its_path(
        host in "[a-z]{1,8}(\\.[a-z]{2,3}){1,2}",
        path in "(/[a-zA-Z0-9%_~. \u{fc}\u{4f60}]{0,8}){0,3}",
        query in "(\\?[a-z]{1,4}=[a-z0-9 \u{e4}]{0,4})?",
    ) {
        let content = Content::Url { address: format!("https://{host}{path}{query}") };
        assert_round_trip(&content)?;
        let payload = build(&content).unwrap().text;
        prop_assert!(payload.is_ascii() && !payload.contains(' '), "{payload}");
    }

    #[test]
    fn a_phone_number_reads_back(number in "\\+?[0-9 ()./-]{0,10}[0-9][0-9 ()./-]{0,4}") {
        assert_round_trip(&Content::Phone { number })?;
    }

    #[test]
    fn an_email_reads_back(
        to in "[a-z]{1,6}@[a-z]{1,6}\\.[a-z]{2,3}",
        cc in "([a-z]{1,6}@[a-z]{1,6}\\.[a-z]{2,3})?",
        subject in "\\PC{0,20}",
        body in "[\\PC\n\r]{0,30}",
    ) {
        assert_round_trip(&Content::Email { to, cc, bcc: String::new(), subject, body })?;
    }

    #[test]
    fn an_sms_reads_back(
        number in "\\+?[0-9]{3,12}",
        message in "[\\PC\n]{0,40}",
    ) {
        assert_round_trip(&Content::Sms { number, message })?;
    }

    #[test]
    fn a_host_in_punycode_is_ascii(label in "\\PC{1,12}") {
        if !label.contains('.')
            && let Some(ascii) = host_to_ascii(&label) {
                prop_assert!(ascii.is_ascii());
            }
    }
}

#[test]
fn every_type_is_listed() {
    assert_eq!(ContentType::ALL.len(), 17);
    for ty in ContentType::ALL {
        assert_eq!(ContentType::from_id(ty.id()), Some(ty));
    }
    assert_eq!(ContentType::from_id("nonsense"), None);
}
