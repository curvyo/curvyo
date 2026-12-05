//! The value arm of the generated-object mechanism (ADR 0080 §6): a parameter typed or stepped
//! into a row, planned (a live preview) and written (one commit).

use curvyo_document_core::{
    CHANGE_PARAMETER_COMMIT_LABEL, Document, GeneratedRecord, GeneratedSnapshot, KEY_SUBJECT_KIND,
    KEY_SUBJECT_PARAM, NodeId, ObjectSnapshot,
};
use curvyo_extension_core::{Edit, ParamValue};

use crate::extensions::ExtensionSettings;
use crate::instance::{InstanceError, find_kind, generate, record_keeping};
use crate::instance_notice::notices;

/// The object an instance command acts on: the clone of a sketch with its own values (`0099`), or
/// a generated object (`0141`). The two arms share the field, the clamp notice and the preview;
/// each has its own storage (`adrs.md` A7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceSource {
    /// A linked clone of a sketch.
    Sketch {
        /// The clone.
        clone: NodeId,
    },
    /// A generated object.
    Generated {
        /// The object.
        node: NodeId,
    },
}

/// Sets the parameter `key` of `source` to `value` in one commit "Change parameter": for a
/// generated object the key of its schema, for a sketch clone the exposed key (`p:...` or `d:...`)
/// with a length in millimetres or an angle in degrees.
///
/// # Errors
/// As [`change_value`] for a generated object; for a sketch clone
/// [`InstanceError::NoSuchObject`], [`InstanceError::WrongValue`] or [`InstanceError::Refused`].
pub fn change_parameter(
    document: &Document,
    settings: &ExtensionSettings,
    source: InstanceSource,
    key: &str,
    value: &ParamValue,
) -> Result<Changed, InstanceError> {
    match source {
        InstanceSource::Generated { node } => change_value(document, settings, node, key, value),
        InstanceSource::Sketch { clone } => {
            let number = match value {
                ParamValue::Length(length) => length.as_mm(),
                ParamValue::Angle(degrees) => degrees.0,
                _ => return Err(InstanceError::WrongValue),
            };
            crate::instance_sketch::change(document, &[clone], key, number, false, &[])
        }
    }
}

/// What a parameter edit changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    /// The notice sentences of the values the generator clamped, the edited field's first.
    pub notices: Vec<String>,
    /// Whether a commit was written (a value equal to the stored one writes nothing).
    pub written: bool,
    /// Whether the generator answered no parts for the new values: the stored outline is the
    /// last valid one (`0144` criterion 13).
    pub refused: bool,
}

/// What setting one parameter would write: the object as stored, the rebuilt record and the
/// notices of the values the generator clamped.
#[derive(Debug, Clone, PartialEq)]
pub struct ValuePlan {
    /// The object as it is stored now.
    pub snapshot: GeneratedSnapshot,
    /// The record the generator rebuilt (the stored one when nothing changes).
    pub record: GeneratedRecord,
    /// The notice sentences of the clamps, the edited field's first.
    pub notices: Vec<String>,
    /// The words the generator gave to values at a limit that is a shape ("full round"), by
    /// parameter.
    pub states: Vec<(&'static str, &'static str)>,
    /// Whether the generator answered no parts: the record keeps the stored outline.
    pub refused: bool,
}

/// The fill the Finder colour starts as (UX notes of `0144` §3): the first stop of a gradient or
/// the plain colour.
fn finder_fill(document: &Document, id: NodeId) -> Option<curvyo_document_core::Color> {
    match document.object(id) {
        Some(ObjectSnapshot::Path(path)) => {
            let fill = &path.style.fill;
            Some(
                fill.painted_gradient()
                    .and_then(|gradient| gradient.stops.as_slice().first().map(|stop| stop.colour))
                    .unwrap_or(fill.color),
            )
        }
        _ => None,
    }
}

/// What setting the parameter `key` of the generated object `id` to `value` would give, without
/// writing: the generator clamps and derives, the outline is rebuilt. A live preview and
/// [`change_value`] share it.
///
/// # Errors
/// [`InstanceError::NoSuchObject`], [`InstanceError::UnknownKind`] or [`InstanceError::WrongValue`].
pub fn plan_value(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    key: &str,
    value: &ParamValue,
) -> Result<ValuePlan, InstanceError> {
    let snapshot = document.generated(id).ok_or(InstanceError::NoSuchObject)?;
    if crate::series::is_series(&snapshot) {
        return plan_series(document, settings, id, &[(key, value.clone())]);
    }
    let fill = finder_fill(document, id);
    plan_value_snapshot(settings, snapshot, fill, key, value)
}

/// [`ValuePlan`] of a series: the template edit run through the host's generate rule (ADR 0111
/// decision 2), nothing written.
fn plan_series(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    edits: &[(&str, ParamValue)],
) -> Result<ValuePlan, InstanceError> {
    let (snapshot, rebuilt) = crate::series::plan_template(document, settings, id, edits)
        .map_err(|error| series_error(&error))?;
    Ok(ValuePlan {
        snapshot,
        record: rebuilt.record,
        notices: rebuilt.notices,
        states: Vec::new(),
        refused: rebuilt.refused,
    })
}

fn series_error(error: &crate::series::SeriesError) -> InstanceError {
    use crate::series::SeriesError;
    match error {
        SeriesError::NoSuchObject => InstanceError::NoSuchObject,
        SeriesError::UnknownKind => InstanceError::UnknownKind,
        SeriesError::WrongValue => InstanceError::WrongValue,
        SeriesError::Clones | SeriesError::Table(_) | SeriesError::Refused => {
            InstanceError::Refused
        }
    }
}

/// A template edit of a series written in one commit.
fn change_series_template(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    edits: &[(&str, ParamValue)],
) -> Result<Changed, InstanceError> {
    let (rebuilt, written) = crate::series::change_template(
        document,
        settings,
        id,
        edits,
        CHANGE_PARAMETER_COMMIT_LABEL,
    )
    .map_err(|error| series_error(&error))?;
    Ok(Changed {
        notices: rebuilt.notices,
        written,
        refused: rebuilt.refused,
    })
}

/// [`plan_value`] for an object that is only a snapshot: the document is not read (the pending
/// object of `0151` has no node, `NodeId::NONE`). `fill` is the colour the Finder colour starts as
/// when it is switched on.
///
/// # Errors
/// [`InstanceError::UnknownKind`] or [`InstanceError::WrongValue`].
pub fn plan_value_snapshot(
    settings: &ExtensionSettings,
    snapshot: GeneratedSnapshot,
    fill: Option<curvyo_document_core::Color>,
    key: &str,
    value: &ParamValue,
) -> Result<ValuePlan, InstanceError> {
    plan_values_snapshot(settings, snapshot, fill, &[(key, value.clone())])
}

/// [`plan_value_snapshot`] for several parameters written together: the first key is the one the
/// maker edited and the `Edit::Param` the generator sees (ADR 0108 Q8, `set_generated_values`).
///
/// # Errors
/// [`InstanceError::UnknownKind`], or [`InstanceError::WrongValue`] for no edit, a key the schema
/// lacks or a value of the wrong kind.
pub fn plan_values_snapshot(
    settings: &ExtensionSettings,
    snapshot: GeneratedSnapshot,
    fill: Option<curvyo_document_core::Color>,
    edits: &[(&str, ParamValue)],
) -> Result<ValuePlan, InstanceError> {
    let (key, _) = edits.first().ok_or(InstanceError::WrongValue)?;
    let found = find_kind(settings, &snapshot.record.kind).ok_or(InstanceError::UnknownKind)?;
    let schema = found.kind.schema();
    let mut params = snapshot.record.params.clone();
    for (edited, value) in edits {
        let param = schema
            .iter()
            .find(|param| param.key == *edited)
            .ok_or(InstanceError::WrongValue)?;
        if std::mem::discriminant(&param.default) != std::mem::discriminant(value) {
            return Err(InstanceError::WrongValue);
        }
        params.insert((*edited).to_owned(), value.to_stored());
        // The Finder colour starts as the fill's colour (UX notes of `0144` §3): switching it on
        // while its colour is still the schema's black writes the fill's colour in the same step.
        if *edited == "finder_colour_on"
            && matches!(value, ParamValue::Switch(true))
            && params.get("finder_colour").is_none_or(|stored| {
                ParamValue::from_stored(stored)
                    == Some(ParamValue::Colour(curvyo_document_core::Color::BLACK))
            })
            && let Some(colour) = fill
        {
            params.insert(
                "finder_colour".to_owned(),
                ParamValue::Colour(colour).to_stored(),
            );
        }
    }
    let generated = generate(
        &found,
        &params,
        snapshot.record.seed,
        Some(Edit::Param(key)),
    )
    .ok_or(InstanceError::UnknownKind)?;
    let record = record_keeping(&snapshot.record, &generated);
    let mut notices = notices(&found.kind, &generated.clamps);
    // The reason content cannot be drawn stays under its field (`InstanceView`), not a notice.
    let drew_nothing = generated.parts.is_empty();
    let reported: Vec<_> = generated
        .warnings
        .iter()
        .filter(|warning| !crate::instance_warnings::is_row_problem(warning, drew_nothing))
        .cloned()
        .collect();
    notices.extend(crate::instance_warnings::sentences_in(
        &reported,
        crate::instance_warnings::Context::of(&generated, found.kind.label),
    ));
    Ok(ValuePlan {
        snapshot,
        record,
        notices,
        states: generated.states,
        refused: generated.parts.is_empty(),
    })
}

/// Sets the parameter `key` of the generated object `id` to `value`: the generator clamps and
/// derives, the outline is rebuilt and one commit writes record and frame.
///
/// # Errors
/// [`InstanceError::NoSuchObject`], [`InstanceError::UnknownKind`], [`InstanceError::WrongValue`]
/// or [`InstanceError::Refused`].
pub fn change_value(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    key: &str,
    value: &ParamValue,
) -> Result<Changed, InstanceError> {
    if document
        .generated(id)
        .is_some_and(|snapshot| crate::series::is_series(&snapshot))
    {
        return change_series_template(document, settings, id, &[(key, value.clone())]);
    }
    let ValuePlan {
        snapshot,
        record,
        notices,
        refused,
        ..
    } = plan_value(document, settings, id, key, value)?;
    if record == snapshot.record {
        return Ok(Changed {
            notices,
            written: false,
            refused,
        });
    }
    document
        .change_generated(
            id,
            &record,
            snapshot.frame,
            CHANGE_PARAMETER_COMMIT_LABEL,
            &[
                (KEY_SUBJECT_KIND, snapshot.record.kind.clone()),
                (KEY_SUBJECT_PARAM, key.to_owned()),
            ],
        )
        .map_err(|_| InstanceError::Refused)?;
    Ok(Changed {
        notices,
        written: true,
        refused,
    })
}

/// Sets several parameters of the generated object `id` in one commit "Change parameter": the
/// first key is the one the maker edited (the `Edit::Param` the generator sees and the subject of
/// the history step), the others are written with it (a pasted coordinate pair, a calendar zone's
/// offsets; ADR 0108 Q8).
///
/// # Errors
/// As [`change_value`].
pub fn change_several(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    edits: &[(&str, ParamValue)],
) -> Result<Changed, InstanceError> {
    let snapshot = document.generated(id).ok_or(InstanceError::NoSuchObject)?;
    if crate::series::is_series(&snapshot) {
        return change_series_template(document, settings, id, edits);
    }
    let fill = finder_fill(document, id);
    let ValuePlan {
        snapshot,
        record,
        notices,
        refused,
        ..
    } = plan_values_snapshot(settings, snapshot, fill, edits)?;
    if record == snapshot.record {
        return Ok(Changed {
            notices,
            written: false,
            refused,
        });
    }
    let first = edits.first().map_or("", |(key, _)| *key);
    document
        .change_generated(
            id,
            &record,
            snapshot.frame,
            CHANGE_PARAMETER_COMMIT_LABEL,
            &[
                (KEY_SUBJECT_KIND, snapshot.record.kind.clone()),
                (KEY_SUBJECT_PARAM, first.to_owned()),
            ],
        )
        .map_err(|_| InstanceError::Refused)?;
    Ok(Changed {
        notices,
        written: true,
        refused,
    })
}

/// Writes the whole set of stored values `params` to the generated object `id` in one commit,
/// the frame untouched (a generator preset applied, `0151` criterion 21, ADR 0105 decision 9):
/// the generation runs over the set; content the kind cannot draw keeps the last outline.
///
/// # Errors
/// [`InstanceError::NoSuchObject`], [`InstanceError::UnknownKind`] or [`InstanceError::Refused`].
pub fn change_values(
    document: &Document,
    settings: &ExtensionSettings,
    id: NodeId,
    params: &curvyo_extension_core::StoredParams,
) -> Result<Changed, InstanceError> {
    let snapshot = document.generated(id).ok_or(InstanceError::NoSuchObject)?;
    if crate::series::is_series(&snapshot) {
        let (rebuilt, written) = crate::series::change_params(
            document,
            settings,
            id,
            params,
            CHANGE_PARAMETER_COMMIT_LABEL,
        )
        .map_err(|error| series_error(&error))?;
        return Ok(Changed {
            notices: rebuilt.notices,
            written,
            refused: rebuilt.refused,
        });
    }
    let found = find_kind(settings, &snapshot.record.kind).ok_or(InstanceError::UnknownKind)?;
    let generated =
        generate(&found, params, snapshot.record.seed, None).ok_or(InstanceError::UnknownKind)?;
    let record = record_keeping(&snapshot.record, &generated);
    let notices = notices(&found.kind, &generated.clamps);
    let refused = generated.parts.is_empty();
    if record == snapshot.record {
        return Ok(Changed {
            notices,
            written: false,
            refused,
        });
    }
    document
        .change_generated(
            id,
            &record,
            snapshot.frame,
            CHANGE_PARAMETER_COMMIT_LABEL,
            &[(KEY_SUBJECT_KIND, snapshot.record.kind.clone())],
        )
        .map_err(|_| InstanceError::Refused)?;
    Ok(Changed {
        notices,
        written: true,
        refused,
    })
}
