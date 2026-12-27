//! The machine's tool table the connector holds: raw JSON read into a checked table, then the
//! stored file with its `base` (`specs/cac8` slice 4 criteria 28 and 35, ADR nht4, notes MS18 and MS20).

pub mod pockets;

use std::fmt::Write as _;

use machine_formats_core::units::FeedMmMin;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assembly::sha256_hex;
use crate::machine_config::at;

/// The newest table format this connector reads and writes.
pub const FORMAT_NEWEST: u32 = 1;
/// A table holds at most this many rows (criterion 35).
pub const MAX_ROWS: usize = 99;
/// A tool's name has at most this many characters; the library tool's limit, guarded by a test in `cnc-core`.
pub const MAX_NAME_CHARS: usize = 40;

/// Why a table is refused: the sentence of `InvalidConfig`, with the field named as a dotted path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TableRefusal(pub String);

fn refused(text: impl Into<String>) -> TableRefusal {
    TableRefusal(text.into())
}

/// The refusal of a `SetToolTable` while the stored file is of a newer format: the file is never rewritten.
#[must_use]
pub fn stored_newer(found: u32) -> TableRefusal {
    refused(format!(
        "The stored tool table is of format {found}, written by a newer version"
    ))
}

fn number_text(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

/// A millimetre value rounded to whole micrometres, like the units of `machine-formats-core`.
fn round_um(mm: f64) -> f64 {
    (mm * 1000.0).round() / 1000.0
}

macro_rules! ranged {
    ($(#[$doc:meta])* $name:ident, $min:expr, $max:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(f64);

        impl $name {
            /// The smallest value.
            pub const MIN: f64 = $min;
            /// The largest value.
            pub const MAX: f64 = $max;

            /// `mm` when it lies within the range, rounded to whole micrometres.
            #[must_use]
            pub fn new(mm: f64) -> Option<Self> {
                (mm.is_finite() && (Self::MIN - 1e-9..=Self::MAX + 1e-9).contains(&mm))
                    .then(|| Self(round_um(mm)))
            }

            /// The value.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let mm = f64::deserialize(d)?;
                Self::new(mm).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        "{} is outside {} to {}",
                        number_text(mm),
                        number_text(Self::MIN),
                        number_text(Self::MAX)
                    ))
                })
            }
        }
    };
}

ranged!(
    /// A tool's length in mm, 0 to 500.
    ToolLength,
    0.0,
    500.0
);
ranged!(
    /// A step-down in mm, 0.1 to 25 (the library tool's range).
    StepDownMm,
    0.1,
    25.0
);

/// A tool number, a whole number from 1 to 99.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct ToolNumber(u8);

impl ToolNumber {
    /// `n` when it is from 1 to 99.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u8::try_from(n)
            .ok()
            .filter(|n| (1..=99).contains(n))
            .map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0 as u32
    }
}

impl<'de> Deserialize<'de> for ToolNumber {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(d)?;
        let whole = value.fract() == 0.0 && (0.0..1e6).contains(&value);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: checked whole, 0 to 1e6
        let found = whole.then(|| Self::new(value as u64)).flatten();
        found.ok_or_else(|| {
            serde::de::Error::custom(format!(
                "{} is not a whole number from 1 to 99",
                number_text(value)
            ))
        })
    }
}

/// A spindle speed in rpm, 1 to 100,000 (the library tool needs at least 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct TableRpm(u32);

impl TableRpm {
    /// The largest value.
    pub const MAX: u32 = machine_formats_core::units::Rpm::MAX;

    /// The value.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl<'de> Deserialize<'de> for TableRpm {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(d)?;
        let ok = value.fract() == 0.0 && (1.0..=f64::from(Self::MAX)).contains(&value);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: checked whole, 1 to 100000
        ok.then_some(Self(value as u32)).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "{} is outside 1 to {}",
                number_text(value),
                Self::MAX
            ))
        })
    }
}

/// One row: the tool's number at this machine, its link to a library tool and its own copy of the values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableTool {
    /// The T number.
    pub number: ToolNumber,
    /// The name, 1 to 40 characters.
    pub name: String,
    /// The library tool this row was made from; a blank row has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_id: Option<String>,
    /// The tool's length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_mm: Option<ToolLength>,
    /// The cutting feed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_mm_min: Option<FeedMmMin>,
    /// The plunge feed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plunge_mm_min: Option<FeedMmMin>,
    /// The spindle speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spindle_rpm: Option<TableRpm>,
    /// The step-down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_down_mm: Option<StepDownMm>,
}

/// The table: a format and its rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolTable {
    /// The format of the table.
    pub format: u32,
    /// The rows.
    pub tools: Vec<TableTool>,
}

fn refusal_of(error: &serde_path_to_error::Error<serde_json::Error>) -> TableRefusal {
    let path = at(error.path());
    let path = if path == "config" {
        "table".to_owned()
    } else {
        path
    };
    let message = error.inner().to_string();
    let unknown = message
        .strip_prefix("unknown field `")
        .and_then(|rest| rest.split_once('`'))
        .map(|(name, _)| name);
    match unknown {
        Some(name) if path == "table" => refused(format!("unknown field {name}")),
        Some(_) => refused(format!("unknown field {path}")),
        None => refused(format!("{path}: {message}")),
    }
}

/// The format of a table value: the format first ("format: 3 was written by a newer version (this one
/// reads 1 to 1)").
fn header(value: &Value) -> Result<u32, TableRefusal> {
    let Some(object) = value.as_object() else {
        return Err(refused("table: expected a JSON object"));
    };
    let format = object
        .get("format")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| refused("format: expected a whole number"))?;
    if format == 0 {
        return Err(refused("format: 0 is not a format"));
    }
    Ok(format)
}

fn check_rules(table: &mut ToolTable) -> Result<(), TableRefusal> {
    if table.tools.len() > MAX_ROWS {
        return Err(refused(format!(
            "tools: {} rows, at most {MAX_ROWS}",
            table.tools.len()
        )));
    }
    for i in 0..table.tools.len() {
        let name = table.tools[i].name.trim().to_owned();
        let count = name.chars().count();
        if count == 0 {
            return Err(refused(format!("tools[{i}].name: is empty")));
        }
        if count > MAX_NAME_CHARS {
            return Err(refused(format!(
                "tools[{i}].name: {count} characters, at most {MAX_NAME_CHARS}"
            )));
        }
        table.tools[i].name = name;
        if table.tools[i].tool_id.as_deref() == Some("") {
            return Err(refused(format!("tools[{i}].tool_id: is empty")));
        }
        for j in 0..i {
            if table.tools[j].number == table.tools[i].number {
                return Err(refused(format!(
                    "tools[{i}].number: {} is used by tools[{j}]",
                    table.tools[i].number.get()
                )));
            }
            if table.tools[i].tool_id.is_some() && table.tools[j].tool_id == table.tools[i].tool_id
            {
                return Err(refused(format!(
                    "tools[{i}].tool_id: {} is used by tools[{j}]",
                    table.tools[i].tool_id.as_deref().unwrap_or_default()
                )));
            }
        }
    }
    Ok(())
}

/// Reads raw JSON as a table: the format first, then every field (an unknown one refused with its path),
/// then the rules between rows. A number no pocket holds is valid.
///
/// # Errors
/// [`TableRefusal`] with the first field that breaks a rule.
pub fn read(value: &Value) -> Result<ToolTable, TableRefusal> {
    let format = header(value)?;
    if format > FORMAT_NEWEST {
        return Err(refused(format!(
            "format: {format} was written by a newer version (this one reads 1 to {FORMAT_NEWEST})"
        )));
    }
    let mut table: ToolTable =
        serde_path_to_error::deserialize(value).map_err(|e| refusal_of(&e))?;
    check_rules(&mut table)?;
    Ok(table)
}

/// The stored file: the JSON it holds and its `base`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldTable {
    /// The JSON of the file, as the answers carry it.
    pub value: Value,
    /// The SHA-256 of the file's bytes, lower-case hex.
    pub base: String,
    /// The format of a file of a newer version: held as it is, never rewritten, every set refused.
    pub newer: Option<u32>,
}

/// A table in the form the file takes: `to_string_pretty` plus one `\n`, read back and written once more.
///
/// # Errors
/// [`TableRefusal`] when the table cannot be written or read back (it does not happen for a table read by [`read`]).
pub fn file_text(table: &ToolTable) -> Result<(String, HeldTable), TableRefusal> {
    let render = |table: &ToolTable| {
        serde_json::to_string_pretty(table)
            .map(|text| text + "\n")
            .map_err(|e| refused(e.to_string()))
    };
    let again: ToolTable =
        serde_json::from_str(&render(table)?).map_err(|e| refused(e.to_string()))?;
    let text = render(&again)?;
    let value = serde_json::from_str(&text).map_err(|e| refused(e.to_string()))?;
    let base = sha256_hex(&text);
    Ok((
        text,
        HeldTable {
            value,
            base,
            newer: None,
        },
    ))
}

/// Reads the stored file at the start. A file of a newer format is held as it is; a file of format 1 that
/// does not read, or one with no readable header, is the caller's to keep aside.
///
/// # Errors
/// [`TableRefusal`] with the cause, for `admin.log`.
pub fn load(bytes: &[u8]) -> Result<HeldTable, TableRefusal> {
    let text = std::str::from_utf8(bytes).map_err(|e| refused(e.to_string()))?;
    let value: Value = serde_json::from_str(text).map_err(|e| refused(e.to_string()))?;
    let format = header(&value)?;
    let newer = if format > FORMAT_NEWEST {
        Some(format)
    } else {
        read(&value)?;
        None
    };
    Ok(HeldTable {
        value,
        base: sha256_hex(text),
        newer,
    })
}

/// The words of `admin.log` for a change: `T5 added`, `T5 length_mm`, `T3 removed`, rows matched by number.
#[must_use]
pub fn changes(old: Option<&ToolTable>, new: &ToolTable) -> Vec<String> {
    let none = Vec::new();
    let old = old.map_or(&none, |t| &t.tools);
    let mut out = Vec::new();
    for row in &new.tools {
        let n = row.number.get();
        let Some(before) = old.iter().find(|r| r.number == row.number) else {
            out.push(format!("T{n} added"));
            continue;
        };
        let fields = [
            ("name", before.name != row.name),
            ("tool_id", before.tool_id != row.tool_id),
            ("length_mm", before.length_mm != row.length_mm),
            ("feed_mm_min", before.feed_mm_min != row.feed_mm_min),
            ("plunge_mm_min", before.plunge_mm_min != row.plunge_mm_min),
            ("spindle_rpm", before.spindle_rpm != row.spindle_rpm),
            ("step_down_mm", before.step_down_mm != row.step_down_mm),
        ];
        for (field, differs) in fields {
            if differs {
                let mut line = String::new();
                let _ = write!(line, "T{n} {field}");
                out.push(line);
            }
        }
    }
    for row in old {
        if !new.tools.iter().any(|r| r.number == row.number) {
            out.push(format!("T{} removed", row.number.get()));
        }
    }
    out
}

/// The linked rows as `(tool_id, number)` pairs and every row's number, blank rows included: what the
/// job numbering needs (criterion 27).
#[must_use]
pub fn numbers(table: &ToolTable) -> (Vec<(String, u32)>, Vec<u32>) {
    let linked = table
        .tools
        .iter()
        .filter_map(|r| r.tool_id.clone().map(|id| (id, r.number.get())))
        .collect();
    let taken = table.tools.iter().map(|r| r.number.get()).collect();
    (linked, taken)
}
