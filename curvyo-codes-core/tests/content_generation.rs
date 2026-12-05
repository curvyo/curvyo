//! Criteria 1, 7, 8, 9 and 11c and the standing rules S6 and S7 of `specs/0170-qr-studio`: when the
//! stored `content` changes and when it does not (ADR 0108 decision 4), and the migration of every
//! code stored before the types, byte for byte (the SVG goldens of `0144` are the proof).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_document_core::Color;
use curvyo_extension_core::{Edit, Generated, ParamValue, StoredParams};
use serde_json::json;
use support::{
    assert_golden, assert_golden_parts, choice, generate_from, params, paths, schema, text,
};

/// Every key a record stored before `0170` lacks: the type, Raw text and the fields of every type.
fn new_keys() -> Vec<&'static str> {
    let mut keys = vec!["content_type", "content_raw"];
    for ty in curvyo_codes_core::content::ContentType::ALL {
        keys.extend(curvyo_codes_core::content::field_keys(ty));
    }
    keys
}

/// A record as `0144` stored it: the new object's values without the keys of the types.
fn old_record(overrides: &[(&str, ParamValue)]) -> StoredParams {
    let mut stored = params(overrides);
    for key in new_keys() {
        stored.remove(key);
    }
    stored
}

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

fn problems(generated: &Generated) -> Vec<(&'static str, Option<&'static str>)> {
    generated.warnings.iter().map(|w| (w.id, w.param)).collect()
}

fn on(key: &'static str) -> (&'static str, ParamValue) {
    (key, ParamValue::Switch(true))
}

// ---- migration: a code stored before this story is Raw text with its bytes, byte for byte ---------

fn opens_as_raw_text(generated: &Generated, content: &str) {
    assert!(!generated.parts.is_empty(), "drawn");
    assert_eq!(generated.params["content_raw"], json!({"on": true}));
    assert_eq!(content_of(generated), content);
    assert!(generated.warnings.is_empty() && generated.clamps.is_empty());
}

#[test]
fn a_record_without_the_new_keys_generates_the_golden_of_0144_and_opens_as_raw_text() {
    let hello = generate_from(&old_record(&[("content", text("Hello"))]), None);
    opens_as_raw_text(&hello, "Hello");
    assert_golden("qr_v1_square_merged.svg", paths(&hello));

    let dots = generate_from(
        &old_record(&[
            ("content", text("Hello")),
            ("module_shape", choice("dot")),
            ("module_fill", ParamValue::Percent(85)),
        ]),
        None,
    );
    opens_as_raw_text(&dots, "Hello");
    assert_golden("qr_dot_separate.svg", paths(&dots));

    let inverted = generate_from(
        &old_record(&[
            ("content", text("Hello")),
            ("inverted", ParamValue::Switch(true)),
        ]),
        None,
    );
    opens_as_raw_text(&inverted, "Hello");
    assert_golden("qr_inverted_merged.svg", paths(&inverted));

    let logo = generate_from(
        &old_record(&[
            ("content", text("https://example.com/qr")),
            ("module_shape", choice("rounded")),
            ("finder_outer", choice("rounded")),
            ("logo", ParamValue::Switch(true)),
        ]),
        Some(Edit::Param("logo")),
    );
    assert_eq!(logo.params["ec"], json!({"choice": "h"}));
    assert_eq!(content_of(&logo), "https://example.com/qr");
    assert_golden("qr_v3_rounded_logo_circle_h.svg", paths(&logo));

    let red = Color { r: 200, g: 0, b: 0 };
    let cream = Color {
        r: 250,
        g: 240,
        b: 200,
    };
    let painted = generate_from(
        &old_record(&[
            ("content", text("Hello")),
            on("background"),
            ("background_colour", ParamValue::Colour(cream)),
            on("finder_colour_on"),
            ("finder_colour", ParamValue::Colour(red)),
        ]),
        None,
    );
    opens_as_raw_text(&painted, "Hello");
    assert_golden_parts("qr_background_finder.svg", &painted);
}

#[test]
fn a_style_edit_of_an_old_code_keeps_its_content_its_bytes_and_its_raw_text_state() {
    let old = old_record(&[("content", text("Old text, not a URL"))]);
    let before = generate_from(&old, None);
    let edited = generate_from(
        &with(old, "module_shape", &choice("dot")),
        Some(Edit::Param("module_shape")),
    );
    assert_eq!(content_of(&edited), "Old text, not a URL");
    assert_eq!(edited.params["content_raw"], json!({"on": true}));
    assert_eq!(
        edited.params["url_address"],
        json!({"text": ""}),
        "no field is invented"
    );
    assert_eq!(before.parts.len(), edited.parts.len());
}

#[test]
fn a_stripped_record_keeps_its_bytes_whatever_the_stored_type() {
    // What an older build leaves after its next edit: the content and the styles, no type keys.
    let typed = params(&[
        ("content_type", choice("email")),
        ("email_to", text("a@b.de")),
    ]);
    let drawn = generate_from(&typed, Some(Edit::Param("content_type")));
    assert_eq!(content_of(&drawn), "mailto:a@b.de");
    let mut stripped = drawn.params.clone();
    for key in new_keys() {
        stripped.remove(key);
    }
    let again = generate_from(&stripped, None);
    opens_as_raw_text(&again, "mailto:a@b.de");
    assert_eq!(paths(&again), paths(&drawn));
}

#[test]
fn a_new_code_is_a_url_with_todays_default_geometry() {
    let new = generate_from(&params(&[]), None);
    assert_eq!(new.params["content_type"], json!({"choice": "url"}));
    assert_eq!(new.params["content_raw"], json!({"on": false}));
    assert_eq!(
        new.params["url_address"],
        json!({"text": "https://example.com"})
    );
    assert_eq!(content_of(&new), "https://example.com");
    assert_eq!(new.warnings, []);
    let old = generate_from(&old_record(&[]), None);
    assert_eq!(
        paths(&new),
        paths(&old),
        "the geometry of a code before the types"
    );
}

#[test]
fn an_unknown_type_id_is_raw_text_with_its_bytes() {
    // A type a newer build has (a made-up id); every type of slices 1 to 3 is known.
    let payload = "BEGIN:VCALENDAR\r\nEND:VCALENDAR";
    let mut newer = params(&[("content", text(payload))]);
    newer.insert("content_type".into(), json!({"choice": "future_type"}));
    newer.insert("content_raw".into(), json!({"on": false}));
    let generated = generate_from(&newer, None);
    opens_as_raw_text(&generated, payload);
}

// ---- when the payload changes ---------------------------------------------------------------------

#[test]
fn a_field_edit_rebuilds_the_payload_and_a_style_edit_does_not() {
    let typed = with(params(&[]), "url_address", &text("https://example.org/a b"));
    let edited = generate_from(&typed, Some(Edit::Param("url_address")));
    assert_eq!(content_of(&edited), "https://example.org/a%20b");
    assert_eq!(
        edited.params["url_address"],
        json!({"text": "https://example.org/a b"}),
        "the field keeps what was typed (criterion 11a)"
    );
    let style = with(edited.params.clone(), "module_shape", &choice("dot"));
    let styled = generate_from(&style, Some(Edit::Param("module_shape")));
    assert_eq!(content_of(&styled), "https://example.org/a%20b");
    assert_eq!(styled.params["content_raw"], json!({"on": false}));
    let regenerated = generate_from(&style, None);
    assert_eq!(paths(&styled), paths(&regenerated));
}

#[test]
fn a_type_pick_keeps_every_style_parameter_and_the_fields_of_the_other_types() {
    let mut start = with(params(&[]), "module_shape", &choice("dot"));
    start = with(start, "logo", &ParamValue::Switch(true));
    start = with(start, "quiet_zone", &ParamValue::Count(2));
    start = with(start, "phone_number", &text("+49 30 1"));
    let url = generate_from(&start, None);
    let phone = generate_from(
        &with(url.params.clone(), "content_type", &choice("phone")),
        Some(Edit::Param("content_type")),
    );
    assert_eq!(content_of(&phone), "tel:+49301");
    for key in ["module_shape", "logo", "quiet_zone", "ec", "module_size"] {
        assert_eq!(phone.params[key], url.params[key], "{key} survives (S7)");
    }
    assert_eq!(
        phone.params["url_address"], url.params["url_address"],
        "the URL form is kept and comes back"
    );
    let back = generate_from(
        &with(phone.params.clone(), "content_type", &choice("url")),
        Some(Edit::Param("content_type")),
    );
    assert_eq!(content_of(&back), "https://example.com");
}

#[test]
fn a_fresh_form_takes_what_it_reads_from_the_payload_and_a_filled_one_is_not_overwritten() {
    for (payload, to, key, value) in [
        (
            "https://example.org/x",
            "url",
            "url_address",
            "https://example.org/x",
        ),
        ("mailto:a@b.de?subject=Hi", "email", "email_subject", "Hi"),
        ("tel:+49301", "phone", "phone_number", "+49301"),
        ("sms:+49301?body=Yo", "sms", "sms_message", "Yo"),
        ("Just words", "text", "text_text", "Just words"),
    ] {
        let old = old_record(&[("content", text(payload))]);
        let picked = generate_from(
            &with(old, "content_type", &choice(to)),
            Some(Edit::Param("content_type")),
        );
        assert_eq!(picked.params["content_raw"], json!({"on": false}), "{to}");
        assert_eq!(picked.params[key], json!({"text": value}), "{to}");
        assert_eq!(content_of(&picked), payload, "{to}: the same bytes");
    }
    // A form with a typed value is not filled again from the payload.
    let filled = with(
        old_record(&[("content", text("https://example.org"))]),
        "url_address",
        &text("https://typed.example"),
    );
    let picked = generate_from(
        &with(filled, "content_type", &choice("url")),
        Some(Edit::Param("content_type")),
    );
    assert_eq!(content_of(&picked), "https://typed.example");
}

#[test]
fn a_pick_of_a_type_that_reads_nothing_leaves_an_empty_form_and_the_last_valid_payload() {
    let picked = generate_from(
        &with(params(&[]), "content_type", &choice("phone")),
        Some(Edit::Param("content_type")),
    );
    // Changed 2026-12-05 (review of #574): the last valid payload stays drawn, styles still apply.
    assert!(!picked.parts.is_empty(), "the last valid payload is drawn");
    assert_eq!(problems(&picked), [("phone_empty", Some("phone_number"))]);
    assert_eq!(
        content_of(&picked),
        "https://example.com",
        "the last valid payload"
    );
    assert_eq!(picked.params["content_raw"], json!({"on": false}));
}

#[test]
fn a_field_left_invalid_keeps_its_problem_on_every_later_generation() {
    let bad = with(params(&[]), "url_address", &text("example.com"));
    let refused = generate_from(&bad, Some(Edit::Param("url_address")));
    assert!(!refused.parts.is_empty(), "the last valid payload is drawn");
    assert_eq!(problems(&refused), [("url_no_scheme", Some("url_address"))]);
    assert_eq!(content_of(&refused), "https://example.com");
    assert_eq!(
        refused.params["url_address"],
        json!({"text": "example.com"})
    );
    // The view, a style edit and a regeneration all see the same problem (S3).
    for edit in [None, Some(Edit::Param("module_shape")), Some(Edit::Draft)] {
        let again = generate_from(&refused.params, edit);
        assert!(
            !again.parts.is_empty(),
            "{edit:?}: the last valid payload is drawn"
        );
        assert_eq!(problems(&again), problems(&refused), "{edit:?}");
    }
    // The fix is a field edit: the problem goes.
    let fixed = generate_from(
        &with(refused.params, "url_address", &text("https://example.com")),
        Some(Edit::Param("url_address")),
    );
    assert!(!fixed.parts.is_empty() && fixed.warnings.is_empty());
}

#[test]
fn one_bad_field_never_hides_another_and_a_note_is_drawn_with_its_row() {
    let bad = with(
        with(
            params(&[("content_type", choice("email"))]),
            "email_to",
            &text("a@b.de, nope"),
        ),
        "email_cc",
        &text("also nope"),
    );
    let drawn = generate_from(&bad, Some(Edit::Param("content_type")));
    assert!(!drawn.parts.is_empty(), "a note does not stop the code");
    let notes: Vec<_> = drawn
        .warnings
        .iter()
        .map(|w| (w.id, w.param, w.pieces.clone()))
        .collect();
    assert_eq!(
        notes,
        [
            ("email_address", Some("email_to"), vec![2]),
            ("email_address", Some("email_cc"), vec![1])
        ]
    );
    let broken = with(
        with(
            params(&[("content_type", choice("sms"))]),
            "sms_number",
            &text("abc"),
        ),
        "sms_message",
        &text("fine"),
    );
    assert_eq!(
        problems(&generate_from(&broken, Some(Edit::Param("content_type")))),
        [("phone_invalid_char", Some("sms_number"))]
    );
}

#[test]
fn an_edit_raw_commit_the_type_reads_back_updates_the_fields_and_keeps_the_type() {
    let edited = generate_from(
        &with(params(&[]), "content", &text("https://example.org/raw")),
        Some(Edit::Param("content")),
    );
    assert_eq!(edited.params["content_raw"], json!({"on": false}));
    assert_eq!(
        edited.params["url_address"],
        json!({"text": "https://example.org/raw"})
    );
    assert_eq!(content_of(&edited), "https://example.org/raw");
}

#[test]
fn an_edit_raw_commit_the_type_cannot_read_makes_raw_text_and_keeps_the_fields() {
    let edited = generate_from(
        &with(params(&[]), "content", &text("no link at all")),
        Some(Edit::Param("content")),
    );
    assert_eq!(edited.params["content_raw"], json!({"on": true}));
    assert_eq!(content_of(&edited), "no link at all");
    assert_eq!(
        edited.params["url_address"],
        json!({"text": "https://example.com"}),
        "the URL form stays on the object"
    );
    assert_eq!(edited.params["content_type"], json!({"choice": "url"}));
    // Raw text never turns into a form by itself, even when the bytes read as the type (Proposal).
    let still_raw = generate_from(
        &with(edited.params, "content", &text("https://example.org/again")),
        Some(Edit::Param("content")),
    );
    assert_eq!(still_raw.params["content_raw"], json!({"on": true}));
    assert_eq!(
        still_raw.params["url_address"],
        json!({"text": "https://example.com"})
    );
}

#[test]
fn a_form_that_no_longer_gives_the_stored_bytes_becomes_raw_text_and_keeps_them() {
    // A preset with content from before the types, or a newer serializer: the bytes win.
    let drifted = with(params(&[]), "content", &text("https://old.example/path"));
    let generated = generate_from(&drifted, None);
    assert_eq!(content_of(&generated), "https://old.example/path");
    assert_eq!(generated.params["content_raw"], json!({"on": true}));
}

#[test]
fn a_payload_too_long_for_the_symbol_keeps_the_last_valid_payload_and_its_line_of_a_typed_code() {
    let long = with(
        params(&[]),
        "url_address",
        &text(&format!("https://e.org/{}", "a".repeat(2400))),
    );
    let refused = generate_from(&long, Some(Edit::Param("url_address")));
    assert_eq!(refused.parts, []);
    assert_eq!(problems(&refused), [("content_too_long", Some("content"))]);
    assert_eq!(
        content_of(&refused),
        "https://example.com",
        "content is the byte string of the stored symbol"
    );
    // The view, a style edit and the ghost see the same refusal; the code never turns into Raw text.
    for edit in [None, Some(Edit::Param("module_shape")), Some(Edit::Draft)] {
        let again = generate_from(&refused.params, edit);
        assert_eq!(again.parts, [], "{edit:?}");
        assert_eq!(
            problems(&again),
            [("content_too_long", Some("content"))],
            "{edit:?}"
        );
        assert_eq!(
            again.params["content_raw"],
            json!({"on": false}),
            "{edit:?}"
        );
        assert_eq!(content_of(&again), "https://example.com", "{edit:?}");
        assert_eq!(
            again.warnings[0].value.as_ref().and_then(ParamValue::count),
            Some(2414),
            "the count of the payload the form gives"
        );
    }
    // Shortening the field is a field edit: the code is drawn again.
    let short = generate_from(
        &with(refused.params, "url_address", &text("https://e.org/ok")),
        Some(Edit::Param("url_address")),
    );
    assert!(!short.parts.is_empty() && short.warnings.is_empty());
    assert_eq!(content_of(&short), "https://e.org/ok");
}

#[test]
fn the_content_schema_is_well_formed_and_marks_every_maker_value_as_content() {
    let schema = schema();
    assert!(
        schema
            .iter()
            .all(curvyo_extension_core::Param::is_well_formed)
    );
    for key in ["content", "content_raw", "content_type"]
        .into_iter()
        .chain(new_keys().into_iter().skip(2))
    {
        let param = schema.iter().find(|p| p.key == key).unwrap();
        assert!(param.content, "{key}");
    }
    assert!(schema.iter().filter(|p| p.content).count() >= 12);
    let encoded = schema.iter().find(|p| p.key == "content").unwrap();
    assert!(encoded.editable_when.is_some());
    let curvyo_extension_core::ParamKind::Choice { options } = schema
        .iter()
        .find(|p| p.key == "content_type")
        .unwrap()
        .kind
    else {
        panic!("a choice")
    };
    let ids: Vec<&str> = options.iter().map(|o| o.id).collect();
    assert_eq!(
        ids,
        [
            "text",
            "url",
            "wifi",
            "contact",
            "phone",
            "email",
            "sms",
            "calendar",
            "location",
            "payment",
            "crypto",
            "social",
            "media",
            "file",
            "product",
            "smart_home",
            "json"
        ]
    );
    assert!(
        options
            .iter()
            .all(|o| o.detail.is_some() && o.group.is_some())
    );
}
