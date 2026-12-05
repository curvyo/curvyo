//! One row of a series built from the template, and the pre-flight of every row (ADR 0111 decisions 3, 4, 8).

use std::collections::BTreeMap;

use curvyo_extension_core::{ParamValue, StoredParams};
use sha2::{Digest, Sha256};

use super::placeholders::{Lookup, PlaceholderFault, has_braces, render};
use super::rows::{Rows, RowsError};
use super::settings::SeriesSettings;
use super::table::RowIssue;
use crate::content::{ContentType, FieldProblem, field_keys};
use crate::qr::{self, EcLevel, EncodeError};

/// The key a label problem is reported under.
pub const LABEL_KEY: &str = "series_label";
/// The most duplicates the pre-flight lists.
pub const MAX_LISTED_DUPLICATES: usize = 10;

/// A placeholder problem in the template: it blocks the whole series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateProblem {
    /// The stored key of the field, or [`LABEL_KEY`].
    pub key: &'static str,
    /// The entry of a list the text is in (1 based).
    pub entry: Option<u32>,
    /// What is wrong.
    pub fault: PlaceholderFault,
    /// The byte offset of the brace.
    pub offset: usize,
}

/// Why one row cannot be encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowError {
    /// The row of the table is unusable (a longer row, a cell over 8,192 bytes).
    Table(RowIssue),
    /// A field of the type stops the payload.
    Fields(Vec<FieldProblem>),
    /// The payload is empty.
    Empty,
    /// The payload fits no version at any level.
    TooLong {
        /// The size of the payload.
        bytes: usize,
        /// The most the template's level holds.
        limit: usize,
    },
    /// The payload needs a lower error-correction level than the template's.
    TooLongAtLevel {
        /// The template's level.
        level: EcLevel,
    },
}

/// A row ready to draw: its params with the placeholders substituted and `content` set.
#[derive(Debug, Clone)]
pub struct RowBuild {
    /// The concrete params of the row.
    pub params: StoredParams,
    /// The payload bytes.
    pub payload: String,
    /// The template's error-correction level.
    pub level: EcLevel,
    /// The smallest version that holds the payload.
    pub version: u8,
}

/// Whether a problem blocks or only warns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The row cannot be built.
    Error,
    /// The row is built; the maker should know.
    Warning,
}

/// One problem of one row, by its number (the header is row 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowProblem {
    /// The row number.
    pub row: u32,
    /// What is wrong (`long_row`, `too_long_at_level`, a field problem's id).
    pub id: &'static str,
    /// The field, when a field is to blame.
    pub key: Option<&'static str>,
    /// The entry of a list.
    pub entry: Option<u32>,
    /// A limit the value breaks.
    pub limit: Option<u32>,
    /// Error or warning.
    pub severity: Severity,
}

/// The duplicates of the series: equal payloads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Duplicates {
    /// How many rows repeat an earlier payload.
    pub count: u32,
    /// The first ten as (row, the row it repeats), row numbers.
    pub first: Vec<(u32, u32)>,
}

/// The result of the pre-flight of every row. Session state: only `rows` and the extent are stored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesCheck {
    /// The number of rows.
    pub rows: u32,
    /// The rows without an error.
    pub ok: u32,
    /// Why the series has no rows, if so.
    pub rows_error: Option<RowsError>,
    /// The placeholder problems of the template.
    pub template: Vec<TemplateProblem>,
    /// Every problem, in row order then form order.
    pub problems: Vec<RowProblem>,
    /// The row numbers with an error, in row order.
    pub error_rows: Vec<u32>,
    /// The equal payloads.
    pub duplicates: Duplicates,
    /// The smallest version of each row by index; 0 for a row with an error.
    pub versions: Vec<u8>,
    /// The index of the first row without an error.
    pub first_valid: Option<u32>,
    /// The template's error-correction level.
    pub level: Option<EcLevel>,
}

impl SeriesCheck {
    /// Whether every output may run: rows exist, the template is sound and no row has an error.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.rows_error.is_none()
            && self.template.is_empty()
            && self.error_rows.is_empty()
            && self.rows > 0
    }

    /// The lowest and the highest version of the rows that build.
    #[must_use]
    pub fn version_range(&self) -> Option<(u8, u8)> {
        let mut built = self.versions.iter().copied().filter(|v| *v > 0);
        let first = built.next()?;
        Some(built.fold((first, first), |(low, high), v| (low.min(v), high.max(v))))
    }

    /// The bytes this check keeps in memory.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.versions.capacity()
            + self.error_rows.capacity() * 4
            + self.problems.capacity() * std::mem::size_of::<RowProblem>()
            + self.template.capacity() * std::mem::size_of::<TemplateProblem>()
    }
}

/// The stored keys whose text takes placeholders: the text fields of the active content type
/// (**Proposal**: a stale placeholder in a hidden type's field is no error), in form order. A Raw
/// text code is not a template.
#[must_use]
pub fn template_keys(template: &StoredParams) -> Vec<&'static str> {
    let stored = |key: &str| template.get(key).and_then(ParamValue::from_stored);
    if matches!(stored("content_raw"), Some(ParamValue::Switch(true))) {
        return Vec::new();
    }
    let ty = match stored("content_type") {
        Some(ParamValue::Choice(id)) => ContentType::from_id(&id),
        _ => None,
    }
    .unwrap_or(ContentType::Text);
    field_keys(ty).to_vec()
}

/// What a text visitor does: sees a field's key, the entry of a list and the text; a `Some` replaces the text.
type Visit<'a> = dyn FnMut(&'static str, Option<u32>, &str) -> Option<String> + 'a;

/// Calls `visit` on every text of `keys` (and every text of an entry of a list); a `Some` replaces it.
fn rewrite(params: &StoredParams, keys: &[&'static str], visit: &mut Visit<'_>) -> StoredParams {
    let mut out = params.clone();
    for &key in keys {
        let Some(value) = params.get(key).and_then(ParamValue::from_stored) else {
            continue;
        };
        let changed = match value {
            ParamValue::Text(text) => visit(key, None, &text).map(ParamValue::Text),
            ParamValue::Entries(mut entries) => {
                let mut any = false;
                for (at, entry) in entries.iter_mut().enumerate() {
                    let number = u32::try_from(at + 1).ok();
                    for (_, text) in &mut entry.fields {
                        if let Some(done) = visit(key, number, text) {
                            *text = done;
                            any = true;
                        }
                    }
                }
                any.then_some(ParamValue::Entries(entries))
            }
            _ => None,
        };
        if let Some(changed) = changed {
            out.insert(key.to_owned(), changed.to_stored());
        }
    }
    out
}

/// The placeholder problems of the template and the label: every one blocks the series.
#[must_use]
pub fn check_template(
    template: &StoredParams,
    settings: &SeriesSettings,
    rows: &Rows,
) -> Vec<TemplateProblem> {
    let mut problems = Vec::new();
    let has_date = settings.date.is_some();
    let mut resolve = |name: &str| -> Lookup<'static> {
        if name == "date" {
            if has_date {
                Lookup::Value("".into())
            } else {
                Lookup::DateMissing
            }
        } else if rows.names().iter().any(|known| known == name) {
            Lookup::Value("".into())
        } else {
            Lookup::Unknown
        }
    };
    let mut visit = |key: &'static str, entry: Option<u32>, text: &str| {
        if let Err(problem) = render(text, &mut resolve) {
            problems.push(TemplateProblem {
                key,
                entry,
                fault: problem.fault,
                offset: problem.offset,
            });
        }
        None
    };
    rewrite(template, &template_keys(template), &mut visit);
    if let Some(label) = &settings.label {
        visit(LABEL_KEY, None, &label.text);
    }
    problems
}

/// `text` with the placeholders of the row at `index` replaced (a label or a field).
///
/// # Errors
/// The first placeholder problem.
pub fn substitute_text(
    text: &str,
    rows: &Rows,
    index: u32,
) -> Result<String, super::placeholders::PlaceholderProblem> {
    if !has_braces(text) {
        return Ok(text.to_owned());
    }
    render(text, &mut |name| rows.lookup(index, name))
}

/// Builds the rows of one template: the schema and the keys that take placeholders are read once.
pub struct Builder<'a> {
    template: &'a StoredParams,
    rows: &'a Rows,
    schema: Vec<curvyo_extension_core::Param>,
    keys: Vec<&'static str>,
}

impl<'a> Builder<'a> {
    /// A builder for `template` over `rows`.
    #[must_use]
    pub fn new(template: &'a StoredParams, rows: &'a Rows) -> Self {
        Self {
            template,
            rows,
            schema: qr::schema(),
            keys: template_keys(template),
        }
    }

    /// The params of the row at `index`: the template with its placeholders substituted, `content` the payload.
    ///
    /// # Errors
    /// [`RowError`]: the row of the table, a field of the type, or the symbol's capacity.
    pub fn row(&self, index: u32) -> Result<RowBuild, RowError> {
        let rows = self.rows;
        if let Some(issue) = rows.table().and_then(|table| {
            table
                .row_issues(rows.number(index))
                .iter()
                .find(|issue| issue.issue.is_error())
        }) {
            return Err(RowError::Table(issue.issue));
        }
        let mut failed = false;
        let mut visit = |_: &'static str, _: Option<u32>, text: &str| -> Option<String> {
            if !has_braces(text) {
                return None;
            }
            substitute_text(text, rows, index).map_or_else(
                |_| {
                    failed = true;
                    None
                },
                Some,
            )
        };
        let mut params = rewrite(self.template, &self.keys, &mut visit);
        if failed {
            // A template problem blocks the series before any row is built; a row never reaches here.
            return Err(RowError::Empty);
        }
        let (payload, level) =
            qr::series_payload(&self.schema, &params).map_err(RowError::Fields)?;
        let version = match qr::version_for(&payload, level) {
            Ok(version) => version,
            Err(EncodeError::Empty) => return Err(RowError::Empty),
            Err(EncodeError::TooLong { bytes, limit }) => {
                let lower = EcLevel::ALL
                    .into_iter()
                    .filter(|lower| *lower < level)
                    .any(|lower| qr::version_for(&payload, lower).is_ok());
                return Err(if lower {
                    RowError::TooLongAtLevel { level }
                } else {
                    RowError::TooLong { bytes, limit }
                });
            }
        };
        params.insert(
            "content".to_owned(),
            ParamValue::Text(payload.clone()).to_stored(),
        );
        Ok(RowBuild {
            params,
            payload,
            level,
            version,
        })
    }
}

/// One row, built once (see [`Builder`] for many).
///
/// # Errors
/// As [`Builder::row`].
pub fn build_row(template: &StoredParams, rows: &Rows, index: u32) -> Result<RowBuild, RowError> {
    Builder::new(template, rows).row(index)
}

fn problems_of(row: u32, error: &RowError, out: &mut Vec<RowProblem>) {
    let flat = |id, limit| RowProblem {
        row,
        id,
        key: None,
        entry: None,
        limit,
        severity: Severity::Error,
    };
    match error {
        RowError::Table(issue) => out.push(flat(issue.id(), None)),
        RowError::Fields(fields) => out.extend(fields.iter().map(|field| RowProblem {
            row,
            id: field.id,
            key: Some(field.key),
            entry: field.entry,
            limit: field.limit,
            severity: Severity::Error,
        })),
        RowError::Empty => out.push(flat("content_empty", None)),
        RowError::TooLong { limit, .. } => {
            out.push(flat("too_long", u32::try_from(*limit).ok()));
        }
        RowError::TooLongAtLevel { .. } => out.push(flat("too_long_at_level", None)),
    }
}

/// The pre-flight: every row, never stopping at the first error, keeping no geometry.
#[must_use]
pub fn preflight(template: &StoredParams, settings: &SeriesSettings, rows: &Rows) -> SeriesCheck {
    let count = rows.len();
    let mut check = SeriesCheck {
        rows: count,
        ..SeriesCheck::default()
    };
    check.template = check_template(template, settings, rows);
    if !check.template.is_empty() {
        check.versions = vec![0; count as usize];
        return check;
    }
    check.versions.reserve(count as usize);
    let mut seen: BTreeMap<[u8; 32], u32> = BTreeMap::new();
    let builder = Builder::new(template, rows);
    for index in 0..count {
        let number = rows.number(index);
        match builder.row(index) {
            Ok(built) => {
                check.ok += 1;
                check.versions.push(built.version);
                check.level = Some(built.level);
                if check.first_valid.is_none() {
                    check.first_valid = Some(index);
                }
                let hash: [u8; 32] = Sha256::digest(built.payload.as_bytes()).into();
                match seen.get(&hash) {
                    Some(first) => {
                        check.duplicates.count += 1;
                        if check.duplicates.first.len() < MAX_LISTED_DUPLICATES {
                            check.duplicates.first.push((number, *first));
                        }
                    }
                    None => {
                        seen.insert(hash, number);
                    }
                }
            }
            Err(error) => {
                check.versions.push(0);
                check.error_rows.push(number);
                problems_of(number, &error, &mut check.problems);
            }
        }
    }
    if let Some(table) = rows.table() {
        for issue in table.issues().iter().filter(|i| !i.issue.is_error()) {
            check.problems.push(RowProblem {
                row: issue.row,
                id: issue.issue.id(),
                key: None,
                entry: None,
                limit: None,
                severity: Severity::Warning,
            });
        }
        check.problems.sort_by_key(|problem| problem.row);
    }
    check
}
