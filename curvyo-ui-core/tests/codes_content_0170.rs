//! The shell side of the typed QR content (`specs/0170-qr-studio` slice 1): the sentence and tier of
//! every field problem, the fix, the byte readout, the URL suggestion, several
//! values in one step, the presets rule (11b), and the symbology switch (Frage 505 A).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, NodeId, Point};
use curvyo_extension_core::{Param, ParamKind, ParamValue, StoredParams, Warning};
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::content_problems::{Tier, knows, sentence, tier_of};
use curvyo_ui_core::instance::{self, InstanceView, RowView};
use curvyo_ui_core::preset_record::read_preset;
use curvyo_ui_core::preset_values::{apply_params, save_params, summary_line};

const QR: &str = "curvyo.codes/qr";
const DATA_MATRIX: &str = "curvyo.codes/data-matrix";
const EAN13: &str = "curvyo.codes/ean-13";

fn placed() -> (Document, NodeId, ExtensionSettings) {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let id = instance::place(&document, &settings, QR, Point::new(50.0, 40.0)).unwrap();
    (document, id, settings)
}

fn text(value: &str) -> ParamValue {
    ParamValue::Text(value.to_owned())
}

fn choice(id: &str) -> ParamValue {
    ParamValue::Choice(id.to_owned())
}

fn view(document: &Document, settings: &ExtensionSettings, id: NodeId) -> InstanceView {
    instance::view(settings, &document.generated(id).unwrap())
}

fn row(view: &InstanceView, key: &str) -> RowView {
    view.rows
        .iter()
        .find(|row| row.param.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

fn set(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    key: &str,
    value: &ParamValue,
) {
    instance::change_value(document, settings, id, key, value).unwrap();
}

fn keys(view: &InstanceView) -> Vec<&'static str> {
    view.rows.iter().map(|row| row.param.key).collect()
}

// ---- the rows of a typed code ----------------------------------------------------------------------

#[test]
fn a_new_code_shows_the_type_the_url_field_and_the_encoded_content_only() {
    let (document, id, settings) = placed();
    let view = view(&document, &settings, id);
    let shown = keys(&view);
    for key in ["content_type", "content_raw", "url_address", "content"] {
        assert!(shown.contains(&key), "{key} in {shown:?}");
    }
    for key in [
        "phone_number",
        "email_to",
        "sms_number",
        "text_text",
        "email_cc",
    ] {
        assert!(!shown.contains(&key), "{key} is hidden, its value kept");
    }
    assert!(
        !row(&view, "content").editable,
        "the payload of a typed code is read-only"
    );
    assert_eq!(row(&view, "url_address").value, text("https://example.com"));
    assert_eq!(row(&view, "content_type").value, choice("url"));
}

#[test]
fn a_type_pick_shows_the_fields_of_that_type_and_a_raw_commit_shows_the_payload_row_editable() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", &choice("email"));
    let shown = keys(&view(&document, &settings, id));
    for key in [
        "email_to",
        "email_subject",
        "email_body",
        "email_cc",
        "email_bcc",
    ] {
        assert!(shown.contains(&key), "{key}");
    }
    assert!(!shown.contains(&"url_address"));
    set(&document, &settings, id, "content", &text("free text"));
    let raw = view(&document, &settings, id);
    assert_eq!(row(&raw, "content_raw").value, ParamValue::Switch(true));
    assert!(row(&raw, "content").editable);
    assert!(
        !keys(&raw).contains(&"email_to"),
        "the form is hidden, its values kept"
    );
}

// ---- problems: sentence, tier, one per field, fix ---------------------------------------------------

#[test]
fn every_problem_id_has_one_sentence_a_tier_and_no_promise() {
    let ids: [(&str, Tier); 16] = [
        ("text_empty", Tier::Error),
        ("url_empty", Tier::Error),
        ("url_no_scheme", Tier::Error),
        ("url_incomplete", Tier::Error),
        ("url_host", Tier::Error),
        ("url_script_scheme", Tier::Warning),
        ("url_http", Tier::Warning),
        ("url_credentials", Tier::Warning),
        ("phone_empty", Tier::Error),
        ("phone_no_digits", Tier::Error),
        ("phone_invalid_char", Tier::Error),
        ("phone_length", Tier::Warning),
        ("phone_no_country", Tier::Warning),
        ("email_empty", Tier::Error),
        ("email_address", Tier::Warning),
        ("sms_long", Tier::Info),
    ];
    let mut seen = Vec::new();
    for (id, tier) in ids {
        let warning = Warning {
            id,
            pieces: Vec::new(),
            value: None,
            limit: None,
            param: Some("url_address"),
            subject: None,
        };
        let line = sentence(&[&warning]).unwrap_or_else(|| panic!("no sentence for {id}"));
        assert!(knows(id) && tier_of(id) == tier, "{id}");
        assert!(line.ends_with('.'), "{id}: {line}");
        for word in ["will ", "guarantee", "secure", "verified"] {
            assert!(!line.to_lowercase().contains(word), "{id}: {line}");
        }
        assert!(!seen.contains(&line), "{id} shares a sentence");
        seen.push(line);
    }
    assert!(
        tier_of("phone_empty") > tier_of("url_http") && tier_of("url_http") > tier_of("sms_long")
    );
    assert_eq!(
        tier_of("content_too_long"),
        Tier::Error,
        "the capacity stops the code"
    );
    assert!(!knows("content_too_long"));
}

#[test]
fn an_email_note_names_the_entries() {
    let at = |entry: u32| Warning {
        id: "email_address",
        pieces: vec![entry],
        value: None,
        limit: None,
        param: Some("email_to"),
        subject: None,
    };
    assert_eq!(
        sentence(&[&at(2)]).unwrap(),
        "Address 2 is not an email address."
    );
    assert_eq!(
        sentence(&[&at(1), &at(3)]).unwrap(),
        "Addresses 1, 3 are not email addresses."
    );
}

#[test]
fn a_field_error_shows_under_its_field_with_the_fix_and_keeps_the_last_valid_code() {
    let (document, id, settings) = placed();
    let before = document.generated(id).unwrap();
    let changed = instance::change_value(
        &document,
        &settings,
        id,
        "url_address",
        &text("example.com"),
    )
    .unwrap();
    assert!(
        changed.written && !changed.refused,
        "the last valid code stays drawn (review of #574)"
    );
    assert!(
        changed.notices.is_empty(),
        "the reason is a line, not a notice"
    );
    let after = document.generated(id).unwrap();
    assert_eq!(
        after.record.parts, before.record.parts,
        "the last valid geometry"
    );
    assert_eq!(
        after.record.params["content"]["text"],
        "https://example.com"
    );
    assert_eq!(
        after.record.params["url_address"]["text"], "example.com",
        "the field keeps what was typed"
    );
    let shown = view(&document, &settings, id);
    let url = row(&shown, "url_address");
    assert_eq!(
        url.problem.as_deref(),
        Some("The link needs a scheme such as https://.")
    );
    assert_eq!(url.problem_tier, Some(Tier::Error));
    let fix = url.problem_fix.unwrap();
    assert_eq!(
        (fix.label, fix.value.as_str()),
        ("Use https://", "https://example.com")
    );
    assert_eq!(
        row(&shown, "content").problem,
        None,
        "no other row is marked"
    );
    // The fix is a field edit: one step, the problem goes.
    let steps = document.own_step_count();
    set(&document, &settings, id, "url_address", &text(&fix.value));
    assert_eq!(document.own_step_count(), steps + 1);
    assert_eq!(
        row(&view(&document, &settings, id), "url_address").problem,
        None
    );
}

#[test]
fn a_note_is_a_warning_under_its_field_while_the_code_is_drawn_and_one_line_per_field() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", &choice("phone"));
    let changed =
        instance::change_value(&document, &settings, id, "phone_number", &text("12")).unwrap();
    assert!(!changed.refused);
    assert!(
        changed.notices.is_empty(),
        "a note is under its row, not a notice"
    );
    let shown = view(&document, &settings, id);
    let number = row(&shown, "phone_number");
    assert_eq!(number.problem_tier, Some(Tier::Warning));
    assert_eq!(
        number.problem.as_deref(),
        Some("A phone number usually has 3 to 20 digits."),
        "two notes, one line"
    );
    assert_eq!(number.problem_fix, None);
    let url = {
        set(&document, &settings, id, "content_type", &choice("url"));
        set(
            &document,
            &settings,
            id,
            "url_address",
            &text("http://example.com"),
        );
        row(&view(&document, &settings, id), "url_address")
    };
    assert_eq!(
        (url.problem.as_deref(), url.problem_tier),
        (Some("Not encrypted."), Some(Tier::Warning))
    );
}

#[test]
fn an_email_with_two_bad_fields_names_both_and_an_sms_over_160_characters_is_an_info() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", &choice("email"));
    set(&document, &settings, id, "email_to", &text("a@b.de, nope"));
    set(&document, &settings, id, "email_cc", &text("also nope"));
    let shown = view(&document, &settings, id);
    assert_eq!(
        row(&shown, "email_to").problem.as_deref(),
        Some("Address 2 is not an email address.")
    );
    assert_eq!(
        row(&shown, "email_cc").problem.as_deref(),
        Some("Address 1 is not an email address.")
    );
    set(&document, &settings, id, "content_type", &choice("sms"));
    set(
        &document,
        &settings,
        id,
        "sms_number",
        &text("+49 30 1234567"),
    );
    set(
        &document,
        &settings,
        id,
        "sms_message",
        &text(&"a".repeat(161)),
    );
    let message = row(&view(&document, &settings, id), "sms_message");
    assert_eq!(message.problem_tier, Some(Tier::Info));
}

#[test]
fn a_notice_or_a_problem_never_quotes_the_content() {
    let (document, id, settings) = placed();
    let secret = "SECRET-CONTENT-7731";
    let long = format!("{secret}{}", "a".repeat(10_000));
    let changed =
        instance::change_value(&document, &settings, id, "content", &text(&long)).unwrap();
    let shown = serde_json::to_string(
        &view(&document, &settings, id)
            .rows
            .iter()
            .map(|r| (&r.problem, &r.problem_fix))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(!shown.contains(secret));
    assert!(changed.notices.iter().all(|n| !n.contains(secret)));
    set(&document, &settings, id, "content_type", &choice("url"));
    set(
        &document,
        &settings,
        id,
        "url_address",
        &text(&format!("{secret} x")),
    );
    let shown = serde_json::to_string(
        &view(&document, &settings, id)
            .rows
            .iter()
            .map(|r| &r.problem)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(!shown.contains(secret));
}

// ---- the readout, the suggestion --------------------------------------------------

#[test]
fn the_view_carries_the_readout_and_the_url_suggestion() {
    let (document, id, settings) = placed();
    let shown = view(&document, &settings, id);
    let content = shown.content.unwrap();
    assert_eq!(
        (
            content.readout.bytes,
            content.readout.capacity,
            content.readout.level
        ),
        (19, 2331, 'M')
    );
    assert!(content.readout.version.is_some());
    assert_eq!(content.suggestion, None, "a typed code has no suggestion");
    set(
        &document,
        &settings,
        id,
        "content",
        &text("https://example.org/path"),
    );
    // Still the URL form (the type reads it back), so no suggestion; Raw text asks for it.
    set(&document, &settings, id, "content", &text("not a link"));
    assert_eq!(
        view(&document, &settings, id).content.unwrap().suggestion,
        None
    );
    set(
        &document,
        &settings,
        id,
        "content",
        &text("https://example.org/a b"),
    );
    let raw = view(&document, &settings, id).content.unwrap();
    assert_eq!(raw.suggestion, None, "a space is no link");
    set(
        &document,
        &settings,
        id,
        "content",
        &text("https://example.org/\u{fc}"),
    );
    assert_eq!(
        row(&view(&document, &settings, id), "content_raw").value,
        ParamValue::Switch(true)
    );
    assert_eq!(
        view(&document, &settings, id).content.unwrap().suggestion,
        Some("url_changes"),
        "the URL type would change the bytes"
    );
}

#[test]
fn a_code_stored_before_the_types_offers_the_url_type_only_when_it_writes_the_same_bytes() {
    let document = Document::new(1);
    let settings = ExtensionSettings::default();
    let found = instance::find_kind(&settings, QR).unwrap();
    let mut old = Param::defaults(&found.kind.schema());
    for key in ["content_type", "content_raw", "url_address", "text_text"] {
        old.remove(key);
    }
    old.insert("content".into(), text("https://example.com").to_stored());
    let (record, _) = instance::new_record_with(&found, &old).unwrap();
    let id = document
        .create_generated_seeded(
            &record,
            curvyo_document_core::Affine::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
        )
        .unwrap();
    let shown = view(&document, &settings, id);
    assert_eq!(row(&shown, "content_raw").value, ParamValue::Switch(true));
    assert_eq!(shown.content.as_ref().unwrap().suggestion, Some("use_url"));
    // Pressing it is one field edit of the type (and of the address), one step, the same bytes.
    let steps = document.own_step_count();
    let changed = instance::change_several(
        &document,
        &settings,
        id,
        &[
            ("content_type", choice("url")),
            ("url_address", text("https://example.com")),
        ],
    )
    .unwrap();
    assert!(changed.written && !changed.refused);
    assert_eq!(document.own_step_count(), steps + 1);
    let after = document.generated(id).unwrap();
    assert_eq!(
        after.record.params["content"]["text"],
        "https://example.com"
    );
    assert_eq!(after.record.params["content_raw"]["on"], false);
}

// ---- several values in one step ---------------------------------------------------------------------

#[test]
fn several_values_are_one_step_and_a_refused_build_keeps_the_parts_and_writes_the_fields() {
    let (document, id, settings) = placed();
    let before = document.generated(id).unwrap();
    let steps = document.own_step_count();
    let changed = instance::change_several(
        &document,
        &settings,
        id,
        &[
            ("content_type", choice("sms")),
            ("sms_number", text("+49 30 1")),
            ("sms_message", text("Hi")),
        ],
    )
    .unwrap();
    assert!(changed.written);
    assert_eq!(document.own_step_count(), steps + 1, "one step");
    assert_eq!(
        document.generated(id).unwrap().record.params["content"]["text"],
        "sms:+49301?body=Hi"
    );
    let steps = document.own_step_count();
    let refused = instance::change_several(
        &document,
        &settings,
        id,
        &[("sms_number", text("abc")), ("sms_message", text("typed"))],
    )
    .unwrap();
    assert!(
        refused.written && !refused.refused,
        "the last valid code stays drawn (review of #574)"
    );
    assert_eq!(document.own_step_count(), steps + 1);
    let kept = document.generated(id).unwrap();
    assert_eq!(kept.record.params["sms_number"]["text"], "abc");
    assert_eq!(kept.record.params["sms_message"]["text"], "typed");
    assert_eq!(kept.record.params["content"]["text"], "sms:+49301?body=Hi");
    assert_ne!(kept.record.parts, before.record.parts);
    assert_eq!(
        instance::change_several(&document, &settings, id, &[]).unwrap_err(),
        instance::InstanceError::WrongValue
    );
    assert_eq!(
        instance::change_several(&document, &settings, id, &[("nope", text("x"))]).unwrap_err(),
        instance::InstanceError::WrongValue
    );
}

// ---- presets (11b): content is every Param.content, not every Text ---------------------------------

fn schema(kind: &str) -> Vec<Param> {
    instance::find_kind(&ExtensionSettings::default(), kind)
        .unwrap()
        .kind
        .schema()
}

const CONTENT_KEYS: [&str; 12] = [
    "content",
    "content_raw",
    "content_type",
    "text_text",
    "url_address",
    "phone_number",
    "email_to",
    "email_cc",
    "email_bcc",
    "email_subject",
    "email_body",
    "sms_number",
];

#[test]
fn a_preset_without_the_content_stores_the_styles_only_and_leaves_the_content_of_the_target() {
    let qr = schema(QR);
    let mut current = Param::defaults(&qr);
    current.insert("module_shape".into(), choice("dot").to_stored());
    let styles = save_params(&qr, &current, false);
    for key in CONTENT_KEYS {
        assert!(!styles.contains_key(key), "{key} is content");
    }
    assert_eq!(styles["module_shape"], choice("dot").to_stored());
    let full = save_params(&qr, &current, true);
    for key in CONTENT_KEYS {
        assert!(full.contains_key(key), "{key}");
    }
    let mut target = Param::defaults(&qr);
    target.insert("content_type".into(), choice("email").to_stored());
    target.insert("email_to".into(), text("keep@me.de").to_stored());
    target.insert("content".into(), text("mailto:keep@me.de").to_stored());
    let applied = apply_params(&qr, &styles, &target).params;
    for key in ["content_type", "email_to", "content"] {
        assert_eq!(applied[key], target[key], "{key} stays the target's");
    }
    assert_eq!(applied["module_shape"], choice("dot").to_stored());
}

#[test]
fn a_non_text_content_parameter_leaves_the_preset_without_keep_the_content() {
    const KINDS: &[curvyo_extension_core::ChoiceOption] = &[];
    const FIELDS: &[curvyo_extension_core::EntryField] = &[curvyo_extension_core::EntryField {
        key: "number",
        label: "Number",
        input: curvyo_extension_core::TextInput::Phone,
    }];
    let list = Param {
        key: "phones",
        label: "Phones",
        tooltip: "Phones",
        kind: ParamKind::Entries {
            kinds: KINDS,
            fields: FIELDS,
            max: 8,
        },
        default: ParamValue::Entries(Vec::new()),
        shown_when: None,
        track: None,
        initial: None,
        editable_when: None,
        content: true,
    };
    let schema = [list];
    let current: StoredParams = std::iter::once((
        "phones".to_owned(),
        ParamValue::Entries(Vec::new()).to_stored(),
    ))
    .collect();
    assert!(!save_params(&schema, &current, false).contains_key("phones"));
    assert!(save_params(&schema, &current, true).contains_key("phones"));
}

#[test]
fn a_preset_from_before_the_types_applies_as_raw_text_with_its_bytes() {
    let old = read_preset(
        "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f.json",
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/generator_presets/qr_with_content_before_0170.json"
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(!old.params.contains_key("content_raw"));
    let (document, id, settings) = placed();
    let target = document.generated(id).unwrap().record.params;
    let applied = apply_params(&schema(QR), &old.params, &target).params;
    instance::change_values(&document, &settings, id, &applied).unwrap();
    let after = document.generated(id).unwrap().record;
    assert_eq!(after.params["content"]["text"], "ZQX-CODE-7731");
    assert_eq!(
        after.params["content_raw"]["on"], true,
        "Raw text, its bytes kept"
    );
}

#[test]
fn the_summary_line_of_a_qr_preset_names_the_payload_not_the_type_or_the_switch() {
    let qr = schema(QR);
    let mut current = Param::defaults(&qr);
    current.insert("content".into(), text("https://example.com").to_stored());
    let line = summary_line(&qr, &save_params(&qr, &current, true));
    assert!(line.starts_with("https://example.com"), "{line}");
    assert!(!line.contains("On") && !line.contains("URL ·"), "{line}");
    assert_eq!(
        summary_line(&qr, &save_params(&qr, &current, false)),
        "Factory values"
    );
}

// ---- the symbology switch (Frage 505 A) --------------------------------------------------------------

#[test]
fn a_code_back_from_data_matrix_is_raw_text_with_its_bytes_and_data_matrix_keeps_its_plain_row() {
    let (document, id, settings) = placed();
    set(&document, &settings, id, "content_type", &choice("email"));
    set(&document, &settings, id, "email_to", &text("a@b.de"));
    set(&document, &settings, id, "module_shape", &choice("dot"));
    instance::switch_kind(&document, &settings, id, DATA_MATRIX).unwrap();
    let matrix = document.generated(id).unwrap();
    assert_eq!(matrix.record.params["content"]["text"], "mailto:a@b.de");
    assert!(
        !matrix.record.params.contains_key("content_type"),
        "Data Matrix has no type"
    );
    let shown = view(&document, &settings, id);
    assert!(keys(&shown).contains(&"content"));
    assert!(!keys(&shown).contains(&"content_type"));
    assert!(shown.content.is_none());
    instance::switch_kind(&document, &settings, id, QR).unwrap();
    let back = document.generated(id).unwrap().record.params;
    assert_eq!(back["content"]["text"], "mailto:a@b.de");
    assert_eq!(back["content_raw"]["on"], true, "Raw text");
    assert_eq!(
        back["content_type"]["choice"], "text",
        "the type's default, not the new code's URL"
    );
    assert_eq!(back["url_address"]["text"], "");
    assert_eq!(back["module_shape"]["choice"], "dot", "the style crosses");
}

#[test]
fn a_one_dimensional_code_switched_to_qr_is_raw_text_and_back_keeps_the_plain_row() {
    let (document, id, settings) = placed();
    instance::switch_kind(&document, &settings, id, EAN13).unwrap();
    let barcode = view(&document, &settings, id);
    assert!(keys(&barcode).contains(&"content") && !keys(&barcode).contains(&"content_type"));
    instance::switch_kind(&document, &settings, id, QR).unwrap();
    assert_eq!(
        document.generated(id).unwrap().record.params["content_raw"]["on"],
        true
    );
}
