//! The series of a QR code as the session serves it (`specs/0170-qr-studio` slice 5, ADR 0111, UX notes
//! section 16): the Data and Layout groups' JSON, the edits (one step each, "QR series: Field"),
//! the table load, the Batch preview and Convert to paths. The pre-flight, the encode cache and the
//! stepper are session state of the selected code; nothing here is stored but through the commands of
//! `curvyo_ui_core::series`.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use curvyo_codes_core::batch::series::{RowProblem, Severity};
use curvyo_codes_core::batch::{Delimiter, RowsError, SizeRule, Source, TableFault};
use curvyo_document_core::{
    GeneratedRecord, GeneratedSnapshot, NodeId, ObjectSnapshot, PathSnapshot, ViewTransform,
};
use curvyo_extension_core::Warning;
use curvyo_ui_core::series::{self, EncodeCache, SeriesEdit, SeriesError, SeriesView};
use serde_json::{Value, json};

use crate::session::Session;

/// How many row problems the Data group lists before "and N more".
const LISTED_PROBLEMS: usize = 5;

/// What the session keeps of the series of the selected code.
#[derive(Default)]
pub(in crate::session) struct SeriesSession {
    /// The view of each series asked for, by the key of everything it is made from.
    views: RefCell<std::collections::HashMap<NodeId, (String, Arc<SeriesView>)>>,
    /// The encoded cells, by row key; the canvas and the preview strip read it.
    cache: RefCell<EncodeCache>,
    /// The row the stepper shows (1 based number) for the object it was set for.
    step: Cell<Option<(NodeId, u32)>>,
}

impl std::fmt::Debug for SeriesSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeriesSession").finish_non_exhaustive()
    }
}

impl SeriesSession {
    /// How many cells were encoded since the session started (a test reads it).
    pub(in crate::session) fn encodes(&self) -> u64 {
        self.cache.borrow().encodes
    }

    /// The bytes the encode cache holds.
    pub(in crate::session) fn cache_bytes(&self) -> usize {
        self.cache.borrow().bytes()
    }
}

fn mm(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

impl Session {
    /// The key everything a series' view is made from.
    fn series_key(snapshot: &GeneratedSnapshot) -> String {
        format!(
            "{}|{}",
            Value::Object(snapshot.record.params.clone()),
            snapshot
                .series
                .as_ref()
                .map_or(Value::Null, |s| Value::Object(s.clone()))
        )
    }

    /// The view of the series `id` (its rows, pre-flight and grid), worked out again only when
    /// something it depends on changed; `None` for a code that is no series.
    pub(in crate::session) fn series_view(&self, id: NodeId) -> Option<Arc<SeriesView>> {
        let snapshot = self.document.generated(id)?;
        if !series::is_series(&snapshot) {
            return None;
        }
        let key = Self::series_key(&snapshot);
        if let Some((held, view)) = self.generators.series.views.borrow().get(&id)
            && *held == key
        {
            return Some(Arc::clone(view));
        }
        let settings = series::settings_of(&snapshot);
        let bytes = series::table_bytes(&self.document, &settings);
        let view = Arc::new(SeriesView::build(&snapshot, bytes.as_deref()));
        self.generators
            .series
            .views
            .borrow_mut()
            .insert(id, (key, Arc::clone(&view)));
        Some(view)
    }

    /// The sentence of a template problem ("Unknown placeholder {prodcut}.").
    fn template_sentence(
        problem: &curvyo_codes_core::batch::series::TemplateProblem,
        template: &str,
    ) -> String {
        use curvyo_codes_core::batch::placeholders::PlaceholderFault;
        match problem.fault {
            PlaceholderFault::Unclosed => "A { is not closed.".to_owned(),
            PlaceholderFault::LoneBrace => "A } needs another } to write one.".to_owned(),
            PlaceholderFault::Empty => "Empty placeholder {}.".to_owned(),
            PlaceholderFault::DateMissing => "Enter a date for {date}.".to_owned(),
            PlaceholderFault::Unknown => {
                let name: String = template
                    .get(problem.offset..)
                    .and_then(|rest| rest.strip_prefix('{'))
                    .and_then(|rest| rest.split('}').next())
                    .unwrap_or_default()
                    .chars()
                    .take(64)
                    .collect();
                format!("Unknown placeholder {{{name}}}.")
            }
        }
    }

    /// The sentence of a row problem ("Row 17, Given name: ...").
    fn row_sentence(&self, view: &SeriesView, problem: &RowProblem) -> String {
        let field = problem
            .key
            .and_then(|key| {
                curvyo_ui_core::instance::find_kind(&self.manufacturing.extensions, series::QR_KIND)
                    .and_then(|found| {
                        found
                            .kind
                            .params()
                            .find(|param| param.key == key)
                            .map(|param| param.label)
                    })
            })
            .map(str::to_owned);
        let reason = match problem.id {
            "long_row" => "has more cells than the header".to_owned(),
            "short_row" => "has fewer cells than the header; the rest read as empty".to_owned(),
            "cell_too_long" => "has a cell over 8,192 bytes".to_owned(),
            "too_long_at_level" => {
                let level = view
                    .check
                    .level
                    .map_or('M', curvyo_codes_core::EcLevel::letter);
                format!("too long for error correction {level}")
            }
            "too_long" => "too long for any QR code".to_owned(),
            "content_empty" => "nothing to encode".to_owned(),
            id => {
                let warning = Warning {
                    id,
                    pieces: problem.entry.into_iter().collect(),
                    value: None,
                    limit: problem.limit.map(curvyo_extension_core::ParamValue::Count),
                    param: problem.key,
                    subject: None,
                };
                curvyo_ui_core::content_problems::sentence(&[&warning])
                    .unwrap_or_else(|| id.replace('_', " "))
            }
        };
        match field {
            Some(field) => format!("Row {}, {field}: {reason}", problem.row),
            None => format!("Row {} {reason}", problem.row),
        }
    }

    /// The Data and Layout groups of the QR code `id` as JSON, for the Generator block.
    pub(in crate::session) fn series_json(
        &self,
        id: NodeId,
        snapshot: &GeneratedSnapshot,
    ) -> Value {
        if snapshot.record.kind != series::QR_KIND {
            return Value::Null;
        }
        let settings = series::settings_of(snapshot);
        let mut out = json!({
            "source": settings.source.id(),
            "date": settings.date,
            "has_register": snapshot.series.is_some(),
            "id": id.full_id(),
        });
        let Some(view) = self.series_view(id) else {
            return out;
        };
        out["counter"] = Self::counter_json(&settings, &view);
        out["table"] = Self::table_json(&settings, &view);
        out["names"] = json!(
            view.rows
                .as_ref()
                .map(curvyo_codes_core::batch::Rows::names)
                .unwrap_or_default()
        );
        out["template_problems"] = Value::Array(
            view.check
                .template
                .iter()
                .map(|problem| {
                    let text = match problem.key {
                        series::LABEL_FIELD => settings.label.as_ref().map(|l| l.text.clone()),
                        key => match snapshot
                            .record
                            .params
                            .get(key)
                            .and_then(curvyo_extension_core::ParamValue::from_stored)
                        {
                            Some(curvyo_extension_core::ParamValue::Text(text)) => Some(text),
                            Some(curvyo_extension_core::ParamValue::Entries(entries)) => problem
                                .entry
                                .and_then(|n| entries.get(n as usize - 1))
                                .and_then(|entry| {
                                    entry
                                        .fields
                                        .iter()
                                        .find_map(|(_, t)| t.contains('{').then(|| t.clone()))
                                }),
                            _ => None,
                        },
                    }
                    .unwrap_or_default();
                    json!({
                        "key": problem.key,
                        "entry": problem.entry,
                        "sentence": Self::template_sentence(problem, &text),
                    })
                })
                .collect(),
        );
        out["summary"] = self.summary_json(&view);
        out["blocked"] = view.refusal().map_or(Value::Null, Value::from);
        out["size"] = Self::size_json(&settings, &view);
        out["layout"] = self.layout_json(&settings, &view);
        out["preview"] = self.preview_json(id, &view);
        out
    }

    fn counter_json(
        settings: &curvyo_codes_core::batch::SeriesSettings,
        view: &SeriesView,
    ) -> Value {
        use curvyo_codes_core::batch::CounterError;
        let counter = &settings.counter;
        let error = match counter.count() {
            Ok(_) => None,
            Err(CounterError::StepZero) => Some("Step 0 makes no series.".to_owned()),
            Err(CounterError::StartBeyondEnd) => {
                Some("Start is beyond End for this Step.".to_owned())
            }
            Err(CounterError::TooMany { limit }) => Some(format!(
                "More than {}: at most {} in one series.",
                "10,000 codes",
                group(u64::from(limit))
            )),
            Err(CounterError::OutOfRange(name)) => {
                Some(format!("{name} is beyond plus or minus 10^15."))
            }
            Err(CounterError::DigitsTooMany) => Some("Digits are 0 to 18.".to_owned()),
            Err(CounterError::PrefixTooLong) => Some("Prefix is longer than 64 bytes.".to_owned()),
            Err(CounterError::SuffixTooLong) => Some("Suffix is longer than 64 bytes.".to_owned()),
        };
        let line = counter.count().ok().map(|count| {
            format!(
                "{} codes: {} to {}",
                group(u64::from(count)),
                counter.value(0),
                counter.value(count - 1)
            )
        });
        let _ = view;
        json!({
            "start": counter.start, "end": counter.end, "step": counter.step, "digits": counter.digits,
            "prefix": counter.prefix, "suffix": counter.suffix, "line": line, "error": error,
        })
    }

    fn table_json(settings: &curvyo_codes_core::batch::SeriesSettings, view: &SeriesView) -> Value {
        let Some(table_ref) = &settings.table else {
            return Value::Null;
        };
        let missing = matches!(view.rows, Err(RowsError::TableMissing));
        let table = view.rows.as_ref().ok().and_then(|rows| rows.table());
        let delimiter = table.map(|table| match table.delimiter() {
            Delimiter::Tab => "tab-separated",
            Delimiter::Semicolon => "semicolon-separated",
            Delimiter::Comma => "comma-separated",
            Delimiter::None => "one column",
        });
        let columns: Vec<Value> = table
            .map(|table| {
                table
                    .header()
                    .enumerate()
                    .map(|(at, name)| {
                        let sample = table
                            .row(0)
                            .map(|row| row.cell(at).chars().take(24).collect::<String>());
                        json!({"name": name, "sample": sample})
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "name": table_ref.name,
            "missing": missing,
            "rows": view.check.rows,
            "columns": columns,
            "delimiter": delimiter,
        })
    }

    fn summary_json(&self, view: &SeriesView) -> Value {
        let check = &view.check;
        let text = if check.rows_error.is_some() || check.rows == 0 {
            "No rows.".to_owned()
        } else if check.ok == check.rows {
            format!("{} rows OK.", group(u64::from(check.rows)))
        } else {
            format!(
                "{} of {} rows OK, {} with errors.",
                group(u64::from(check.ok)),
                group(u64::from(check.rows)),
                group(u64::from(check.rows - check.ok))
            )
        };
        let errors: Vec<&RowProblem> = check
            .problems
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .collect();
        let listed: Vec<Value> = errors
            .iter()
            .take(LISTED_PROBLEMS)
            .map(|problem| json!({"row": problem.row, "text": self.row_sentence(view, problem)}))
            .collect();
        let shorts: Vec<String> = check
            .problems
            .iter()
            .filter(|p| p.severity == Severity::Warning)
            .take(LISTED_PROBLEMS)
            .map(|p| {
                format!(
                    "Row {} has fewer cells than the header; the rest read as empty.",
                    p.row
                )
            })
            .collect();
        let duplicates = (check.duplicates.count > 0).then(|| {
            let pairs: Vec<String> = check
                .duplicates
                .first
                .iter()
                .map(|(row, first)| format!("{row} = {first}"))
                .collect();
            format!(
                "{} {} an earlier payload: {}.",
                check.duplicates.count,
                if check.duplicates.count == 1 {
                    "row repeats"
                } else {
                    "rows repeat"
                },
                pairs.join(", ")
            )
        });
        json!({
            "rows": check.rows, "ok": check.ok, "all_ok": check.ok == check.rows && check.rows > 0,
            "text": text,
            "problems": listed,
            "more": errors.len().saturating_sub(LISTED_PROBLEMS),
            "short_rows": shorts,
            "duplicates": duplicates,
            "versions": check.version_range().map(|(low, high)| if low == high {
                format!("Rows need QR version {low}.")
            } else {
                format!("Rows need QR versions {low} to {high}.")
            }),
        })
    }

    fn size_json(settings: &curvyo_codes_core::batch::SeriesSettings, view: &SeriesView) -> Value {
        let side = |version: u8| {
            mm(curvyo_codes_core::batch::layout::symbol_side(version, view.module_mm, 0) - 0.0)
        };
        let range = view.check.version_range();
        let line = range.map(|(low, high)| {
            let width = |version: u8| mm(f64::from(17 + 4 * u32::from(version)) * view.module_mm);
            let _ = side;
            match (settings.size, low == high) {
                (SizeRule::Largest, _) | (_, true) => {
                    format!("All codes {:.1} mm (version {high}).", width(high))
                }
                (SizeRule::Own, false) => format!(
                    "Codes {:.1} to {:.1} mm (versions {low} to {high}).",
                    width(low),
                    width(high)
                ),
            }
        });
        json!({"rule": settings.size.id(), "line": line, "width": mm(f64::from(17 + 4 * u32::from(view.plan.largest)) * view.module_mm)})
    }

    fn layout_json(
        &self,
        settings: &curvyo_codes_core::batch::SeriesSettings,
        view: &SeriesView,
    ) -> Value {
        let page = self.active_page();
        let label = settings.label.as_ref();
        let width_of = |index: u32| {
            label.map_or(0.0, |label| {
                let table = curvyo_ui_core::code_glyphs::glyphs_for(label.font.as_ref());
                table.map_or(0.0, |table| {
                    view.label_text(index)
                        .chars()
                        .filter_map(|ch| table.glyphs.get(&ch))
                        .map(|glyph| glyph.advance.as_mm() * label.size_mm)
                        .sum()
                })
            })
        };
        let fit = view
            .plan
            .fit(page.size.width.as_mm(), page.size.height.as_mm(), &width_of);
        let warning = (fit < view.plan.count()).then(|| {
            format!(
                "Only {} of {} codes fit on the page.",
                group(u64::from(fit)),
                group(u64::from(view.plan.count()))
            )
        });
        json!({
            "columns": settings.layout.columns,
            "rows": view.plan.rows,
            "pitch_x": mm(view.plan.pitch.0), "pitch_y": mm(view.plan.pitch.1),
            "pitch_x_auto": settings.layout.pitch_x.is_none(), "pitch_y_auto": settings.layout.pitch_y.is_none(),
            "label": label.map(|label| json!({"text": label.text, "font": label.font, "size": label.size_mm})),
            "fit_warning": warning,
        })
    }

    /// The Batch preview: rows 1, `(n + 1) div 2`, n and up to three rows with an error, de-duplicated,
    /// each with its row number and payload (UX notes 16.7), and the row the stepper shows.
    fn preview_json(&self, id: NodeId, view: &SeriesView) -> Value {
        let check = &view.check;
        let Ok(rows) = &view.rows else {
            return json!({"cells": [], "shown": null});
        };
        let count = rows.len();
        if count == 0 {
            return json!({"cells": [], "shown": null});
        }
        // The middle row is (n + 1) div 2, 1 based.
        let mut indexes: Vec<u32> = vec![0, count.div_ceil(2) - 1, count - 1];
        let errors = check
            .error_rows
            .iter()
            .take(3)
            .filter_map(|number| rows.index_of(*number));
        indexes.extend(errors);
        let mut seen = std::collections::BTreeSet::new();
        indexes.retain(|index| seen.insert(*index));
        indexes.sort_unstable();
        let cells: Vec<Value> = indexes
            .iter()
            .map(|index| self.cell_json(view, *index))
            .collect();
        let shown = self
            .generators
            .series
            .step
            .get()
            .filter(|(held, _)| *held == id)
            .map(|(_, number)| number);
        let shown_row = shown
            .and_then(|number| rows.index_of(number))
            .map(|index| self.cell_json(view, index));
        json!({"cells": cells, "shown": shown_row, "count": count})
    }

    /// One row for the strip or the stepper: its number, caption, path data and payload.
    fn cell_json(&self, view: &SeriesView, index: u32) -> Value {
        let Ok(rows) = &view.rows else {
            return Value::Null;
        };
        let number = rows.number(index);
        let built = curvyo_codes_core::batch::series::build_row(&view.template, rows, index);
        match built {
            Ok(built) => {
                let tile = self
                    .generators
                    .series
                    .cache
                    .borrow_mut()
                    .cell(view, index)
                    .ok()
                    .and_then(|record| curvyo_ui_core::instance_preview::ghost_tile(&record));
                // The payload of a sensitive code is masked as the Encoded content is (criterion 11b).
                let sensitive = curvyo_ui_core::content_problems::is_sensitive(&built.params);
                let masked = curvyo_ui_core::content_problems::view(&built.params).masked;
                let payload = json!({
                    "text": if sensitive { Value::Null } else { Value::from(built.payload.clone()) },
                    "masked": masked,
                    "bytes": built.payload.len(),
                    "version": built.version,
                });
                json!({
                    "row": number, "error": false, "d": tile.as_ref().map(|t| t.d.clone()),
                    "width": tile.as_ref().map(|t| t.width), "height": tile.as_ref().map(|t| t.height),
                    "payload": payload,
                })
            }
            Err(error) => {
                let mut problems = Vec::new();
                let sentence = view
                    .check
                    .problems
                    .iter()
                    .filter(|problem| problem.row == number && problem.severity == Severity::Error)
                    .map(|problem| self.row_sentence(view, problem))
                    .collect::<Vec<_>>();
                problems.extend(sentence);
                let _ = error;
                json!({"row": number, "error": true, "d": null, "payload": null, "sentence": problems.first()})
            }
        }
    }

    /// Sets the row the stepper shows (a row number); the strip's chosen cell and the stepper follow.
    pub fn set_series_preview_row(&mut self, number: u32) -> bool {
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return false;
        };
        let Some(view) = self.series_view(id) else {
            return false;
        };
        let known = view
            .rows
            .as_ref()
            .ok()
            .and_then(|rows| rows.index_of(number))
            .is_some();
        if known {
            self.generators.series.step.set(Some((id, number)));
        }
        known
    }

    /// One edit of the series of the selected code, `field` one of the stored names (`source`,
    /// `counter_start`, `date`, `size`, `columns`, `pitch_x`, `label_text`, ...) and `value` JSON; one
    /// step "QR series: Field". Answers `{written, notices}` or `{error: "..."}` with the sentence.
    pub fn set_series_value(&mut self, field: &str, value: &str) -> String {
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return json!({"error": "no generated object"}).to_string();
        };
        let Ok(parsed) = serde_json::from_str::<Value>(value) else {
            return json!({"error": "not a value"}).to_string();
        };
        let Some(edit) = Self::series_edit_of(field, &parsed) else {
            return json!({"error": "not a value"}).to_string();
        };
        self.apply_series_edit(id, &edit)
    }

    /// The face a JSON `{family, style, face_hash, face_index}` names; `null` is the included sans.
    fn font_of(value: &Value) -> Option<curvyo_document_core::FontRef> {
        let map = value.as_object()?;
        let text = |key: &str| map.get(key)?.as_str().map(str::to_owned);
        Some(curvyo_document_core::FontRef {
            family: text("family")?,
            style: text("style")?,
            face_hash: text("face_hash")?,
            face_index: u32::try_from(map.get("face_index")?.as_u64()?).ok()?,
            kind: curvyo_document_core::FontKind::Outline,
        })
    }

    fn series_edit_of(field: &str, value: &Value) -> Option<SeriesEdit> {
        let int = || value.as_i64();
        let text = || value.as_str().map(str::to_owned);
        Some(match field {
            "source" => SeriesEdit::Source(match value.as_str()? {
                "none" => Source::None,
                "counter" => Source::Counter,
                "table" => Source::Table,
                _ => return None,
            }),
            "counter_start" => SeriesEdit::CounterStart(int()?),
            "counter_end" => SeriesEdit::CounterEnd(int()?),
            "counter_step" => SeriesEdit::CounterStep(int()?),
            "counter_digits" => SeriesEdit::CounterDigits(u32::try_from(int()?).ok()?),
            "counter_prefix" => SeriesEdit::CounterPrefix(text()?),
            "counter_suffix" => SeriesEdit::CounterSuffix(text()?),
            "date" => SeriesEdit::Date(if value.is_null() {
                None
            } else {
                Some(text().filter(|t| !t.is_empty())).flatten()
            }),
            "size" => SeriesEdit::Size(match value.as_str()? {
                "largest" => SizeRule::Largest,
                "own" => SizeRule::Own,
                _ => return None,
            }),
            "columns" => SeriesEdit::Columns(u32::try_from(int()?).ok()?),
            "pitch_x" => SeriesEdit::PitchX(value.as_f64().filter(|p| *p > 0.0)),
            "pitch_y" => SeriesEdit::PitchY(value.as_f64().filter(|p| *p > 0.0)),
            "label_on" => SeriesEdit::LabelOn(value.as_bool()?),
            "label_text" => SeriesEdit::LabelText(text()?),
            "label_size" => SeriesEdit::LabelSize(value.as_f64()?),
            "label_font" => SeriesEdit::LabelFont(Self::font_of(value)),
            _ => return None,
        })
    }

    /// Loads (or reloads) the table the shell read from a file, one step "QR series: Load table" or
    /// "Reload table". Answers like [`Session::set_series_value`]; a file-level fault answers `{error}`
    /// with its sentence and keeps the previous table.
    pub fn load_series_table(&mut self, name: &str, bytes: &[u8], reload: bool) -> String {
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return json!({"error": "no generated object"}).to_string();
        };
        let edit = SeriesEdit::LoadTable {
            name: name.to_owned(),
            bytes: bytes.to_vec(),
            reload,
        };
        self.apply_series_edit(id, &edit)
    }

    fn apply_series_edit(&mut self, id: NodeId, edit: &SeriesEdit) -> String {
        let step = format!("QR series: {}", edit.field());
        let outcome = self.recording_named_guarded(Some(step), |this| {
            Some(series::apply(
                &this.document,
                &this.manufacturing.extensions,
                id,
                edit,
            ))
        });
        match outcome {
            Some(Ok(changed)) => {
                self.generators.series.step.set(None);
                self.remember_generated(id);
                json!({"written": changed.written, "notices": changed.notices}).to_string()
            }
            Some(Err(error)) => json!({"error": Self::series_error_sentence(&error)}).to_string(),
            None => json!({"error": "refused"}).to_string(),
        }
    }

    /// The sentence of a refused series edit.
    fn series_error_sentence(error: &SeriesError) -> String {
        match error {
            SeriesError::Table(table) => {
                let at = match (table.row, table.column) {
                    (Some(row), Some(column)) => format!("Row {row}, column {column}: "),
                    (Some(row), None) => format!("Row {row}: "),
                    _ => String::new(),
                };
                match table.fault {
                    TableFault::TooLarge => "Larger than 5,000,000 bytes.".to_owned(),
                    TableFault::NotUtf8 => "Save the table as UTF-8.".to_owned(),
                    TableFault::NoHeader => "The table has no header row.".to_owned(),
                    TableFault::HeaderEmpty => "The header has an empty column name.".to_owned(),
                    TableFault::HeaderDuplicate => "Column name used twice.".to_owned(),
                    TableFault::HeaderReserved => {
                        "Column names serial and date are reserved.".to_owned()
                    }
                    TableFault::HeaderBadName => {
                        "A column name has a brace, a control character or is too long.".to_owned()
                    }
                    TableFault::TooManyRows => "More than 10,000 rows.".to_owned(),
                    TableFault::TextAfterQuote => format!("{at}text after the closing quote."),
                    TableFault::QuoteInField => format!("{at}a quote inside an unquoted field."),
                    TableFault::UnterminatedQuote => format!("{at}the quote is not closed."),
                }
            }
            other => other.to_string(),
        }
    }

    /// Convert to paths of the selected series, one step "QR series: Convert to paths"; answers
    /// `{converted: true}` or `{error: sentence}`.
    pub fn convert_selected_series(&mut self) -> String {
        match self.convert_series_step() {
            Ok(()) => json!({"converted": true}).to_string(),
            Err(text) => json!({"error": text}).to_string(),
        }
    }

    /// The step behind [`Session::convert_selected_series`] and the Object to path command: the
    /// sentence of the refusal when the series cannot convert.
    pub(in crate::session) fn convert_series_step(&mut self) -> Result<(), String> {
        let selected = self.selected_generated();
        let [id] = selected[..] else {
            return Err("no generated object".to_owned());
        };
        let mut refusal = None;
        let done =
            self.recording_named_guarded(Some("QR series: Convert to paths".to_owned()), |this| {
                let mut minter =
                    std::mem::replace(&mut this.minter, curvyo_ui_core::AnchorIdMinter::new(0));
                let extensions = this.manufacturing.extensions.clone();
                let result = this.document.batch("convert_series", |document| {
                    series::convert_series(document, &extensions, &mut minter, id)
                });
                this.minter = minter;
                match result {
                    Ok(()) => true,
                    Err(series::ConvertRefusal::Text(text)) => {
                        refusal = Some(text);
                        false
                    }
                }
            });
        if done {
            let leaves = self.document.leaves_of(id);
            self.selection.set(&leaves);
            Ok(())
        } else {
            Err(refusal.unwrap_or_else(|| "refused".to_owned()))
        }
    }

    /// Whether the selection holds a QR series (its register is on): the commands that act on the
    /// stored code refuse.
    pub(in crate::session) fn selection_has_series(&self) -> bool {
        self.selection.ids().iter().any(|id| {
            self.document
                .generated_series(*id)
                .and_then(|series| {
                    series
                        .get("source")
                        .and_then(Value::as_str)
                        .map(|source| source != "none")
                })
                .unwrap_or(false)
        })
    }

    /// Whether any object of the document is a QR series.
    pub(in crate::session) fn series_in_document(&self) -> bool {
        self.object_read().objects.iter().any(
            |object| matches!(object, ObjectSnapshot::Path(path) if path.series_extent.is_some()),
        )
    }

    /// How many cells were encoded since the session started.
    #[must_use]
    pub fn series_encodes(&self) -> u64 {
        self.generators.series.encodes()
    }

    /// The bytes the encode cache holds.
    #[must_use]
    pub fn series_cache_bytes(&self) -> usize {
        self.generators.series.cache_bytes()
    }

    /// Whether the selected code is a series (the shell hides Edit raw and Symbology).
    #[must_use]
    pub fn selected_is_series(&self) -> bool {
        matches!(&self.selected_generated()[..], [id] if self.series_view(*id).is_some())
    }
}

/// How many cells a frame may encode before the rest of the viewport draws as flat squares (they fill
/// in over the next frames, nothing flickers back to blank).
const ENCODES_PER_FRAME: u64 = 150;

/// A square of side `2 * half` centred on (`cx`, `cy`), as the numbers of a stored subpath.
fn square(cx: f64, cy: f64, half: f64) -> Vec<f64> {
    let corners = [
        (cx - half, cy - half),
        (cx + half, cy - half),
        (cx + half, cy + half),
        (cx - half, cy + half),
        (cx - half, cy - half),
    ];
    let mut numbers = vec![corners[0].0, corners[0].1];
    for pair in corners.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        numbers.extend([from.0, from.1, to.0, to.1, to.0, to.1]);
    }
    numbers
}

impl Session {
    /// The path of the cells `indexes` of the series `view`, drawn in the style and frame of `base`.
    fn series_cells_path(
        &self,
        view: &SeriesView,
        base: &PathSnapshot,
        frame: curvyo_document_core::Affine,
        indexes: &[u32],
        mut budget: Option<u64>,
        flat: &mut Vec<u32>,
    ) -> Option<PathSnapshot> {
        let mut combined = GeneratedRecord {
            kind: series::QR_KIND.to_owned(),
            seed: view.seed,
            params: serde_json::Map::new(),
            parts: Vec::new(),
            part_keys: Vec::new(),
            part_paints: std::collections::BTreeMap::new(),
        };
        let mut cache = self.generators.series.cache.borrow_mut();
        for &index in indexes {
            let before = cache.encodes;
            if budget.is_some_and(|left| left == 0) {
                flat.push(index);
                continue;
            }
            let Ok(cell) = cache.cell(view, index) else {
                continue;
            };
            if let Some(left) = budget.as_mut() {
                *left = left.saturating_sub(cache.encodes - before);
            }
            let moved = series::placed(&cell, view.plan.centre(index));
            for (at, part) in moved.parts.into_iter().enumerate() {
                let key = moved.part_keys.get(at).cloned().unwrap_or_default();
                let unique = format!("{index}-{key}");
                if let Some(paint) = moved.part_paints.get(&key) {
                    combined.part_paints.insert(unique.clone(), *paint);
                }
                combined.parts.push(part);
                combined.part_keys.push(unique);
            }
        }
        if combined.parts.is_empty() {
            return None;
        }
        let snapshot = GeneratedSnapshot {
            id: base.id,
            record: combined,
            frame,
            series: None,
        };
        Some(curvyo_document_core::generated_path(
            &snapshot,
            base.style.clone(),
        ))
    }

    /// The flat squares of the cells `indexes` (a cell too small to draw its modules): the module colour
    /// at 25 % opacity (ADR 0111 decision 10, **Proposal**).
    fn series_flat_path(
        view: &SeriesView,
        base: &PathSnapshot,
        frame: curvyo_document_core::Affine,
        indexes: &[u32],
    ) -> Option<PathSnapshot> {
        if indexes.is_empty() {
            return None;
        }
        let parts: Vec<Vec<Vec<f64>>> = indexes
            .iter()
            .map(|&index| {
                let (x, y) = view.plan.centre(index);
                vec![square(x, y, view.plan.side(index) / 2.0)]
            })
            .collect();
        let snapshot = GeneratedSnapshot {
            id: base.id,
            record: GeneratedRecord {
                kind: series::QR_KIND.to_owned(),
                seed: 0,
                params: serde_json::Map::new(),
                part_keys: Vec::new(),
                part_paints: std::collections::BTreeMap::new(),
                parts,
            },
            frame,
            series: None,
        };
        let mut style = base.style.clone();
        let faint = |opacity: curvyo_document_core::Opacity| {
            curvyo_document_core::Opacity::new(opacity.get() * 0.25).unwrap_or(opacity)
        };
        style.fill.opacity = faint(style.fill.opacity);
        style.stroke.opacity = faint(style.stroke.opacity);
        Some(curvyo_document_core::generated_path(&snapshot, style))
    }

    /// Replaces every series path of the artwork by the cells in the viewport, in place of the stored
    /// outline (ADR 0111 decision 10): cells too small to show their modules, and those past this
    /// frame's encode budget, are flat squares.
    pub(in crate::session) fn apply_series_artwork(
        &self,
        view: ViewTransform,
        (width, height): (f64, f64),
        objects: &mut Vec<ObjectSnapshot>,
    ) {
        let mut at = 0;
        while at < objects.len() {
            let ObjectSnapshot::Path(base) = &objects[at] else {
                at += 1;
                continue;
            };
            if base.series_extent.is_none() {
                at += 1;
                continue;
            }
            let (id, base) = (base.id, base.clone());
            let (Some(series_view), Some(snapshot)) =
                (self.series_view(id), self.document.generated(id))
            else {
                at += 1;
                continue;
            };
            let frame = snapshot.frame;
            let scale = view.scale().max(1e-9);
            // The viewport in frame-local millimetres: the box of its four corners.
            let origin = view.screen_to_document(0.0, 0.0);
            let corners = [
                (origin.x, origin.y),
                (origin.x + width / scale, origin.y),
                (origin.x + width / scale, origin.y + height / scale),
                (origin.x, origin.y + height / scale),
            ];
            let local =
                frame
                    .inverse()
                    .map_or((f64::MIN, f64::MIN, f64::MAX, f64::MAX), |inverse| {
                        corners.iter().fold(
                            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
                            |(x0, y0, x1, y1), (x, y)| {
                                let p =
                                    inverse.apply_point(curvyo_document_core::Point::new(*x, *y));
                                (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y))
                            },
                        )
                    });
            let mut visible = Vec::new();
            for index in 0..series_view.plan.count() {
                let (x, y) = series_view.plan.centre(index);
                let reach = series_view.plan.side(index) / 2.0 + 20.0;
                if x + reach >= local.0
                    && x - reach <= local.2
                    && y + reach >= local.1
                    && y - reach <= local.3
                {
                    visible.push(index);
                }
            }
            let tiny = series_view.module_mm * scale < 1.0;
            let mut flats = Vec::new();
            let mut replacement = Vec::new();
            if tiny {
                flats = visible;
            } else if let Some(cells) = self.series_cells_path(
                &series_view,
                &base,
                frame,
                &visible,
                Some(ENCODES_PER_FRAME),
                &mut flats,
            ) {
                replacement.push(ObjectSnapshot::Path(cells));
            }
            if let Some(flat) = Self::series_flat_path(&series_view, &base, frame, &flats) {
                replacement.push(ObjectSnapshot::Path(flat));
            }
            if replacement.is_empty() {
                at += 1;
                continue;
            }
            let count = replacement.len();
            objects.splice(at..=at, replacement);
            at += count;
        }
    }

    /// The objects with every series replaced by all its cells in row order, for an export: an error
    /// sentence while a row cannot be encoded, the Codes extension is off or the series is above the
    /// 32 MB cap (ADR 0111 decision 10; the streaming of a larger series is debt).
    pub(in crate::session) fn expand_series_for_output(
        &self,
        objects: Vec<ObjectSnapshot>,
    ) -> Result<Vec<ObjectSnapshot>, String> {
        let mut out = Vec::with_capacity(objects.len());
        for object in objects {
            let ObjectSnapshot::Path(base) = &object else {
                out.push(object);
                continue;
            };
            if base.series_extent.is_none() {
                out.push(object);
                continue;
            }
            let (Some(view), Some(snapshot)) =
                (self.series_view(base.id), self.document.generated(base.id))
            else {
                out.push(object);
                continue;
            };
            if let Some(text) =
                series::output_refusal(&snapshot, &self.manufacturing.extensions, &view)
            {
                return Err(text);
            }
            let (bytes, per_code) = series::convert_estimate(&view, &snapshot);
            if bytes > series::CONVERT_CAP_BYTES {
                return Err(series::too_large_text(
                    u64::from(view.check.rows),
                    bytes,
                    per_code,
                ));
            }
            let all: Vec<u32> = (0..view.plan.count()).collect();
            let mut none = Vec::new();
            let path = self
                .series_cells_path(&view, base, snapshot.frame, &all, None, &mut none)
                .ok_or_else(|| "This series has no rows".to_owned())?;
            out.push(ObjectSnapshot::Path(path));
        }
        Ok(out)
    }
}

fn group(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, ch) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
