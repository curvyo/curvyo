//! The values a generator preset holds and gives (ADR 0105 decisions 2 and 3,
//! `specs/0151-generator-ui-polish` criteria 19, 21, 23 and 28): the save strip, the apply
//! overlay, the update keep and the list row's summary line.
//!
//! No per-kind schema version: the read rule of ADR 0080 §2 is the only tolerance. Apply starts
//! from the new-object values and overlays every preset key the current schema knows and accepts
//! (clamped); outlines and content the preset lacks stay the target's.

use curvyo_extension_core::{Param, ParamKind, ParamValue, StoredParams};

use crate::instance_notice::shown;

/// Whether the parameter is the maker's content: the QR type, its fields and payload, the 1D data
/// (`Param.content`, ADR 0108 decision 5).
const fn is_content(param: &Param) -> bool {
    param.content
}

/// Whether the parameter is an outline: it always comes from the selected source.
const fn is_outline(param: &Param) -> bool {
    matches!(param.kind, ParamKind::Path)
}

/// Whether the schema has a content value (the Code family): the Save row then shows "Keep the
/// content" (UX notes P4.5).
#[must_use]
pub fn has_content_param(schema: &[Param]) -> bool {
    schema.iter().any(is_content)
}

/// Whether `params` holds a content value of `schema`.
#[must_use]
pub fn holds_content(schema: &[Param], params: &StoredParams) -> bool {
    schema
        .iter()
        .filter(|param| is_content(param))
        .any(|param| params.contains_key(param.key))
}

/// The values a Save stores (ADR 0105 decision 2): every value the block shows, also one equal to
/// the factory value, without any outline, and without content unless `keep_content`.
#[must_use]
pub fn save_params(schema: &[Param], current: &StoredParams, keep_content: bool) -> StoredParams {
    schema
        .iter()
        .filter(|param| !is_outline(param) && (keep_content || !is_content(param)))
        .map(|param| (param.key.to_owned(), param.read(current).to_stored()))
        .collect()
}

/// The values an Update stores (ADR 0105 decision 3): the current block values as a Save, plus
/// every key of the old record the current schema does not know, so a newer build's values
/// survive an older device.
#[must_use]
pub fn update_params(
    schema: &[Param],
    current: &StoredParams,
    old: &StoredParams,
    keep_content: bool,
) -> StoredParams {
    let mut next = save_params(schema, current, keep_content);
    for (key, value) in old {
        if !schema.iter().any(|param| param.key == key) {
            next.insert(key.clone(), value.clone());
        }
    }
    next
}

/// What applying a preset gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The target's new stored values.
    pub params: StoredParams,
    /// The labels of the preset values this build changed to fit: clamped, a choice gone, a
    /// value of another type (UX notes P3.4), in schema order.
    pub changed: Vec<(&'static str, ParamValue)>,
}

/// The values of a target after applying the preset values `preset` (ADR 0105 decision 3): the
/// new-object values, overlaid by each preset key the schema knows that reads and is accepted
/// (clamped); keys the schema lacks are ignored. Every outline and every content key the preset
/// lacks keep the value of `target` (the pending or placed object, or the session memory of a
/// Library place).
#[must_use]
pub fn apply_params(schema: &[Param], preset: &StoredParams, target: &StoredParams) -> Applied {
    let mut params = Param::defaults(schema);
    let mut changed = Vec::new();
    for param in schema {
        let keep_target =
            is_outline(param) || (is_content(param) && !preset.contains_key(param.key));
        if keep_target {
            // A target without the value keeps the new-object value already in `params`.
            if let Some(value) = target.get(param.key) {
                params.insert(param.key.to_owned(), value.clone());
            }
            continue;
        }
        let Some(stored) = preset.get(param.key) else {
            continue;
        };
        let read = ParamValue::from_stored(stored);
        if let Some(accepted) = read.clone().and_then(|value| param.accept(value)) {
            if read.as_ref() != Some(&accepted) {
                changed.push((param.label, accepted.clone()));
            }
            params.insert(param.key.to_owned(), accepted.to_stored());
        } else {
            let fallback = param
                .initial
                .clone()
                .unwrap_or_else(|| param.default.clone());
            changed.push((param.label, fallback));
        }
    }
    Applied { params, changed }
}

/// The notice of an apply that changed values to fit (UX notes P3.4), `None` when none changed:
/// "Teeth limited to 200." for one, "3 values of this preset were changed to fit." for more.
#[must_use]
pub fn changed_notice(schema: &[Param], changed: &[(&'static str, ParamValue)]) -> Option<String> {
    match changed {
        [] => None,
        [(label, value)] => {
            let param = schema.iter().find(|param| param.label == *label)?;
            Some(format!("{label} limited to {}.", value_text(param, value)))
        }
        many => Some(format!(
            "{} values of this preset were changed to fit.",
            many.len()
        )),
    }
}

/// A value as a list row's summary line says it ("3 mm", "12", "30°", "On", "Wide").
#[must_use]
pub fn value_text(param: &Param, value: &ParamValue) -> String {
    match (param.kind, value) {
        (ParamKind::Length { decimals, .. }, ParamValue::Length(length)) => {
            format!("{} mm", shown(length.as_mm(), decimals))
        }
        (ParamKind::Angle { decimals, .. }, ParamValue::Angle(degrees)) => {
            format!("{}°", shown(degrees.0, decimals))
        }
        (ParamKind::Ratio { decimals, .. }, ParamValue::Ratio(ratio)) => shown(*ratio, decimals),
        (_, ParamValue::Count(count)) => count.to_string(),
        (_, ParamValue::Percent(percent)) => format!("{percent} %"),
        (_, ParamValue::Switch(on)) => if *on { "On" } else { "Off" }.to_owned(),
        (ParamKind::Choice { options }, ParamValue::Choice(id)) => options
            .iter()
            .find(|option| option.id == id)
            .map_or_else(|| id.clone(), |option| option.label.to_owned()),
        (_, ParamValue::Text(text)) => {
            crate::share_text::cut_label(text.lines().next().unwrap_or(""), 24)
        }
        (_, ParamValue::Font(Some(font))) => font.family.clone(),
        (_, ParamValue::Font(None)) => "Included sans".to_owned(),
        (_, ParamValue::Colour(colour)) => {
            format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
        }
        _ => String::new(),
    }
}

/// The text a preset row shows for the content: the payload, but for a Wi-Fi payload only the
/// network name, never the password, and for a payment or a Bitcoin link not the IBAN or the address
/// (criterion 11b).
fn content_text(param: &Param, value: &ParamValue) -> String {
    use curvyo_codes_core::content::{Content, ContentType, read};
    if let ParamValue::Text(payload) = value {
        if let Some(Content::Wifi { ssid, .. }) = read(ContentType::Wifi, payload) {
            return crate::share_text::cut_label(&ssid, 24);
        }
        // An IBAN and an address are secrets too: the line says what the code is, not what it holds.
        if let Some(Content::Payment(transfer)) = read(ContentType::Payment, payload) {
            return crate::share_text::cut_label(&transfer.name, 24);
        }
        if read(ContentType::Crypto, payload).is_some() {
            return "Bitcoin link".to_owned();
        }
    }
    value_text(param, value)
}

/// The list row's second line (UX notes P2.4): the content first when the preset holds one,
/// then the values that differ from the new-object value in block order, at most three, " · "
/// between, then "+ 2 more"; "Factory values" when none differs.
#[must_use]
pub fn summary_line(schema: &[Param], preset: &StoredParams) -> String {
    let factory = Param::defaults(schema);
    let mut parts = Vec::new();
    // The content first: the payload (`content`) the preset holds, never the type, the Raw text
    // switch or one field of a type (a QR code's fields are shown by their payload).
    let content = schema
        .iter()
        .filter(|param| is_content(param) && matches!(param.kind, ParamKind::Text { .. }))
        .filter(|param| preset.contains_key(param.key))
        .find(|param| param.key == "content")
        .map(|param| content_text(param, &param.read(preset)))
        .filter(|text| !text.is_empty());
    parts.extend(content);
    let differing: Vec<String> = schema
        .iter()
        .filter(|param| !is_outline(param) && !is_content(param))
        .filter(|param| preset.contains_key(param.key))
        .filter(|param| param.read(preset) != param.read(&factory))
        .map(|param| format!("{} {}", param.label, value_text(param, &param.read(preset))))
        .collect();
    let room = 3usize.saturating_sub(parts.len());
    let more = differing.len().saturating_sub(room);
    parts.extend(differing.into_iter().take(room));
    if parts.is_empty() {
        return "Factory values".to_owned();
    }
    let line = parts.join(" · ");
    if more > 0 {
        format!("{line} + {more} more")
    } else {
        line
    }
}
