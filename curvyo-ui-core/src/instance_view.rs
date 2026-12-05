//! The schema view of a generated object for the Properties panel: its rows with their stored
//! values, and the text-to-value conversions of a field.

use curvyo_document_core::GeneratedSnapshot;
use curvyo_extension_core::{Param, ParamKind, ParamValue, ShownWhen, StoredParams};
use serde::Serialize;
use serde_json::Value;

use crate::extensions::ExtensionSettings;
use crate::instance::{find_kind, generate};

/// One row of the Generator block as the shell draws it.
#[derive(Debug, Clone, Serialize)]
pub struct RowView {
    /// The group heading it sits under.
    pub group: &'static str,
    /// The parameter, with its kind, bounds, step and decimals.
    pub param: Param,
    /// The stored value (the default for a missing or invalid one).
    pub value: ParamValue,
    /// For an automatic parameter stored as 0: the value the generator used, drawn muted.
    pub used: Option<ParamValue>,
    /// A word for a limit that is a shape ("full round"), reported by the generator.
    pub state: Option<String>,
    /// The largest value a bound that depends on other values allows now, for the slider's end.
    pub limit: Option<ParamValue>,
    /// Why the stored value cannot be drawn ("Enter a text to encode."): a lasting line under the
    /// field while the object keeps its last geometry (`0144` criterion 13), or a note about a
    /// field that is drawn ("Not encrypted.").
    pub problem: Option<String>,
    /// How serious the problem is; `None` without one.
    pub problem_tier: Option<crate::content_problems::Tier>,
    /// A button in the problem line that writes the fix ("Use https://").
    pub problem_fix: Option<crate::content_problems::Fix>,
    /// Whether the row can be edited now: `false` while `Param.editable_when` fails (the Encoded
    /// content of a typed code is read-only with Copy).
    pub editable: bool,
}

/// One part of a generated object the Parts group lists (ADR 0082 §10, `0147` UX notes §9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartView {
    /// The part's stable key.
    pub key: String,
    /// What the row calls it ("Inner base").
    pub name: &'static str,
}

/// The name of the part `key` of a generated object of `kind` with the stored `params` (`0147`
/// UX notes §9, `0167` UX notes §9 and §13.4: a hinge box names its walls by position, which its
/// Hinge side decides); `None` for a kind whose parts cannot be detached or a key the Parts group
/// does not list.
#[must_use]
pub fn part_name(kind: &str, params: &StoredParams, key: &str) -> Option<&'static str> {
    match kind {
        ROUNDED_BOX => rounded_box_part(key),
        HINGE_BOX => hinge_box_part(hinge_side(params), key),
        _ if kind.starts_with(CODES_PREFIX) && key == "finder" => Some("Finder"),
        _ => None,
    }
}

fn rounded_box_part(key: &str) -> Option<&'static str> {
    Some(match key {
        "strip" => "Strip",
        "base" => "Inner base",
        "cover" => "Cover",
        "ring" => "Ring",
        "lid" => "Lid",
        "left" => "Left end plate",
        "right" => "Right end plate",
        "front" => "Front",
        _ => return None,
    })
}

/// The stored Hinge side of a hinge box; an absent or unknown id reads Back.
fn hinge_side(params: &StoredParams) -> &'static str {
    match params.get("hinge_side").and_then(ParamValue::from_stored) {
        Some(ParamValue::Choice(id)) if id == "left" => "left",
        Some(ParamValue::Choice(id)) if id == "right" => "right",
        Some(ParamValue::Choice(id)) if id == "front" => "front",
        _ => "back",
    }
}

/// The hinge box's part names: keys per role (`front` the catch wall, `back` the hinge wall,
/// `left` and `right` the cheek walls), names by position for the side (`0167` UX notes §13.4).
fn hinge_box_part(side: &str, key: &str) -> Option<&'static str> {
    let sideways = matches!(side, "left" | "right");
    Some(match (key, side) {
        ("lid", _) => "Lid",
        ("bottom", _) => "Bottom",
        ("ring", _) => "Seat frame",
        ("front", "back") | ("back", "front") => "Front",
        ("back", "back") | ("front", "front") => "Back",
        ("left", _) if sideways => "Front",
        ("right", _) if sideways => "Back",
        ("front", "left") | ("back", "right") | ("right", _) => "Right side",
        ("front", "right") | ("back", "left") | ("left", _) => "Left side",
        ("bearing-left", _) if sideways => "Front bearing",
        ("bearing-right", _) if sideways => "Back bearing",
        ("disc-left", _) if sideways => "Front disc",
        ("disc-right", _) if sideways => "Back disc",
        ("bearing-left", _) => "Left bearing",
        ("bearing-right", _) => "Right bearing",
        ("disc-left", _) => "Left disc",
        ("disc-right", _) => "Right disc",
        _ => return None,
    })
}

/// The kinds whose parts can be detached (`0147`, `0167`).
const ROUNDED_BOX: &str = "curvyo.generators/rounded-box";
const HINGE_BOX: &str = "curvyo.generators/hinge-box";

/// The id prefix of the codes extension, whose QR code lists its Finder part (ADR 0091 P6).
const CODES_PREFIX: &str = "curvyo.codes/";

/// What the Properties panel shows for one generated object.
#[derive(Debug, Clone, Serialize)]
pub struct InstanceView {
    /// The object.
    pub id: String,
    /// The kind's name ("Gear"), or the stored `<extension>/<kind>` for an unknown one.
    pub label: String,
    /// Whether the generator is available: an unknown or disabled kind shows no block.
    pub known: bool,
    /// The rows whose condition holds, group by group.
    pub rows: Vec<RowView>,
    /// The parts the Parts group lists, in layout order; empty for a kind that has none.
    pub parts: Vec<PartView>,
    /// The typed content of a QR code beyond its rows: the scanner line, the byte readout and the
    /// URL suggestion (`0170`); `None` for every other kind.
    pub content: Option<crate::content_problems::ContentView>,
}

/// One problem under a row.
struct RowProblem {
    param: &'static str,
    id: &'static str,
    tier: crate::content_problems::Tier,
    sentence: String,
}

/// The problems that belong under a row, one per row: the highest tier first, then the order the
/// generator named them (the content never appears in a sentence).
fn row_problems(
    generated: &curvyo_extension_core::Generated,
    label: &'static str,
) -> Vec<RowProblem> {
    let drew_nothing = generated.parts.is_empty();
    let context = crate::instance_warnings::Context::of(generated, label);
    let mut found: Vec<RowProblem> = Vec::new();
    for warning in generated
        .warnings
        .iter()
        .filter(|warning| crate::instance_warnings::is_row_problem(warning, drew_nothing))
    {
        let Some(param) = warning.param else { continue };
        let tier = crate::content_problems::tier_of(warning.id);
        if found
            .iter()
            .any(|known| known.param == param && known.tier >= tier)
        {
            continue;
        }
        let same: Vec<_> = generated
            .warnings
            .iter()
            .filter(|other| other.id == warning.id && other.param == warning.param)
            .cloned()
            .collect();
        let Some(sentence) = crate::instance_warnings::sentences_in(&same, context)
            .into_iter()
            .next()
        else {
            continue;
        };
        found.retain(|known| known.param != param);
        found.push(RowProblem {
            param,
            id: warning.id,
            tier,
            sentence,
        });
    }
    found
}

/// The parts the Parts group lists for the generation `generated` of the record `record`.
fn parts_view(
    generated: Option<&curvyo_extension_core::Generated>,
    record: &curvyo_document_core::GeneratedRecord,
) -> Vec<PartView> {
    let kind = record.kind.as_str();
    generated
        .map(|generated| {
            // A code lists its Finder alone (the Background never reaches a job); a box lists
            // its named parts, and only when there are two or more.
            let code = kind.starts_with(CODES_PREFIX);
            let listed = generated
                .parts
                .iter()
                .filter_map(|part| {
                    Some(PartView {
                        key: part.key.to_string(),
                        name: part_name(kind, &record.params, &part.key)?,
                    })
                })
                .collect::<Vec<_>>();
            (code, listed)
        })
        .filter(|(code, listed)| !listed.is_empty() && (*code || listed.len() > 1))
        .map(|(_, listed)| listed)
        .unwrap_or_default()
}

/// The block of `snapshot`: its rows with their stored values, the hidden ones left out.
#[must_use]
pub fn view(settings: &ExtensionSettings, snapshot: &GeneratedSnapshot) -> InstanceView {
    let id = snapshot.id.full_id();
    let Some(found) = find_kind(settings, &snapshot.record.kind) else {
        return InstanceView {
            id,
            label: snapshot.record.kind.clone(),
            known: false,
            rows: Vec::new(),
            parts: Vec::new(),
            content: None,
        };
    };
    let schema = found.kind.schema();
    // The generator tells what it used for automatic rows, the words of shapes and the limits.
    let read = crate::series::read_params(&snapshot.record.params, snapshot.series.as_ref());
    let generated = generate(&found, &read, snapshot.record.seed, None);
    let corners = generated.as_ref().map_or(0, |generated| {
        generated
            .marks
            .on_footprint
            .iter()
            .filter(|mark| matches!(mark, curvyo_extension_core::Mark::Corner { .. }))
            .count()
    });
    let parts = parts_view(generated.as_ref(), &snapshot.record);
    let problems = generated
        .as_ref()
        .map(|generated| row_problems(generated, found.kind.label))
        .unwrap_or_default();
    let (used, states, limits) = generated
        .map(|generated| (generated.automatic, generated.states, generated.limits))
        .unwrap_or_default();
    let rows = found
        .kind
        .groups
        .iter()
        .flat_map(|group| group.params.iter().map(|param| (group.label, param)))
        // The outline has no row (ADR 0083 §2).
        .filter(|(_, param)| !matches!(param.kind, ParamKind::Path))
        .filter(|(_, param)| {
            param.shown_when.is_none_or(|condition: ShownWhen| {
                condition.holds(&schema, &snapshot.record.params)
            })
        })
        .map(|(group, param)| RowView {
            group,
            param: param.clone(),
            value: param.read(&snapshot.record.params),
            used: used
                .iter()
                .find(|(key, _)| *key == param.key)
                .map(|(_, value)| value.clone()),
            state: states
                .iter()
                .find(|(key, _)| *key == param.key)
                .map(|(_, word)| (*word).to_owned())
                // The Corner angle says how many corners it makes (`0149` UX notes §5).
                .or_else(|| {
                    (param.key == "corner_angle").then(|| match corners {
                        0 => "no corners".to_owned(),
                        1 => "1 corner".to_owned(),
                        n => format!("{n} corners"),
                    })
                }),
            limit: limits
                .iter()
                .find(|(key, _)| *key == param.key)
                .map(|(_, value)| value.clone()),
            problem: problems
                .iter()
                .find(|problem| problem.param == param.key)
                .map(|problem| problem.sentence.clone()),
            problem_tier: problems
                .iter()
                .find(|problem| problem.param == param.key)
                .map(|problem| problem.tier),
            problem_fix: problems
                .iter()
                .find(|problem| problem.param == param.key)
                .and_then(|problem| {
                    let current = param.read(&snapshot.record.params);
                    crate::content_problems::fix_for(problem.id, current.text().unwrap_or(""))
                }),
            editable: param
                .editable_when
                .is_none_or(|condition| condition.holds(&schema, &snapshot.record.params)),
        })
        .collect();
    let content = (found.kind.id == curvyo_codes_core::QR)
        .then(|| crate::content_problems::view(&snapshot.record.params));
    InstanceView {
        id,
        label: found.kind.label.to_owned(),
        known: true,
        rows,
        parts,
        content,
    }
}

/// The `JSON` value of a typed field text for `param`: a number for a length, count or angle.
/// A fraction typed into a count rounds half up (UX notes §4).
#[must_use]
pub fn value_from_number(param: &Param, number: f64) -> Option<ParamValue> {
    if !number.is_finite() {
        return None;
    }
    match param.kind {
        ParamKind::Length { .. } => Some(ParamValue::Length(
            curvyo_document_core::Length::from_mm(number),
        )),
        ParamKind::Angle { .. } => Some(ParamValue::Angle(curvyo_extension_core::Degrees(number))),
        ParamKind::Count { .. } => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let count = (number + 0.5).floor().clamp(0.0, f64::from(u32::MAX)) as u32;
            Some(ParamValue::Count(count))
        }
        ParamKind::Percent { .. } => {
            #[allow(clippy::cast_possible_truncation)]
            let percent = (number + 0.5)
                .floor()
                .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
            Some(ParamValue::Percent(percent))
        }
        ParamKind::Ratio { .. } => Some(ParamValue::Ratio(number)),
        ParamKind::Switch
        | ParamKind::Choice { .. }
        | ParamKind::Path
        | ParamKind::Text { .. }
        | ParamKind::Entries { .. }
        | ParamKind::Font
        | ParamKind::Colour => None,
    }
}

/// The value a frontend sent as JSON (`true`, `"id"` or a number) for `param`.
#[must_use]
pub fn value_from_json(param: &Param, value: &Value) -> Option<ParamValue> {
    match (param.kind, value) {
        (ParamKind::Switch, Value::Bool(on)) => Some(ParamValue::Switch(*on)),
        (ParamKind::Choice { .. }, Value::String(id)) => Some(ParamValue::Choice(id.clone())),
        (ParamKind::Text { .. }, Value::String(text)) => Some(ParamValue::Text(text.clone())),
        // The list as the view carries it (`{ "entries": [...] }`) or as the bare array.
        (ParamKind::Entries { .. }, Value::Array(_)) => {
            ParamValue::from_stored(&serde_json::json!({ "entries": value }))
        }
        (ParamKind::Entries { .. }, Value::Object(_)) => ParamValue::from_stored(value),
        // `{ "r", "g", "b" }` as the view carries it, or `[r, g, b]`.
        (ParamKind::Colour, Value::Object(map)) => {
            let channel = |key: &str| map.get(key).cloned();
            let rgb = Value::Array(vec![channel("r")?, channel("g")?, channel("b")?]);
            ParamValue::from_stored(&serde_json::json!({ "rgb": rgb }))
        }
        (ParamKind::Colour, Value::Array(_)) => {
            ParamValue::from_stored(&serde_json::json!({ "rgb": value }))
        }
        (ParamKind::Font, Value::Null) => Some(ParamValue::Font(None)),
        (ParamKind::Font, Value::Object(_)) => {
            ParamValue::from_stored(&serde_json::json!({ "font": value }))
        }
        (_, Value::Number(number)) => value_from_number(param, number.as_f64()?),
        _ => None,
    }
}
