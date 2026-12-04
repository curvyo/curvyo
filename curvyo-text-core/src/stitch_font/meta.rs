//! An Ink/Stitch font's `font.json`, each field read on its own with upstream's default when
//! absent or of another type.

use std::collections::BTreeMap;

use serde_json::Value;

/// Upstream's default leading in design units.
const DEFAULT_LEADING: f64 = 100.0;
/// Upstream's default space advance (`horiz_adv_x_space`).
const DEFAULT_SPACE: f64 = 20.0;
/// The largest number read from the metadata.
const MAX_NUMBER: f64 = 1.0e6;
/// The most advance or kerning entries read.
const MAX_ENTRIES: usize = 1 << 16;

/// The read metadata, lengths in the SVG's design units.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Meta {
    pub name: String,
    /// `font_license` as written; `None` when absent or empty (`specs/0160-embroidery`
    /// criterion 161: no licence stated, never a default one).
    pub licence: Option<String>,
    pub leading: f64,
    pub advances: BTreeMap<String, f64>,
    pub default_advance: Option<f64>,
    pub space_advance: f64,
    pub kerning: BTreeMap<String, f64>,
    pub min_scale: f64,
    pub max_scale: f64,
    pub letter_case: String,
    /// `keywords`: the strings of the list, in order.
    pub keywords: Vec<String>,
}

fn number(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite() && n.abs() <= MAX_NUMBER)
}

fn numbers(value: Option<&Value>) -> BTreeMap<String, f64> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .take(MAX_ENTRIES)
                .filter_map(|(key, value)| Some((key.clone(), number(Some(value))?)))
                .collect()
        })
        .unwrap_or_default()
}

impl Meta {
    /// Reads `bytes` (UTF-8, an optional byte order mark); `None` when it is not a JSON object
    /// with a non-empty `name`.
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let json: Value = serde_json::from_slice(bytes).ok()?;
        let object = json.as_object()?;
        let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::trim);
        let name = text("name").filter(|name| !name.is_empty())?.to_owned();
        let scale = |key: &str| number(object.get(key)).filter(|s| *s > 0.0).unwrap_or(1.0);
        let (min_scale, max_scale) = (scale("min_scale"), scale("max_scale"));
        Some(Self {
            name,
            licence: text("font_license")
                .filter(|l| !l.is_empty())
                .map(str::to_owned),
            leading: number(object.get("leading"))
                .filter(|l| *l > 0.0)
                .unwrap_or(DEFAULT_LEADING),
            advances: numbers(object.get("horiz_adv_x")),
            default_advance: number(object.get("horiz_adv_x_default")),
            space_advance: number(object.get("horiz_adv_x_space")).unwrap_or(DEFAULT_SPACE),
            kerning: numbers(object.get("kerning_pairs")),
            min_scale: min_scale.min(max_scale),
            max_scale: max_scale.max(min_scale),
            letter_case: text("letter_case").unwrap_or_default().to_owned(),
            keywords: object
                .get("keywords")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .take(MAX_ENTRIES)
                        .filter_map(Value::as_str)
                        .map(|k| k.trim().to_owned())
                        .filter(|k| !k.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}
