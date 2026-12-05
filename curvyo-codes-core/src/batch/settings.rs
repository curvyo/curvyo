//! The settings of a QR series as stored in the `generated_series` register (ADR 0111 decision 1): read leniently, written whole.

use curvyo_document_core::FontRef;
use curvyo_extension_core::ParamValue;
use serde_json::{Map, Value};

use super::counter::{Counter, MAX_AFFIX_BYTES};

/// The columns a layout may have.
pub const MAX_COLUMNS: u32 = 1000;
/// The pitch between two cells of an automatic layout is the largest cell plus this many mm.
pub const AUTOMATIC_GAP_MM: f64 = 5.0;
/// The default size of a label, in mm.
pub const DEFAULT_LABEL_MM: f64 = 3.0;

/// Where the rows come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// An ordinary code.
    #[default]
    None,
    /// The counter.
    Counter,
    /// The table.
    Table,
}

impl Source {
    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Counter => "counter",
            Self::Table => "table",
        }
    }

    /// The source a stored id names.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::None, Self::Counter, Self::Table]
            .into_iter()
            .find(|source| source.id() == id)
    }
}

/// Whether every symbol has the largest version or its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SizeRule {
    /// Every symbol has the version of the longest row.
    #[default]
    Largest,
    /// Each symbol has its own version; the module is the same.
    Own,
}

impl SizeRule {
    /// The stored id.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Largest => "largest",
            Self::Own => "own",
        }
    }
}

/// The table asset and its file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRef {
    /// The SHA-256 of the table bytes, lower-case hex (the asset's name).
    pub asset: String,
    /// The file name shown to the maker.
    pub name: String,
}

/// The grid of cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutSettings {
    /// The cells of one row of the grid.
    pub columns: u32,
    /// The distance between two cell centres in x, `None` = automatic.
    pub pitch_x: Option<f64>,
    /// The distance between two cell centres in y, `None` = automatic.
    pub pitch_y: Option<f64>,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            columns: 10,
            pitch_x: None,
            pitch_y: None,
        }
    }
}

/// The plain text under each code.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelSettings {
    /// The text, with placeholders.
    pub text: String,
    /// The face, `None` for the included sans.
    pub font: Option<FontRef>,
    /// The text size in mm.
    pub size_mm: f64,
}

impl Default for LabelSettings {
    fn default() -> Self {
        Self {
            text: "{serial}".to_owned(),
            font: None,
            size_mm: DEFAULT_LABEL_MM,
        }
    }
}

/// Everything the maker sets on a series.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeriesSettings {
    /// Where the rows come from.
    pub source: Source,
    /// The counter, kept while the source is another.
    pub counter: Counter,
    /// The loaded table, if any.
    pub table: Option<TableRef>,
    /// The date `{date}` writes, `YYYY-MM-DD`.
    pub date: Option<String>,
    /// Largest version or each its own.
    pub size: SizeRule,
    /// The grid.
    pub layout: LayoutSettings,
    /// The label under each code, if any.
    pub label: Option<LabelSettings>,
}

fn int(map: &Map<String, Value>, key: &str, default: i64) -> i64 {
    map.get(key).and_then(Value::as_i64).unwrap_or(default)
}

fn text(map: &Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_default()
}

fn mm(value: Option<&Value>) -> Option<f64> {
    match ParamValue::from_stored(value?)? {
        ParamValue::Length(length) if length.as_mm() > 0.0 => Some(length.as_mm()),
        _ => None,
    }
}

fn length(mm: f64) -> Value {
    ParamValue::Length(curvyo_document_core::Length::from_mm(mm)).to_stored()
}

/// Whether `text` is a calendar date written `YYYY-MM-DD`.
#[must_use]
pub fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !text.is_ascii() || bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().ok();
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return false,
    };
    bytes.iter().all(|b| b.is_ascii_digit() || *b == b'-') && (1..=days).contains(&day)
}

impl SeriesSettings {
    /// The settings a stored register holds; a bad value reads as its default and is never rewritten.
    #[must_use]
    pub fn from_stored(stored: &Map<String, Value>) -> Self {
        let mut settings = Self::default();
        if let Some(source) = stored
            .get("source")
            .and_then(Value::as_str)
            .and_then(Source::from_id)
        {
            settings.source = source;
        }
        if let Some(Value::Object(counter)) = stored.get("counter") {
            let default = Counter::default();
            settings.counter = Counter {
                start: int(counter, "start", default.start),
                end: int(counter, "end", default.end),
                step: int(counter, "step", default.step),
                digits: u32::try_from(int(counter, "digits", 0)).unwrap_or(0),
                prefix: text(counter, "prefix"),
                suffix: text(counter, "suffix"),
            };
        }
        if let Some(Value::Object(table)) = stored.get("table") {
            let asset = text(table, "asset");
            if asset.len() == 64 {
                settings.table = Some(TableRef {
                    asset,
                    name: text(table, "name"),
                });
            }
        }
        settings.date = stored
            .get("date")
            .and_then(Value::as_str)
            .filter(|date| is_iso_date(date))
            .map(str::to_owned);
        if stored.get("size").and_then(Value::as_str) == Some("own") {
            settings.size = SizeRule::Own;
        }
        if let Some(Value::Object(layout)) = stored.get("layout") {
            settings.layout = LayoutSettings {
                columns: u32::try_from(int(layout, "columns", i64::from(settings.layout.columns)))
                    .ok()
                    .filter(|columns| (1..=MAX_COLUMNS).contains(columns))
                    .unwrap_or(settings.layout.columns),
                pitch_x: mm(layout.get("pitch_x")),
                pitch_y: mm(layout.get("pitch_y")),
            };
        }
        if let Some(Value::Object(label)) = stored.get("label") {
            let font = label
                .get("font")
                .and_then(ParamValue::from_stored)
                .and_then(|value| match value {
                    ParamValue::Font(face) => Some(face),
                    _ => None,
                })
                .unwrap_or(None);
            settings.label = Some(LabelSettings {
                text: text(label, "text"),
                font,
                size_mm: mm(label.get("size")).unwrap_or(DEFAULT_LABEL_MM),
            });
        }
        settings
    }

    /// The register as stored, with the derived `rows` and `extent`.
    #[must_use]
    pub fn to_stored(&self, rows: u32, extent: [f64; 4]) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("source".into(), Value::from(self.source.id()));
        let mut counter = Map::new();
        counter.insert("start".into(), Value::from(self.counter.start));
        counter.insert("end".into(), Value::from(self.counter.end));
        counter.insert("step".into(), Value::from(self.counter.step));
        counter.insert("digits".into(), Value::from(self.counter.digits));
        counter.insert("prefix".into(), Value::from(self.counter.prefix.as_str()));
        counter.insert("suffix".into(), Value::from(self.counter.suffix.as_str()));
        map.insert("counter".into(), Value::Object(counter));
        if let Some(table) = &self.table {
            let mut stored = Map::new();
            stored.insert("asset".into(), Value::from(table.asset.as_str()));
            stored.insert("name".into(), Value::from(table.name.as_str()));
            map.insert("table".into(), Value::Object(stored));
        }
        if let Some(date) = &self.date {
            map.insert("date".into(), Value::from(date.as_str()));
        }
        map.insert("size".into(), Value::from(self.size.id()));
        let mut layout = Map::new();
        layout.insert("columns".into(), Value::from(self.layout.columns));
        for (key, pitch) in [
            ("pitch_x", self.layout.pitch_x),
            ("pitch_y", self.layout.pitch_y),
        ] {
            layout.insert(key.into(), pitch.map_or(Value::Null, length));
        }
        map.insert("layout".into(), Value::Object(layout));
        if let Some(label) = &self.label {
            let mut stored = Map::new();
            stored.insert("text".into(), Value::from(label.text.as_str()));
            stored.insert(
                "font".into(),
                ParamValue::Font(label.font.clone()).to_stored(),
            );
            stored.insert("size".into(), length(label.size_mm));
            map.insert("label".into(), Value::Object(stored));
        }
        map.insert("rows".into(), Value::from(rows));
        map.insert("extent".into(), Value::from(extent.to_vec()));
        map
    }

    /// Whether the series is on.
    #[must_use]
    pub fn is_series(&self) -> bool {
        self.source != Source::None
    }
}

const _: () = assert!(MAX_AFFIX_BYTES == 64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_register_round_trips_and_bad_values_read_as_defaults() {
        let mut settings = SeriesSettings {
            source: Source::Table,
            table: Some(TableRef {
                asset: "a".repeat(64),
                name: "lampen.csv".into(),
            }),
            date: Some("2026-12-24".into()),
            size: SizeRule::Own,
            label: Some(LabelSettings::default()),
            ..SeriesSettings::default()
        };
        settings.layout.columns = 7;
        settings.layout.pitch_x = Some(30.0);
        let stored = settings.to_stored(12, [-1.0, -2.0, 3.0, 4.0]);
        assert_eq!(SeriesSettings::from_stored(&stored), settings);
        assert_eq!(stored["rows"], 12);
        let mut bad = stored;
        bad.insert("source".into(), Value::from("nonsense"));
        bad.insert("date".into(), Value::from("2026-13-01"));
        bad.insert("layout".into(), Value::from(5));
        let read = SeriesSettings::from_stored(&bad);
        assert_eq!(read.source, Source::None);
        assert_eq!(read.date, None);
        assert_eq!(read.layout, LayoutSettings::default());
    }

    #[test]
    fn dates() {
        assert!(is_iso_date("2024-02-29"));
        assert!(!is_iso_date("2023-02-29"));
        assert!(!is_iso_date("2026-1-01"));
        assert!(!is_iso_date("2026-12-0a"));
        assert!(!is_iso_date("２０２６-12-01"));
    }
}
