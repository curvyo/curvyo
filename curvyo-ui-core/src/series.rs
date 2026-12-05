//! A QR series on the document side (ADR 0111): the register read and rewritten, the rows and the
//! pre-flight rebuilt, the representative code generated, the extent derived and one commit written.
//!
//! Instances are never stored. [`SeriesView`] is what a session keeps for a series (the template,
//! its rows, the pre-flight and the grid); [`row_record`] makes the record of one cell on demand.

use std::sync::Arc;

use curvyo_codes_core::batch::layout::{LayoutInput, Plan};
use curvyo_codes_core::batch::series::{
    LABEL_KEY, RowError, SeriesCheck, build_row, preflight, substitute_text, template_keys,
};
use curvyo_codes_core::batch::{
    Counter, Rows, RowsError, SeriesSettings, SizeRule, Source, Table, TableRef,
};
use curvyo_document_core::{
    AssetHash, CHANGE_SERIES_COMMIT_LABEL, Document, FontRef, GeneratedRecord, GeneratedSnapshot,
    KEY_SUBJECT_FIELD, KEY_SUBJECT_KIND, LOAD_SERIES_TABLE_COMMIT_LABEL,
    RELOAD_SERIES_TABLE_COMMIT_LABEL, SeriesChange, SeriesMap, series_table_hash,
};
use curvyo_extension_core::{ClosedPath, Edit, GenerateRequest, ParamValue, Seed, StoredParams};

use crate::extensions::ExtensionSettings;
use crate::instance::{InstanceError, KindRef, find_kind, generate, record_of};

/// The kind id a series is made of.
pub const QR_KIND: &str = "curvyo.codes/qr";
/// The key of the label part of a cell.
pub const LABEL_PART: &str = "label";
/// The most bytes of stored outline Convert to paths of a series writes (**Proposal**).
pub const CONVERT_CAP_BYTES: u64 = 32 * 1024 * 1024;
/// How many row numbers a refusal names before "and N more".
const NAMED_ROWS: usize = 10;

/// Why an edit of a series does not apply.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SeriesError {
    /// The object is gone or no QR code.
    #[error("no such QR code")]
    NoSuchObject,
    /// The Codes extension is off or not compiled in.
    #[error("This QR series needs the Codes extension")]
    UnknownKind,
    /// The code has linked clones.
    #[error("Unlink the clones of this code first")]
    Clones,
    /// The table does not load; the previous table stays.
    #[error("the table does not load")]
    Table(curvyo_codes_core::batch::TableError),
    /// The document refused the write.
    #[error("the document refused the change")]
    Refused,
    /// The edit does not apply to the series as it is.
    #[error("the value does not fit")]
    WrongValue,
}

impl From<InstanceError> for SeriesError {
    fn from(error: InstanceError) -> Self {
        match error {
            InstanceError::NoSuchObject => Self::NoSuchObject,
            InstanceError::UnknownKind => Self::UnknownKind,
            InstanceError::WrongValue => Self::WrongValue,
            InstanceError::Refused => Self::Refused,
        }
    }
}

/// What a series edit changes (the Data and Layout groups, ADR 0111 decision 15).
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesEdit {
    /// Source None, Counter or Table.
    Source(Source),
    /// The counter's start.
    CounterStart(i64),
    /// The counter's end.
    CounterEnd(i64),
    /// The counter's step.
    CounterStep(i64),
    /// The counter's digits.
    CounterDigits(u32),
    /// The counter's prefix.
    CounterPrefix(String),
    /// The counter's suffix.
    CounterSuffix(String),
    /// The date `{date}` writes, `YYYY-MM-DD`; `None` removes it.
    Date(Option<String>),
    /// Largest version or each its own.
    Size(SizeRule),
    /// The cells of one row of the grid.
    Columns(u32),
    /// The pitch in x in mm, `None` = automatic.
    PitchX(Option<f64>),
    /// The pitch in y in mm, `None` = automatic.
    PitchY(Option<f64>),
    /// The label on or off.
    LabelOn(bool),
    /// The label text.
    LabelText(String),
    /// The label face.
    LabelFont(Option<FontRef>),
    /// The label size in mm.
    LabelSize(f64),
    /// A table loaded from a file (or reloaded from the same one).
    LoadTable {
        /// The file name shown.
        name: String,
        /// The bytes read.
        bytes: Vec<u8>,
        /// Whether this is a Reload of the file read before.
        reload: bool,
    },
}

impl SeriesEdit {
    /// The field the history step names ("QR series: Columns").
    #[must_use]
    pub const fn field(&self) -> &'static str {
        match self {
            Self::Source(_) => "Source",
            Self::CounterStart(_) => "Start",
            Self::CounterEnd(_) => "End",
            Self::CounterStep(_) => "Step",
            Self::CounterDigits(_) => "Digits",
            Self::CounterPrefix(_) => "Prefix",
            Self::CounterSuffix(_) => "Suffix",
            Self::Date(_) => "Date",
            Self::Size(_) => "Size for all",
            Self::Columns(_) => "Columns",
            Self::PitchX(_) => "Pitch x",
            Self::PitchY(_) => "Pitch y",
            Self::LabelOn(_) | Self::LabelText(_) | Self::LabelFont(_) | Self::LabelSize(_) => {
                "Label"
            }
            Self::LoadTable { reload: false, .. } => "Load table",
            Self::LoadTable { reload: true, .. } => "Reload table",
        }
    }
}

/// The params a read of a series' stored code generates from. The stored `content` is the first valid
/// row's payload while the fields hold the template, so a plain generation of the template would read
/// as drift (and a URL `{link}` as an invalid address): the read draws the stored payload as the
/// Raw text it is, whatever the template says (ADR 0111 decision 2). A code that is no series is
/// read as stored.
#[must_use]
pub fn read_params<'a>(
    params: &'a StoredParams,
    series: Option<&SeriesMap>,
) -> std::borrow::Cow<'a, StoredParams> {
    let on = series
        .and_then(|series| series.get("source"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|source| source != "none");
    if !on {
        return std::borrow::Cow::Borrowed(params);
    }
    let mut raw = params.clone();
    raw.insert(
        "content_raw".to_owned(),
        ParamValue::Switch(true).to_stored(),
    );
    std::borrow::Cow::Owned(raw)
}

/// The table bytes a register names, when the document holds them.
#[must_use]
pub fn table_bytes(document: &Document, settings: &SeriesSettings) -> Option<Arc<[u8]>> {
    let hash = AssetHash::parse(&settings.table.as_ref()?.asset)?;
    document.asset(&hash)
}

/// The settings of the register of `snapshot`, defaults for none.
#[must_use]
pub fn settings_of(snapshot: &GeneratedSnapshot) -> SeriesSettings {
    snapshot
        .series
        .as_ref()
        .map(SeriesSettings::from_stored)
        .unwrap_or_default()
}

/// Whether `snapshot` is a series: a QR code whose Source is not None.
#[must_use]
pub fn is_series(snapshot: &GeneratedSnapshot) -> bool {
    snapshot.record.kind == QR_KIND && settings_of(snapshot).is_series()
}

fn length_mm(params: &StoredParams, key: &str, default: f64) -> f64 {
    match params.get(key).and_then(ParamValue::from_stored) {
        Some(ParamValue::Length(length)) if length.as_mm() > 0.0 => length.as_mm(),
        _ => default,
    }
}

fn count(params: &StoredParams, key: &str, default: u32) -> u32 {
    match params.get(key).and_then(ParamValue::from_stored) {
        Some(ParamValue::Count(count)) => count,
        _ => default,
    }
}

/// The width of `text` set in `font` at `size_mm`, in mm; characters the face lacks count 0.
fn text_width(text: &str, font: Option<&FontRef>, size_mm: f64) -> f64 {
    let Some(table) = crate::code_glyphs::glyphs_for(font) else {
        return 0.0;
    };
    text.chars()
        .filter_map(|ch| table.glyphs.get(&ch))
        .map(|glyph| glyph.advance.as_mm() * size_mm)
        .sum()
}

/// The outlines of `text` centred on `centre`, its caps `size_mm` high.
fn label_paths(
    text: &str,
    font: Option<&FontRef>,
    size_mm: f64,
    centre: (f64, f64),
) -> Vec<ClosedPath> {
    let Some(table) = crate::code_glyphs::glyphs_for(font) else {
        return Vec::new();
    };
    let width = text_width(text, font, size_mm);
    let baseline = centre.1 + size_mm / 2.0;
    let mut pen = centre.0 - width / 2.0;
    let mut out = Vec::new();
    for ch in text.chars() {
        let Some(glyph) = table.glyphs.get(&ch) else {
            continue;
        };
        for path in &glyph.paths {
            let at = |point: curvyo_document_core::Point| {
                curvyo_document_core::Point::new(
                    pen + point.x * size_mm,
                    baseline + point.y * size_mm,
                )
            };
            out.push(ClosedPath {
                start: at(path.start),
                segments: path
                    .segments
                    .iter()
                    .map(|cubic| curvyo_extension_core::Cubic {
                        c1: at(cubic.c1),
                        c2: at(cubic.c2),
                        to: at(cubic.to),
                    })
                    .collect(),
            });
        }
        pen += glyph.advance.as_mm() * size_mm;
    }
    out
}

/// What a session keeps for a series: the template, its rows, the pre-flight and the grid.
pub struct SeriesView {
    /// The object.
    pub id: curvyo_document_core::NodeId,
    /// The template params (the record's, placeholders included).
    pub template: StoredParams,
    /// The stored seed.
    pub seed: u32,
    /// The settings of the register.
    pub settings: SeriesSettings,
    /// The rows, or why there are none.
    pub rows: Result<Rows, RowsError>,
    /// The pre-flight of every row.
    pub check: SeriesCheck,
    /// The grid.
    pub plan: Plan,
    /// The module size in mm.
    pub module_mm: f64,
}

impl SeriesView {
    /// The view of `snapshot` with the table bytes the document holds (`None` for no table).
    #[must_use]
    pub fn build(snapshot: &GeneratedSnapshot, table: Option<&[u8]>) -> Self {
        let settings = settings_of(snapshot);
        Self::assemble(
            snapshot.id,
            snapshot.record.params.clone(),
            snapshot.record.seed,
            settings,
            table,
        )
    }

    fn assemble(
        id: curvyo_document_core::NodeId,
        template: StoredParams,
        seed: u32,
        settings: SeriesSettings,
        table: Option<&[u8]>,
    ) -> Self {
        let rows = Rows::from(&settings, table);
        let check = match &rows {
            Ok(rows) => preflight(&template, &settings, rows),
            Err(error) => SeriesCheck {
                rows_error: Some(*error),
                ..SeriesCheck::default()
            },
        };
        let module_mm = length_mm(&template, "module_size", 0.5);
        let quiet = count(&template, "quiet_zone", 4);
        let label = settings.label.as_ref();
        let label_text = |index: u32| -> String {
            label
                .zip(rows.as_ref().ok())
                .and_then(|(label, rows)| substitute_text(&label.text, rows, index).ok())
                .unwrap_or_default()
        };
        let width_of = |index: u32| {
            label.map_or(0.0, |label| {
                text_width(&label_text(index), label.font.as_ref(), label.size_mm)
            })
        };
        let one = [1_u8];
        let versions: &[u8] = if check.versions.is_empty() {
            &one
        } else {
            &check.versions
        };
        let plan = Plan::new(
            &LayoutInput {
                layout: settings.layout,
                size: settings.size,
                versions,
                module_mm,
                quiet,
                label_mm: label.map(|label| label.size_mm),
            },
            &width_of,
        );
        Self {
            id,
            template,
            seed,
            settings,
            rows,
            check,
            plan,
            module_mm,
        }
    }

    /// The label text of the row at `index`.
    #[must_use]
    pub fn label_text(&self, index: u32) -> String {
        self.settings
            .label
            .as_ref()
            .zip(self.rows.as_ref().ok())
            .and_then(|(label, rows)| substitute_text(&label.text, rows, index).ok())
            .unwrap_or_default()
    }

    /// The frame-local box of every cell and label, as the register stores it.
    #[must_use]
    pub fn extent(&self) -> [f64; 4] {
        let label = self.settings.label.as_ref();
        self.plan.extent(&|index| {
            label.map_or(0.0, |label| {
                text_width(&self.label_text(index), label.font.as_ref(), label.size_mm)
            })
        })
    }

    /// The register as it is stored: the settings with the derived rows and extent.
    #[must_use]
    pub fn register(&self) -> SeriesMap {
        self.settings.to_stored(self.check.rows, self.extent())
    }

    /// The error rows named for a refusal, or `None` when every output may run.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        if let Some(error) = &self.check.rows_error {
            return Some(match error {
                RowsError::TableMissing | RowsError::NoTable => {
                    "The table is missing from this file".to_owned()
                }
                RowsError::Table(_) | RowsError::Counter(_) => "This series has no rows".to_owned(),
            });
        }
        if !self.check.template.is_empty() {
            return Some("The template has an error; no row is built.".to_owned());
        }
        if self.check.rows == 0 {
            return Some("This series has no rows".to_owned());
        }
        blocked_rows_text(&self.check.error_rows)
    }
}

/// "2 rows cannot be encoded: 17, 233. Fix or remove them." for the rows with an error, `None` for none.
#[must_use]
pub fn blocked_rows_text(rows: &[u32]) -> Option<String> {
    if rows.is_empty() {
        return None;
    }
    let named: Vec<String> = rows
        .iter()
        .take(NAMED_ROWS)
        .map(ToString::to_string)
        .collect();
    let more = rows.len().saturating_sub(NAMED_ROWS);
    let list = if more > 0 {
        format!("{} and {more} more", named.join(", "))
    } else {
        named.join(", ")
    };
    let noun = if rows.len() == 1 { "row" } else { "rows" };
    Some(format!(
        "{} {noun} cannot be encoded: {list}. Fix or remove them.",
        rows.len()
    ))
}

/// The record of the cell at `index`: the row's code drawn at the series' version, translated to its cell,
/// with the label as one more part. Frame-local to the series' leaf.
///
/// # Errors
/// The [`RowError`] of a row that cannot be encoded.
pub fn row_record(view: &SeriesView, index: u32) -> Result<GeneratedRecord, RowError> {
    let (origin, _) = row_at_origin(view, index)?;
    Ok(placed(&origin, view.plan.centre(index)))
}

/// The cell of the row at `index` with its symbol centred on the origin (the label under it), and
/// the key the encode cache holds it under.
///
/// # Errors
/// The [`RowError`] of a row that cannot be encoded.
pub fn row_at_origin(
    view: &SeriesView,
    index: u32,
) -> Result<(GeneratedRecord, [u8; 16]), RowError> {
    let (built, version, key) = row_key(view, index)?;
    Ok((encode_origin(view, &built, version, index)?, key))
}

/// The row params at `index`, the version it is drawn at and the key of that cell: the concrete row
/// params, the forced version and the label, compared whole (ADR 0111 decision 13).
fn row_key(
    view: &SeriesView,
    index: u32,
) -> Result<(curvyo_codes_core::batch::series::RowBuild, u8, [u8; 16]), RowError> {
    use std::hash::{Hash, Hasher};
    let Ok(rows) = &view.rows else {
        return Err(RowError::Empty);
    };
    let built = build_row(&view.template, rows, index)?;
    let version = view.plan.version(index).max(built.version);
    let label = view.settings.label.as_ref().map(|label| {
        (
            view.label_text(index),
            label
                .font
                .as_ref()
                .map(|font| (&font.face_hash, font.face_index)),
            label.size_mm.to_bits(),
            view.plan
                .label_centre(index)
                .map(|(_, y)| y - view.plan.centre(index).1),
        )
    });
    let key_text = format!(
        "{}|{version}|{}|{label:?}",
        serde_json::Value::Object(built.params.clone()),
        view.seed
    );
    // Two independent 64-bit hashes of the whole key text stand for it in the session's cache.
    let hash_with = |salt: u8| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        salt.hash(&mut hasher);
        key_text.hash(&mut hasher);
        hasher.finish().to_le_bytes()
    };
    let mut key = [0_u8; 16];
    key[..8].copy_from_slice(&hash_with(1));
    key[8..].copy_from_slice(&hash_with(2));
    Ok((built, version, key))
}

fn encode_origin(
    view: &SeriesView,
    built: &curvyo_codes_core::batch::series::RowBuild,
    version: u8,
    index: u32,
) -> Result<GeneratedRecord, RowError> {
    let generated = curvyo_codes_core::generate_qr_at(
        &GenerateRequest {
            kind: "qr",
            params: &built.params,
            seed: Seed(view.seed),
            edit: None,
            glyphs: None,
        },
        version,
    );
    if generated.parts.is_empty() {
        return Err(RowError::Empty);
    }
    let mut record = record_of(QR_KIND, view.seed, &generated);
    if let (Some(label), Some((_, centre_y))) = (
        &view.settings.label,
        view.plan
            .label_centre(index)
            .map(|(x, y)| (x, y - view.plan.centre(index).1)),
    ) {
        let paths = label_paths(
            &view.label_text(index),
            label.font.as_ref(),
            label.size_mm,
            (0.0, centre_y),
        );
        if !paths.is_empty() {
            record
                .parts
                .push(paths.iter().map(ClosedPath::flat).collect());
            record.part_keys.push(LABEL_PART.to_owned());
        }
    }
    Ok(record)
}

/// `record` moved by `by` (every coordinate of every part).
#[must_use]
pub fn placed(record: &GeneratedRecord, by: (f64, f64)) -> GeneratedRecord {
    let mut moved = record.clone();
    for part in &mut moved.parts {
        for subpath in part {
            for pair in subpath.as_chunks_mut::<2>().0 {
                pair[0] += by.0;
                pair[1] += by.1;
            }
        }
    }
    moved
}

/// What the session keeps of encoded cells: by row key, least recently used out above the cap. Session
/// state, never in the document, the file, the history, a recovery copy or a room.
#[derive(Debug, Default)]
pub struct EncodeCache {
    cells: std::collections::HashMap<[u8; 16], (Arc<GeneratedRecord>, usize, u64)>,
    bytes: usize,
    tick: u64,
    /// How many cells were encoded (not found in the cache) since the cache was made.
    pub encodes: u64,
}

/// The most bytes the encode cache holds (**Proposal**).
pub const CACHE_CAP_BYTES: usize = 64 * 1024 * 1024;

impl EncodeCache {
    /// The cell of the row at `index` at the origin, encoded now or found.
    ///
    /// # Errors
    /// The [`RowError`] of a row that cannot be encoded.
    pub fn cell(
        &mut self,
        view: &SeriesView,
        index: u32,
    ) -> Result<Arc<GeneratedRecord>, RowError> {
        let (built, version, key) = row_key(view, index)?;
        self.tick += 1;
        if let Some(found) = self.cells.get_mut(&key) {
            found.2 = self.tick;
            return Ok(Arc::clone(&found.0));
        }
        let record = encode_origin(view, &built, version, index)?;
        self.encodes += 1;
        let size = record
            .parts
            .iter()
            .flatten()
            .map(|s| s.len() * 8)
            .sum::<usize>()
            + 256;
        let record = Arc::new(record);
        self.cells
            .insert(key, (Arc::clone(&record), size, self.tick));
        self.bytes += size;
        while self.bytes > CACHE_CAP_BYTES {
            let Some(oldest) = self.cells.iter().min_by_key(|(_, v)| v.2).map(|(k, _)| *k) else {
                break;
            };
            if let Some((_, size, _)) = self.cells.remove(&oldest) {
                self.bytes -= size;
            }
        }
        Ok(record)
    }

    /// The bytes the cache holds.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.bytes
    }
}

/// Rebuilds a series after an edit of the template or the settings: pre-flight, the representative
/// generated through the one funnel, the extent derived. `edit` is what the generator sees.
pub struct Rebuilt {
    /// The record to store: the template's field text, the representative's payload and outline.
    pub record: GeneratedRecord,
    /// The register to store.
    pub series: SeriesMap,
    /// The view of the result.
    pub view: SeriesView,
    /// The notices of values the generator clamped.
    pub notices: Vec<String>,
    /// Whether no representative could be drawn.
    pub refused: bool,
}

/// [`Rebuilt`] for `template` and `settings` over the stored record `stored`.
fn rebuild(
    found: &KindRef,
    stored: &GeneratedRecord,
    id: curvyo_document_core::NodeId,
    template: StoredParams,
    settings: SeriesSettings,
    table: Option<&[u8]>,
    edit: Option<Edit<'_>>,
) -> Rebuilt {
    let mut view = SeriesView::assemble(id, template.clone(), stored.seed, settings, table);
    let representative = view
        .rows
        .as_ref()
        .ok()
        .zip(view.check.first_valid)
        .filter(|_| view.check.template.is_empty())
        .and_then(|(rows, index)| build_row(&template, rows, index).ok());
    let generated = representative
        .as_ref()
        .and_then(|row| generate(found, &row.params, stored.seed, edit))
        .filter(|generated| !generated.parts.is_empty());
    let (record, notices, refused) = if let Some(generated) = generated {
        let mut record = record_of(&stored.kind, stored.seed, &generated);
        // The template's own text goes back: the stored fields hold the placeholders, never a row.
        for key in template_keys(&template) {
            if let Some(value) = template.get(key) {
                record.params.insert(key.to_owned(), value.clone());
            }
        }
        let notices = crate::instance_notice::notices(&found.kind, &generated.clamps);
        (record, notices, false)
    } else {
        let record = GeneratedRecord {
            kind: stored.kind.clone(),
            seed: stored.seed,
            params: template,
            parts: stored.parts.clone(),
            part_keys: stored.part_keys.clone(),
            part_paints: stored.part_paints.clone(),
        };
        (record, Vec::new(), true)
    };
    // The module and the quiet zone the generator wrote back are what the grid is laid out with.
    if (view.module_mm - length_mm(&record.params, "module_size", view.module_mm)).abs() > 1e-12
        || count(&record.params, "quiet_zone", 4) != count(&view.template, "quiet_zone", 4)
    {
        view = SeriesView::assemble(
            id,
            record.params.clone(),
            stored.seed,
            view.settings.clone(),
            table,
        );
    }
    let series = view.register();
    Rebuilt {
        record,
        series,
        view,
        notices,
        refused,
    }
}

fn settings_for_edit(snapshot: &GeneratedSnapshot) -> SeriesSettings {
    settings_of(snapshot)
}

/// What an applied series edit did.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesChanged {
    /// The notice sentences of the values the generator clamped.
    pub notices: Vec<String>,
    /// Whether a commit was written.
    pub written: bool,
}

/// Applies `edit` to the series of the QR code `id` in one commit.
#[allow(clippy::too_many_lines)]
///
/// # Errors
/// [`SeriesError`]: the code is gone, its extension is off, it has linked clones, a table does not load or the document refuses.
pub fn apply(
    document: &Document,
    extensions: &ExtensionSettings,
    id: curvyo_document_core::NodeId,
    edit: &SeriesEdit,
) -> Result<SeriesChanged, SeriesError> {
    let snapshot = document.generated(id).ok_or(SeriesError::NoSuchObject)?;
    if snapshot.record.kind != QR_KIND {
        return Err(SeriesError::NoSuchObject);
    }
    let found = find_kind(extensions, &snapshot.record.kind).ok_or(SeriesError::UnknownKind)?;
    let mut settings = settings_for_edit(&snapshot);
    let mut template = snapshot.record.params.clone();
    let mut bytes = table_bytes(document, &settings);
    match edit {
        SeriesEdit::Source(source) => {
            if *source != Source::None
                && !settings.is_series()
                && document
                    .read_objects()
                    .clones_of
                    .get(&id)
                    .is_some_and(|clones| !clones.is_empty())
            {
                return Err(SeriesError::Clones);
            }
            if *source != Source::None && !settings.is_series() {
                raw_text_becomes_text(&mut template);
            }
            settings.source = *source;
            if *source == Source::Counter && settings.counter == Counter::default() {
                settings.counter = Counter::default();
            }
        }
        SeriesEdit::CounterStart(value) => settings.counter.start = *value,
        SeriesEdit::CounterEnd(value) => settings.counter.end = *value,
        SeriesEdit::CounterStep(value) => settings.counter.step = *value,
        SeriesEdit::CounterDigits(value) => settings.counter.digits = *value,
        SeriesEdit::CounterPrefix(value) => settings.counter.prefix.clone_from(value),
        SeriesEdit::CounterSuffix(value) => settings.counter.suffix.clone_from(value),
        SeriesEdit::Date(date) => {
            if date
                .as_deref()
                .is_some_and(|date| !curvyo_codes_core::batch::settings::is_iso_date(date))
            {
                return Err(SeriesError::WrongValue);
            }
            settings.date.clone_from(date);
        }
        SeriesEdit::Size(size) => settings.size = *size,
        SeriesEdit::Columns(columns) => {
            if !(1..=curvyo_codes_core::batch::settings::MAX_COLUMNS).contains(columns) {
                return Err(SeriesError::WrongValue);
            }
            settings.layout.columns = *columns;
        }
        SeriesEdit::PitchX(pitch) => settings.layout.pitch_x = *pitch,
        SeriesEdit::PitchY(pitch) => settings.layout.pitch_y = *pitch,
        SeriesEdit::LabelOn(on) => {
            settings.label = on.then(|| settings.label.take().unwrap_or_default());
        }
        SeriesEdit::LabelText(text) => {
            settings
                .label
                .get_or_insert_with(Default::default)
                .text
                .clone_from(text);
        }
        SeriesEdit::LabelFont(font) => {
            settings
                .label
                .get_or_insert_with(Default::default)
                .font
                .clone_from(font);
        }
        SeriesEdit::LabelSize(size) => {
            if !size.is_finite() || *size <= 0.0 {
                return Err(SeriesError::WrongValue);
            }
            settings.label.get_or_insert_with(Default::default).size_mm = *size;
        }
        SeriesEdit::LoadTable {
            name,
            bytes: loaded,
            ..
        } => {
            // A file-level fault refuses the load and keeps the previous table.
            Table::parse(loaded).map_err(SeriesError::Table)?;
            let hash = document
                .insert_asset(loaded)
                .map_err(|_| SeriesError::Refused)?;
            settings.table = Some(TableRef {
                asset: hash.as_str().to_owned(),
                name: name.clone(),
            });
            bytes = Some(Arc::from(loaded.as_slice()));
        }
    }
    let rebuilt = rebuild(
        &found,
        &snapshot.record,
        id,
        template,
        settings,
        bytes.as_deref(),
        None,
    );
    let label = match edit {
        SeriesEdit::LoadTable { reload: false, .. } => LOAD_SERIES_TABLE_COMMIT_LABEL,
        SeriesEdit::LoadTable { reload: true, .. } => RELOAD_SERIES_TABLE_COMMIT_LABEL,
        _ => CHANGE_SERIES_COMMIT_LABEL,
    };
    let unchanged =
        rebuilt.record == snapshot.record && snapshot.series.as_ref() == Some(&rebuilt.series);
    if unchanged {
        return Ok(SeriesChanged {
            notices: rebuilt.notices,
            written: false,
        });
    }
    document
        .change_generated_with_series(
            id,
            &rebuilt.record,
            snapshot.frame,
            &SeriesChange::Set(rebuilt.series),
            label,
            &[
                (KEY_SUBJECT_KIND, snapshot.record.kind.clone()),
                (KEY_SUBJECT_FIELD, edit.field().to_owned()),
            ],
        )
        .map_err(|_| SeriesError::Refused)?;
    Ok(SeriesChanged {
        notices: rebuilt.notices,
        written: true,
    })
}

/// Raw text is not a template: turning Source on makes a Raw text code type Text with the same bytes (ADR 0111 decision 2).
fn raw_text_becomes_text(template: &mut StoredParams) {
    let raw = matches!(
        template
            .get("content_raw")
            .and_then(ParamValue::from_stored),
        Some(ParamValue::Switch(true))
    );
    if !raw {
        return;
    }
    let content = match template.get("content").and_then(ParamValue::from_stored) {
        Some(ParamValue::Text(text)) => text,
        _ => String::new(),
    };
    template.insert(
        "content_type".to_owned(),
        ParamValue::Choice("text".to_owned()).to_stored(),
    );
    template.insert(
        "text_text".to_owned(),
        ParamValue::Text(content).to_stored(),
    );
    template.insert(
        "content_raw".to_owned(),
        ParamValue::Switch(false).to_stored(),
    );
}

/// What editing the template fields of the series `id` gives, without writing: the host's generate
/// rule (ADR 0111 decision 2). `edits` are schema keys and values.
///
/// # Errors
/// [`SeriesError`] as [`apply`]; [`SeriesError::WrongValue`] for a key the schema lacks.
pub fn plan_template(
    document: &Document,
    extensions: &ExtensionSettings,
    id: curvyo_document_core::NodeId,
    edits: &[(&str, ParamValue)],
) -> Result<(GeneratedSnapshot, Rebuilt), SeriesError> {
    let snapshot = document.generated(id).ok_or(SeriesError::NoSuchObject)?;
    let found = find_kind(extensions, &snapshot.record.kind).ok_or(SeriesError::UnknownKind)?;
    let settings = settings_of(&snapshot);
    let schema = found.kind.schema();
    let mut template = snapshot.record.params.clone();
    for (key, value) in edits {
        let param = schema
            .iter()
            .find(|param| param.key == *key)
            .ok_or(SeriesError::WrongValue)?;
        if std::mem::discriminant(&param.default) != std::mem::discriminant(value) {
            return Err(SeriesError::WrongValue);
        }
        template.insert((*key).to_owned(), value.to_stored());
    }
    let first = edits.first().map_or("", |(key, _)| *key);
    let bytes = table_bytes(document, &settings);
    let rebuilt = rebuild(
        &found,
        &snapshot.record,
        id,
        template,
        settings,
        bytes.as_deref(),
        Some(Edit::Param(first)),
    );
    Ok((snapshot, rebuilt))
}

/// [`plan_template`] written in one commit under `label`; `written` is false when nothing changed.
///
/// # Errors
/// As [`plan_template`]; [`SeriesError::Refused`] when the document refuses.
pub fn change_template(
    document: &Document,
    extensions: &ExtensionSettings,
    id: curvyo_document_core::NodeId,
    edits: &[(&str, ParamValue)],
    label: &str,
) -> Result<(Rebuilt, bool), SeriesError> {
    let (snapshot, rebuilt) = plan_template(document, extensions, id, edits)?;
    let first = edits.first().map_or("", |(key, _)| *key);
    let changed =
        rebuilt.record != snapshot.record || snapshot.series.as_ref() != Some(&rebuilt.series);
    if changed {
        document
            .change_generated_with_series(
                id,
                &rebuilt.record,
                snapshot.frame,
                &SeriesChange::Set(rebuilt.series.clone()),
                label,
                &[
                    (KEY_SUBJECT_KIND, snapshot.record.kind.clone()),
                    (curvyo_document_core::KEY_SUBJECT_PARAM, first.to_owned()),
                ],
            )
            .map_err(|_| SeriesError::Refused)?;
    }
    Ok((rebuilt, changed))
}

/// A whole set of template values written to the series `id` (a preset applied), in one commit.
///
/// # Errors
/// As [`apply`].
pub fn change_params(
    document: &Document,
    extensions: &ExtensionSettings,
    id: curvyo_document_core::NodeId,
    params: &StoredParams,
    label: &str,
) -> Result<(Rebuilt, bool), SeriesError> {
    let snapshot = document.generated(id).ok_or(SeriesError::NoSuchObject)?;
    let found = find_kind(extensions, &snapshot.record.kind).ok_or(SeriesError::UnknownKind)?;
    let settings = settings_of(&snapshot);
    let bytes = table_bytes(document, &settings);
    let rebuilt = rebuild(
        &found,
        &snapshot.record,
        id,
        params.clone(),
        settings,
        bytes.as_deref(),
        None,
    );
    let changed =
        rebuilt.record != snapshot.record || snapshot.series.as_ref() != Some(&rebuilt.series);
    if changed {
        document
            .change_generated_with_series(
                id,
                &rebuilt.record,
                snapshot.frame,
                &SeriesChange::Set(rebuilt.series.clone()),
                label,
                &[(KEY_SUBJECT_KIND, snapshot.record.kind.clone())],
            )
            .map_err(|_| SeriesError::Refused)?;
    }
    Ok((rebuilt, changed))
}

/// The estimate of the stored outline Convert to paths writes, in bytes: the representative's numbers times the rows.
#[must_use]
pub fn convert_estimate(view: &SeriesView, snapshot: &GeneratedSnapshot) -> (u64, u64) {
    let numbers: u64 = snapshot
        .record
        .parts
        .iter()
        .flatten()
        .map(|subpath| subpath.len() as u64)
        .sum();
    let per_code = (numbers * 8).max(1);
    let rows = u64::from(view.check.rows);
    (per_code * rows, per_code)
}

/// The refusal text of a series that is too large to convert: how many codes fit.
#[must_use]
pub fn too_large_text(rows: u64, bytes: u64, per_code: u64) -> String {
    let fit = CONVERT_CAP_BYTES / per_code.max(1);
    format!(
        "Too large to convert: {} codes need about {} MB; {} fit in 32 MB.",
        group_thousands(rows),
        (bytes + 500_000) / 1_000_000,
        group_thousands(fit)
    )
}

fn group_thousands(number: u64) -> String {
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

/// The refusal an output gives while the series cannot run: a Codes extension that is off, or rows with an error.
#[must_use]
pub fn output_refusal(
    snapshot: &GeneratedSnapshot,
    extensions: &ExtensionSettings,
    view: &SeriesView,
) -> Option<String> {
    if find_kind(extensions, &snapshot.record.kind).is_none() {
        return Some("This QR series needs the Codes extension".to_owned());
    }
    view.refusal()
}

/// The table asset hash the register of `snapshot` names.
#[must_use]
pub fn table_hash(snapshot: &GeneratedSnapshot) -> Option<AssetHash> {
    snapshot.series.as_ref().and_then(series_table_hash)
}

/// The label key, for the session's problem list.
pub const LABEL_FIELD: &str = LABEL_KEY;

/// Why Convert to paths of a series does not run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertRefusal {
    /// The sentence the maker reads under the button.
    #[error("{0}")]
    Text(String),
}

/// Convert to paths of the series `id`: a group "QR series" with one compound path per code in row
/// order, its label joined to it (ADR 0111 decision 12). Call inside one batch ("QR series: Convert
/// to paths").
///
/// # Errors
/// [`ConvertRefusal`] with the sentence: rows with an error, a Codes extension that is off, a series
/// above the 32 MB cap, or a document that refuses.
pub fn convert_series(
    document: &Document,
    extensions: &ExtensionSettings,
    minter: &mut crate::anchor_id_minter::AnchorIdMinter,
    id: curvyo_document_core::NodeId,
) -> Result<(), ConvertRefusal> {
    let refuse = |text: &str| ConvertRefusal::Text(text.to_owned());
    let snapshot = document
        .generated(id)
        .ok_or_else(|| refuse("This object is gone"))?;
    let view = SeriesView::build(
        &snapshot,
        table_bytes(document, &settings_of(&snapshot)).as_deref(),
    );
    if let Some(text) = output_refusal(&snapshot, extensions, &view) {
        return Err(ConvertRefusal::Text(text));
    }
    let (bytes, per_code) = convert_estimate(&view, &snapshot);
    if bytes > CONVERT_CAP_BYTES {
        return Err(ConvertRefusal::Text(too_large_text(
            u64::from(view.check.rows),
            bytes,
            per_code,
        )));
    }
    let mut parts: Vec<Vec<(Vec<curvyo_document_core::NewAnchor>, bool)>> =
        Vec::with_capacity(view.check.rows as usize);
    for index in 0..view.check.rows {
        let record = row_record(&view, index).map_err(|_| refuse("A row cannot be encoded"))?;
        // Only what reaches a job is a path: a Background that never burns is not converted
        // (a per-row Background sibling is debt, ADR 0111 decision 12).
        let row = GeneratedSnapshot {
            id,
            record,
            frame: snapshot.frame,
            series: None,
        };
        let job_parts: Vec<_> = row
            .outlines()
            .into_iter()
            .enumerate()
            .filter(|(at, _)| row.record.part_runs_on_jobs(*at))
            .flat_map(|(_, subpaths)| subpaths)
            .map(|subpath| {
                let anchors = subpath
                    .anchors
                    .into_iter()
                    .map(|mut anchor| {
                        anchor.id = minter.mint();
                        anchor
                    })
                    .collect();
                (anchors, subpath.closed)
            })
            .collect();
        parts.push(job_parts);
    }
    document
        .convert_generated_as(
            id,
            &parts,
            curvyo_document_core::CONVERT_SERIES_COMMIT_LABEL,
        )
        .map_err(|_| refuse("The document refused the change"))?;
    // The group is named for what it was; a failed rename leaves the default name.
    let _ = document.rename_node(id, "QR series");
    Ok(())
}
