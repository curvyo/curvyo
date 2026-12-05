//! Slice 3 of `specs/0170-qr-studio` at the generator: the nine new types go through the same rules as
//! the earlier ones, plus what is new: typed dates and times written back as ISO text, the stored
//! offsets that convert a named zone, the note for a payment whose error correction is not M, the
//! 331-byte limit as a field error that keeps the last code, and the read-only Network row.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_extension_core::{Edit, Generated, ParamValue, StoredParams};
use serde_json::json;
use support::{choice, generate_from, params, schema, text};

fn with(mut stored: StoredParams, key: &str, value: &ParamValue) -> StoredParams {
    stored.insert(key.to_owned(), value.to_stored());
    stored
}

fn content_of(generated: &Generated) -> String {
    generated.params["content"]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn picked(ty: &str, fields: &[(&str, &str)]) -> Generated {
    let mut start = with(params(&[]), "content_type", &choice(ty));
    for (key, value) in fields {
        let is_choice = schema().iter().any(|p| {
            p.key == *key && matches!(p.kind, curvyo_extension_core::ParamKind::Choice { .. })
        });
        start = with(
            start,
            key,
            &if is_choice {
                choice(value)
            } else {
                text(value)
            },
        );
    }
    generate_from(&start, Some(Edit::Param("content_type")))
}

/// Whether the generator drew the code.
fn drew(generated: &Generated) -> bool {
    !generated.parts.is_empty()
}

fn ids(generated: &Generated) -> Vec<(&'static str, Option<&'static str>)> {
    generated.warnings.iter().map(|w| (w.id, w.param)).collect()
}

const IBAN: &str = "DE89370400440532013000";

#[test]
fn a_calendar_edit_writes_the_date_and_time_back_as_iso_and_keeps_the_other_fields_as_typed() {
    let first = picked(
        "calendar",
        &[
            ("calendar_title", " Open day "),
            ("calendar_start_date", "12.09.2026"),
            ("calendar_start_time", "10am"),
            ("calendar_zone", "utc"),
        ],
    );
    assert_eq!(
        first.params["calendar_start_date"],
        json!({"text": "12.09.2026"})
    );
    let edited = generate_from(&first.params, Some(Edit::Param("calendar_start_date")));
    assert_eq!(
        edited.params["calendar_start_date"],
        json!({"text": "2026-09-12"})
    );
    assert_eq!(
        edited.params["calendar_start_time"],
        json!({"text": "10am"})
    );
    let edited = generate_from(&edited.params, Some(Edit::Param("calendar_start_time")));
    assert_eq!(
        edited.params["calendar_start_time"],
        json!({"text": "10:00"})
    );
    assert_eq!(
        edited.params["calendar_title"],
        json!({"text": " Open day "})
    );
    assert!(content_of(&edited).contains("DTSTART:20260912T100000Z\r\n"));
    assert!(drew(&edited));
}

#[test]
fn a_named_zone_is_converted_with_the_offset_stored_in_the_same_commit() {
    let fields = [
        ("calendar_title", "Lunch"),
        ("calendar_start_date", "2026-07-01"),
        ("calendar_start_time", "12:00"),
        ("calendar_start_offset", "+02:00"),
        ("calendar_zone", "local"),
    ];
    let drawn = picked("calendar", &fields);
    assert!(content_of(&drawn).contains("DTSTART:20260701T100000Z\r\n"));
    // A regeneration (open, style edit) never reads a clock or a zone: the bytes stay.
    let again = generate_from(&drawn.params, None);
    assert_eq!(content_of(&again), content_of(&drawn));
}

#[test]
fn a_time_in_a_repeated_hour_is_refused_under_the_choice_until_it_is_made() {
    let fields = [
        ("calendar_title", "Night"),
        ("calendar_start_date", "2026-10-25"),
        ("calendar_start_time", "02:30"),
        ("calendar_start_offset", "ambiguous"),
        ("calendar_zone", "local"),
    ];
    let refused = picked("calendar", &fields);
    assert!(
        drew(&refused),
        "the last valid payload stays drawn (review of #574)"
    );
    assert_eq!(
        ids(&refused),
        [("calendar_ambiguous", Some("calendar_fold"))]
    );
    let mut resolved = fields.to_vec();
    resolved.retain(|(key, _)| *key != "calendar_start_offset");
    resolved.push(("calendar_start_offset", "+01:00"));
    assert!(content_of(&picked("calendar", &resolved)).contains("DTSTART:20261025T013000Z"));
}

#[test]
fn a_payment_at_another_error_correction_than_m_is_drawn_with_a_note_and_never_changed() {
    let start = with(params(&[]), "content_type", &choice("payment"));
    let start = [("payment_name", "Max"), ("payment_iban", IBAN)]
        .iter()
        .fold(start, |s, (k, v)| with(s, k, &text(v)));
    let at_m = generate_from(&start, Some(Edit::Param("content_type")));
    assert!(drew(&at_m));
    assert_eq!(ids(&at_m), []);
    let at_h = generate_from(
        &with(at_m.params.clone(), "ec", &choice("h")),
        Some(Edit::Param("ec")),
    );
    assert!(drew(&at_h));
    assert_eq!(ids(&at_h), [("payment_ec", Some("content"))]);
    assert_eq!(at_h.params["ec"], json!({"choice": "h"}));
}

#[test]
fn a_payment_over_331_bytes_keeps_the_last_valid_code_and_names_the_limit() {
    let ok = picked(
        "payment",
        &[("payment_name", "Max"), ("payment_iban", IBAN)],
    );
    let long = "\u{fc}".repeat(70);
    let start = with(ok.params.clone(), "payment_name", &text(&long));
    let start = with(start, "payment_remit_kind", &choice("message"));
    let start = with(start, "payment_remit", &text(&"m".repeat(140)));
    let start = with(start, "payment_info", &text(&"i".repeat(70)));
    let refused = generate_from(&start, Some(Edit::Param("payment_info")));
    assert!(
        drew(&refused),
        "the last valid payload stays drawn (review of #574)"
    );
    assert_eq!(refused.warnings[0].id, "payment_too_long");
    assert_eq!(content_of(&refused), content_of(&ok));
}

#[test]
fn the_crypto_network_row_is_read_only_text_that_is_never_encoded() {
    let network = schema()
        .into_iter()
        .find(|p| p.key == "crypto_network")
        .unwrap();
    assert!(network.editable_when.is_some());
    assert_eq!(
        network.default,
        ParamValue::Text("Bitcoin (bitcoin:, BIP-21)".into())
    );
    let drawn = picked(
        "crypto",
        &[("crypto_address", "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy")],
    );
    assert_eq!(
        content_of(&drawn),
        "bitcoin:3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"
    );
}

#[test]
fn a_type_pick_fills_a_fresh_form_from_a_payload_the_type_reads() {
    let start = with(
        params(&[]),
        "content",
        &text("bitcoin:3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy?amount=1"),
    );
    let start = with(start, "content_type", &choice("crypto"));
    let picked = generate_from(&start, Some(Edit::Param("content_type")));
    assert_eq!(
        picked.params["crypto_address"],
        json!({"text": "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"})
    );
    assert_eq!(picked.params["crypto_amount"], json!({"text": "1"}));
}

#[test]
fn the_json_validate_switch_defaults_on_and_a_syntax_error_is_a_note_that_still_draws() {
    let drawn = picked("json", &[("json_text", "{\n  oops\n}")]);
    assert!(drew(&drawn));
    assert_eq!(ids(&drawn), [("json_invalid", Some("json_text"))]);
    assert_eq!(drawn.warnings[0].pieces, [2]);
    let off = with(
        drawn.params.clone(),
        "json_validate",
        &ParamValue::Switch(false),
    );
    let off = generate_from(&off, Some(Edit::Param("json_validate")));
    assert_eq!(ids(&off), []);
}

#[test]
fn an_edit_raw_commit_of_an_event_that_reads_back_stays_typed_and_one_that_does_not_is_raw_text() {
    let drawn = picked(
        "calendar",
        &[
            ("calendar_title", "A"),
            ("calendar_start_date", "2026-01-31"),
            ("calendar_all_day", "x"),
        ],
    );
    drop(drawn);
    let fields = with(
        with(
            with(params(&[]), "content_type", &choice("calendar")),
            "calendar_title",
            &text("A"),
        ),
        "calendar_start_date",
        &text("2026-01-31"),
    );
    let fields = with(fields, "calendar_all_day", &ParamValue::Switch(true));
    let typed = generate_from(&fields, Some(Edit::Param("content_type")));
    let same = generate_from(
        &with(typed.params.clone(), "content", &text(&content_of(&typed))),
        Some(Edit::Param("content")),
    );
    assert_eq!(same.params["content_raw"], json!({"on": false}));
    // A changed title no longer matches the UID the old text carries: no type reads it back.
    let raw = content_of(&typed).replace("SUMMARY:A", "SUMMARY:B");
    let edited = generate_from(
        &with(typed.params.clone(), "content", &text(&raw)),
        Some(Edit::Param("content")),
    );
    assert_eq!(edited.params["content_raw"], json!({"on": true}));
    assert_eq!(edited.params["calendar_title"], json!({"text": "A"}));
    let junk = generate_from(
        &with(
            typed.params,
            "content",
            &text("BEGIN:VCALENDAR\r\nEND:VCALENDAR"),
        ),
        Some(Edit::Param("content")),
    );
    assert_eq!(junk.params["content_raw"], json!({"on": true}));
}

#[test]
fn the_crypto_network_row_is_written_from_the_build_and_never_read_from_the_file() {
    let stale = with(
        params(&[]),
        "crypto_network",
        &text("Bitcoin (an older wording)"),
    );
    let out = generate_from(&stale, None);
    assert_eq!(
        out.params["crypto_network"],
        json!({"text": "Bitcoin (bitcoin:, BIP-21)"})
    );
}
