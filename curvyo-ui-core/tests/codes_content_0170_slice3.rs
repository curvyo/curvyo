//! The shell side of the nine types of slice 3 of `specs/0170-qr-studio`: a sentence and a tier for
//! every problem, the exact sentences the criteria give, the fix "Set to M",
//! every type and mode, the sensitive rule for Payment and Crypto (criterion 11b), what a preset row
//! shows, and the Compact and provider words of the view.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{ContentType, build, fields_of};
use curvyo_document_core::{Document, NodeId, Point};
use curvyo_extension_core::{ParamValue, Warning};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::content_problems::{
    Tier, fix_for, is_sensitive, knows, sentence, tier_of, view,
};
use curvyo_ui_core::instance;
use curvyo_ui_core::preset_values::{save_params, summary_line};

const QR: &str = "curvyo.codes/qr";
const IBAN: &str = "DE89370400440532013000";
const ADDRESS: &str = "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy";

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, QR, Point::new(50.0, 40.0)).unwrap();
    (document, id, settings)
}

fn set(d: &Document, s: &ExtensionSettings, id: NodeId, key: &str, value: &str) {
    let value = if key == "content_type" || key.ends_with("_mode") || key.ends_with("_kind") {
        ParamValue::Choice(value.to_owned())
    } else {
        ParamValue::Text(value.to_owned())
    };
    instance::change_value(d, s, id, key, &value).unwrap();
}

fn warning(id: &'static str, param: &'static str) -> Warning {
    Warning {
        id,
        pieces: Vec::new(),
        value: None,
        limit: None,
        param: Some(param),
        subject: None,
    }
}

#[test]
fn every_slice_3_problem_has_a_sentence_a_tier_and_no_promise() {
    let ids = [
        "calendar_title_empty",
        "calendar_date_empty",
        "calendar_date_invalid",
        "calendar_time_invalid",
        "calendar_start_time_empty",
        "calendar_end_time_empty",
        "calendar_end_before_start",
        "calendar_ambiguous",
        "calendar_skipped",
        "calendar_offset_missing",
        "payment_name_empty",
        "payment_name_long",
        "payment_iban_empty",
        "payment_iban_chars",
        "payment_iban_short",
        "payment_iban_long",
        "payment_iban_check",
        "payment_not_sepa",
        "payment_bic_required",
        "payment_bic_invalid",
        "payment_bic_country",
        "payment_amount_invalid",
        "payment_amount_decimals",
        "payment_amount_range",
        "payment_purpose_invalid",
        "payment_reference_long",
        "payment_message_long",
        "payment_info_long",
        "payment_line_break",
        "payment_too_long",
        "payment_ec",
        "crypto_address_empty",
        "crypto_testnet",
        "crypto_check",
        "crypto_case",
        "crypto_address_invalid",
        "crypto_amount_invalid",
        "crypto_amount_decimals",
        "social_profile_empty",
        "social_credentials",
        "social_host",
        "social_name_chars",
        "social_whatsapp_number",
        "social_mastodon",
        "smart_home_empty",
        "smart_home_https",
        "smart_home_script",
        "smart_home_secret",
        "product_gtin_empty",
        "product_gtin_chars",
        "product_gtin_length",
        "product_gtin_check",
        "product_resolver_invalid",
        "product_lot_long",
        "product_lot_chars",
        "product_serial_long",
        "product_serial_chars",
        "product_expiry_invalid",
        "json_empty",
        "json_invalid",
    ];
    for id in ids {
        let line = sentence(&[&warning(id, "calendar_start_date")])
            .unwrap_or_else(|| panic!("no sentence for {id}"));
        assert!(knows(id), "{id}");
        for word in [
            "will ",
            "guarantee",
            "secure",
            "verified",
            "approved",
            "conformant",
        ] {
            assert!(!line.to_lowercase().contains(word), "{id}: {line}");
        }
        // The warnings and nothing else of these are notes; every other id stops the code.
        let note = [
            "payment_not_sepa",
            "payment_bic_country",
            "payment_ec",
            "social_host",
            "social_name_chars",
            "smart_home_secret",
            "json_invalid",
        ]
        .contains(&id);
        assert_eq!(
            tier_of(id),
            if note { Tier::Warning } else { Tier::Error },
            "{id}"
        );
    }
}

#[test]
fn the_sentences_the_criteria_give_are_used_as_they_are() {
    let by = |id: &'static str| sentence(&[&warning(id, "x")]).unwrap();
    assert_eq!(by("crypto_testnet"), "Mainnet addresses only");
    assert_eq!(by("crypto_check"), "Check digits do not match");
    assert_eq!(by("payment_iban_check"), "Check digits do not match");
    assert_eq!(
        by("calendar_ambiguous"),
        "Ambiguous: pick before or after the change"
    );
    assert_eq!(by("payment_not_sepa"), "EPC transfers cover SEPA countries");
    assert_eq!(
        by("smart_home_secret"),
        "Anyone who sees the printed code can read this secret"
    );
    let mut short = warning("payment_iban_short", "payment_iban");
    short.subject = Some("DE");
    short.limit = Some(ParamValue::Count(22));
    assert_eq!(
        sentence(&[&short]).unwrap(),
        "IBAN is too short for DE: 22 characters"
    );
    let mut json = warning("json_invalid", "json_text");
    json.pieces = vec![3];
    json.limit = Some(ParamValue::Count(5));
    assert_eq!(
        sentence(&[&json]).unwrap(),
        "Not valid JSON: line 3, column 5"
    );
    assert_eq!(
        sentence(&[&warning("calendar_date_empty", "calendar_end_date")]).unwrap(),
        "Enter an end date."
    );
}

#[test]
fn the_payment_note_has_a_fix_that_writes_the_error_correction_to_its_own_row() {
    let fix = fix_for("payment_ec", "anything").unwrap();
    assert_eq!(
        (fix.label, fix.key, fix.value.as_str()),
        ("Set to M", Some("ec"), "m")
    );
    assert_eq!(fix_for("crypto_check", "x"), None);
}

#[test]
fn payment_and_crypto_are_sensitive_typed_or_as_raw_text_and_the_preset_row_never_shows_them() {
    let (document, id, settings) = placed();
    assert!(!is_sensitive(
        &document.generated(id).unwrap().record.params
    ));
    set(&document, &settings, id, "content_type", "payment");
    set(&document, &settings, id, "payment_name", "Max Mustermann");
    set(&document, &settings, id, "payment_iban", IBAN);
    let params = document.generated(id).unwrap().record.params;
    assert!(is_sensitive(&params));
    assert!(view(&params).sensitive);
    let payload = params["content"]["text"].as_str().unwrap().to_owned();
    assert!(payload.contains(IBAN));
    let schema = instance::view(&settings, &document.generated(id).unwrap());
    let schema: Vec<_> = schema.rows.iter().map(|r| r.param.clone()).collect();
    let line = summary_line(&schema, &save_params(&schema, &params, true));
    assert!(line.starts_with("Max Mustermann"), "{line}");
    assert!(!line.contains(IBAN), "{line}");
    // As Raw text it is the same payload, and the same rule.
    let mut raw = params.clone();
    raw.insert("content_raw".into(), ParamValue::Switch(true).to_stored());
    assert!(is_sensitive(&raw));
    set(&document, &settings, id, "content_type", "crypto");
    set(&document, &settings, id, "crypto_address", ADDRESS);
    let params = document.generated(id).unwrap().record.params;
    assert!(is_sensitive(&params));
    let line = summary_line(&schema, &save_params(&schema, &params, true));
    assert!(
        line.starts_with("Bitcoin link") && !line.contains(ADDRESS),
        "{line}"
    );
    set(&document, &settings, id, "content_type", "json");
    assert!(!is_sensitive(
        &document.generated(id).unwrap().record.params
    ));
}

#[test]
fn a_payment_problem_names_its_field_and_never_the_iban() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", "payment");
    set(&document, &settings, id, "payment_name", "Max");
    set(
        &document,
        &settings,
        id,
        "payment_iban",
        "DE89370400440532013001",
    );
    let shown = instance::view(&settings, &document.generated(id).unwrap());
    let row = shown
        .rows
        .iter()
        .find(|r| r.param.key == "payment_iban")
        .unwrap();
    assert_eq!(row.problem.as_deref(), Some("Check digits do not match"));
    assert!(
        !format!(
            "{:?}",
            shown.rows.iter().map(|r| &r.problem).collect::<Vec<_>>()
        )
        .contains("DE89")
    );
}

#[test]
fn the_payment_note_shows_under_the_content_with_its_fix_when_the_level_is_not_m() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", "payment");
    set(&document, &settings, id, "payment_name", "Max");
    set(&document, &settings, id, "payment_iban", IBAN);
    instance::change_value(
        &document,
        &settings,
        id,
        "ec",
        &ParamValue::Choice("h".into()),
    )
    .unwrap();
    let shown = instance::view(&settings, &document.generated(id).unwrap());
    let row = shown
        .rows
        .iter()
        .find(|r| r.param.key == "content")
        .unwrap();
    assert_eq!(
        row.problem.as_deref(),
        Some("The EPC guideline asks for error correction M.")
    );
    assert_eq!(row.problem_tier, Some(Tier::Warning));
    assert_eq!(row.problem_fix.as_ref().unwrap().key, Some("ec"));
    // The note never changed the level.
    assert_eq!(
        document.generated(id).unwrap().record.params["ec"],
        serde_json::json!({"choice": "h"})
    );
}

#[test]
fn the_view_offers_compact_for_json_the_provider_of_a_media_link_and_the_mode_help() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", "json");
    let typed = "{ \"a\" : 1,\n \"b\" : [ 1, 2 ] }";
    set(&document, &settings, id, "json_text", typed);
    let content = view(&document.generated(id).unwrap().record.params);
    let compact = content.compact.unwrap();
    assert_eq!(compact.text, "{\"a\":1,\"b\":[1,2]}");
    assert_eq!(compact.saved, typed.len() - compact.text.len());
    set(&document, &settings, id, "json_text", &compact.text);
    assert_eq!(
        view(&document.generated(id).unwrap().record.params).compact,
        None
    );
    set(&document, &settings, id, "content_type", "media");
    set(
        &document,
        &settings,
        id,
        "media_url",
        "youtu.be/dQw4w9WgXcQ",
    );
    assert_eq!(
        view(&document.generated(id).unwrap().record.params).provider,
        Some("YouTube")
    );
}

#[test]
fn the_fields_of_the_new_types_are_what_a_reader_gives_back() {
    // `fields_of` and the key table agree for the nine types (a drift would lose a field).
    for ty in ContentType::ALL {
        let content = curvyo_codes_core::content::content_from(ty, &|_| None);
        let keys: Vec<&str> = fields_of(&content).iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            curvyo_codes_core::content::field_keys(ty),
            "{}",
            ty.id()
        );
        let _ = build(&content);
    }
}
