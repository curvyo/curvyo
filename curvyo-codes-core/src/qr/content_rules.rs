//! When the stored `content` of a QR code changes, and when it does not (ADR 0108 decision 4): the
//! one place the typed form, Raw text and the payload meet.

use curvyo_extension_core::{Edit, ParamValue, StoredParams, Warning};

use crate::content::{
    Content, ContentType, FieldProblem, Payload, automatic_name, build, field_keys, fields_of,
    normalised_birthday, normalised_date, normalised_time, read, read_exact,
};
use crate::qr::{EcLevel, EncodeError, encode};
use crate::values::Values;

/// Why the generator refuses: a field of the form stops the payload, or the payload the form gives
/// does not fit the symbol.
pub(super) enum Refusal {
    /// The problems of the fields, one warning each.
    Fields(Vec<FieldProblem>),
    /// The symbol cannot hold the payload (the capacity line under the content).
    Capacity(EncodeError),
}

impl From<Vec<FieldProblem>> for Refusal {
    fn from(problems: Vec<FieldProblem>) -> Self {
        Self::Fields(problems)
    }
}

/// The stored params with `content_raw` on when `content_type` names a type this build does not
/// have (a newer build's), so the code is Raw text with its bytes (spec S6).
pub(super) fn known_types_only(params: &StoredParams) -> std::borrow::Cow<'_, StoredParams> {
    let unknown = params
        .get("content_type")
        .and_then(ParamValue::from_stored)
        .is_some_and(|value| {
            value
                .choice()
                .is_some_and(|id| ContentType::from_id(id).is_none())
        });
    if !unknown {
        return std::borrow::Cow::Borrowed(params);
    }
    let mut raw = params.clone();
    raw.insert(
        "content_raw".to_owned(),
        ParamValue::Switch(true).to_stored(),
    );
    std::borrow::Cow::Owned(raw)
}

fn typed(values: &Values<'_>) -> ContentType {
    ContentType::from_id(&values.choice("content_type")).unwrap_or(ContentType::Text)
}

fn fields(values: &Values<'_>, ty: ContentType) -> Content {
    crate::content::content_from(ty, &|key| Some(values.value(key)))
}

fn put_fields(values: &mut Values<'_>, content: &Content) {
    for (key, value) in fields_of(content) {
        values.put(key, &value);
    }
}

/// Whether every field of `ty` is empty: a form never filled on this code.
fn is_fresh(values: &Values<'_>, ty: ContentType) -> bool {
    fields_of(&fields(values, ty))
        .iter()
        .all(|(_, value)| match value {
            ParamValue::Text(text) => text.is_empty(),
            ParamValue::Entries(entries) => entries.is_empty(),
            _ => true,
        })
}

/// Applies the rules for `edit` to `values`: the notes of a build that draws, or the problems that
/// make the generator refuse (it then keeps the last valid payload).
pub(super) fn settle(
    values: &mut Values<'_>,
    edit: Option<Edit<'_>>,
) -> Result<Vec<FieldProblem>, Refusal> {
    let ty = typed(values);
    let raw = values.switch("content_raw");
    if let Some(Edit::Param(key)) = edit {
        if key == "content" {
            return Ok(edit_raw(values, ty, raw));
        }
        if key == "content_type" || field_keys(ty).contains(&key) {
            write_back(values, key);
            return rebuild(values, ty, key == "content_type");
        }
    }
    if raw {
        return Ok(Vec::new());
    }
    // Any other generation draws the stored content; the form is checked all the same, so a field
    // left invalid keeps its line and its last valid outline.
    let Payload { text, notes } = build(&fields(values, ty))?;
    if text == values.text("content") {
        return Ok(notes);
    }
    // The fields give other bytes than the stored ones. A payload the symbol cannot hold is the
    // refusal of the edit that wrote the fields, which stays (its capacity line, the last valid
    // code); one that fits is drift (a preset, a newer serializer): the stored bytes win.
    let level = EcLevel::from_id(&values.choice("ec")).unwrap_or(EcLevel::M);
    if let Err(error @ EncodeError::TooLong { .. }) = encode(&text, level) {
        return Err(Refusal::Capacity(error));
    }
    values.put("content_raw", &ParamValue::Switch(true));
    Ok(Vec::new())
}

/// The fields that do not keep what was typed: a date or a time is written back as ISO text
/// (`1980-05-17`, `17:00`) when it reads (criterion 19, UX notes 3.1).
fn write_back(values: &mut Values<'_>, key: &str) {
    let typed = values.text(key);
    let found = match key {
        "contact_birthday" => normalised_birthday(&typed),
        "calendar_start_date" | "calendar_end_date" | "product_expiry" => normalised_date(&typed),
        "calendar_start_time" | "calendar_end_time" => normalised_time(&typed),
        _ => None,
    };
    if let Some(text) = found {
        values.put(key, &ParamValue::Text(text));
    }
}

/// A type pick or a field edit: the form is the truth, `content` follows it.
fn rebuild(
    values: &mut Values<'_>,
    ty: ContentType,
    type_picked: bool,
) -> Result<Vec<FieldProblem>, Refusal> {
    values.put("content_raw", &ParamValue::Switch(false));
    if type_picked && is_fresh(values, ty) {
        let stored = values.text("content");
        if let Some(found) = read(ty, &stored) {
            put_fields(values, &found);
        }
    }
    let payload = build(&fields(values, ty))?;
    values.put("content", &ParamValue::Text(payload.text));
    Ok(payload.notes)
}

/// An edit of `content`: Raw text stays Raw text; a typed code keeps its type when the type reads
/// the new bytes back exactly, else it becomes Raw text with its fields kept (Frage 503 A).
fn edit_raw(values: &mut Values<'_>, ty: ContentType, raw: bool) -> Vec<FieldProblem> {
    if raw {
        return Vec::new();
    }
    let typed_bytes = values.text("content");
    if let Some(found) = read_exact(ty, &typed_bytes) {
        put_fields(values, &found);
        build(&found)
            .map(|payload| payload.notes)
            .unwrap_or_default()
    } else {
        values.put("content_raw", &ParamValue::Switch(true));
        Vec::new()
    }
}

/// The payload the form (or Raw text) gives, without touching the values.
pub(super) fn payload_of(values: &Values<'_>) -> Result<String, Vec<FieldProblem>> {
    if values.switch("content_raw") {
        return Ok(values.text("content"));
    }
    build(&fields(values, typed(values))).map(|payload| payload.text)
}

/// The warning a field problem becomes: the host words it.
pub(super) fn warning(problem: &FieldProblem) -> Warning {
    Warning {
        id: problem.id,
        pieces: problem.entry.into_iter().collect(),
        value: None,
        limit: problem.limit.map(ParamValue::Count),
        param: Some(problem.key),
        subject: problem.subject,
    }
}

/// The version above which a card gets the info line "Large codes need big, sharp modules"
/// (criterion 23; the threshold is a **Proposal** the architect may move).
const LARGE_VERSION: usize = 15;

/// The info about a large card: a typed Contact whose symbol is over version 15.
pub(super) fn large_code(values: &Values<'_>, version: usize) -> Option<FieldProblem> {
    let card = typed(values) == ContentType::Contact && !values.switch("content_raw");
    (card && version > LARGE_VERSION).then(|| FieldProblem::new("content", "contact_large"))
}

/// The formatted name the Contact form derives while its own field is empty (criterion 16): the
/// value the row shows muted, never stored.
pub(super) fn automatic(values: &Values<'_>) -> Vec<(&'static str, ParamValue)> {
    if typed(values) != ContentType::Contact || values.switch("content_raw") {
        return Vec::new();
    }
    match fields(values, ContentType::Contact) {
        Content::Contact(card) if card.formatted.trim().is_empty() => {
            vec![("contact_formatted", ParamValue::Text(automatic_name(&card)))]
        }
        _ => Vec::new(),
    }
}

/// The note about a payment code whose error correction is not M (EPC069-12 asks for M): the level
/// is never changed by itself (criterion 40, S7); the sentence has the fix "Set to M".
pub(super) fn payment_level(values: &Values<'_>, level: EcLevel) -> Option<FieldProblem> {
    let payment = typed(values) == ContentType::Payment && !values.switch("content_raw");
    (payment && level != EcLevel::M).then(|| FieldProblem::new("content", "payment_ec"))
}
