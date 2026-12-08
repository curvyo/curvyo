//! Reads and writes one CNC tool record `tools/<uuid>.json` of kind `cnc` (`specs/0161-cnc-output`
//! criterion 67, `adrs.md` CN22) on the shared record envelope, and merges a synced record by
//! this reader's outcome.

use curvyo_library_core::{
    EnvelopeError, Family, MergeReason, RecordMerge, merge_record, open_family, pretty,
    record_file_name, record_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::tool_feeds::MAX_FEED_ROWS;
use crate::tools::Tool;
use crate::units::Rpm;

/// The newest tool record format this build reads: 3, which adds `flute_form`, a flat end mill's
/// `centre_cutting` and the `flutes` of a V-bit and a drill (`specs/hhhm-cnc-materials`
/// criteria 6, 7, `adrs.md` MR9); 2 added a V-bit's `cutting_length_mm` (criterion 132, CN50).
/// Format 1 was the first of the `tools/` directory (CN22).
pub const TOOL_FORMAT_VERSION: u64 = 3;
/// The first format with a V-bit's cutting length.
const CUTTING_LENGTH_FORMAT: u64 = 2;
/// The format of every record but a V-bit's: the lowest version that holds the content.
const BASE_FORMAT_VERSION: u64 = 1;
/// The largest tool record text that is read: 64 KiB (criterion 67).
pub const MAX_TOOL_BYTES: usize = 64 * 1024;
/// The directory of the tool records in the app data directory (Frage 433 A).
pub const TOOLS_DIR: &str = "tools";
/// The keys a stored tool may hold.
const TOOL_KEYS: [&str; 15] = [
    "kind",
    "diameter_mm",
    "flutes",
    "feed_mm_min",
    "plunge_mm_min",
    "rpm",
    "step_down_mm",
    "angle_deg",
    "tip_mm",
    "cutting_length_mm",
    "name",
    "named",
    "feeds",
    "flute_form",
    "centre_cutting",
];

/// Whether a stored tool holds a key only format 3 has: `flute_form`, `centre_cutting`, or the
/// `flutes` of a V-bit or a drill.
fn holds_format_3_key(tool: &Map<String, Value>) -> bool {
    let kind = tool.get("kind").and_then(Value::as_str);
    tool.contains_key("flute_form")
        || tool.contains_key("centre_cutting")
        || (tool.contains_key("flutes") && matches!(kind, Some("v_bit" | "drill")))
}

/// One tool of the maker's library: the record's id, its last change and the tool.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryTool {
    /// When it last changed, ms since the epoch: the merge's clock.
    pub modified: i64,
    /// The tool; its id is the record id.
    pub tool: Tool,
}

/// Why a tool record was skipped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    /// Not a valid tool: listed once as "Damaged tool" with this reason, never rewritten.
    #[error("{0}")]
    Damaged(String),
    /// Written by a newer build: listed as "Needs a newer Curvyo", never written.
    #[error("Needs a newer Curvyo")]
    Newer,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordJson {
    format_version: u64,
    id: String,
    kind: String,
    modified: i64,
    tool: Map<String, Value>,
}

fn damaged(reason: &str) -> ToolError {
    ToolError::Damaged(reason.to_owned())
}

/// The tool the record file `file_name` holds.
///
/// # Errors
/// [`ToolError::Newer`] above format 3 or for a `kind` this build does not know;
/// [`ToolError::Damaged`] with one reason for a text over 64 KiB, another family's kind, an
/// unknown key, a value of the wrong type or out of its range (spindle 1 to 100,000 rpm), a name
/// over 40 characters, over 100 Feeds rows or an id that differs from the file name. Nothing is
/// written on read.
pub fn read_tool_record(file_name: &str, text: &str) -> Result<LibraryTool, ToolError> {
    let (value, version) = open_family(
        text,
        MAX_TOOL_BYTES,
        Family::Cnc,
        BASE_FORMAT_VERSION,
        TOOL_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => ToolError::Newer,
        EnvelopeError::TooLarge => damaged("The file is over 64 KiB."),
        EnvelopeError::OtherFamily(_) | EnvelopeError::NotJson | EnvelopeError::BadVersion => {
            damaged("The file is not a CNC tool record.")
        }
    })?;
    let json: RecordJson = serde_json::from_value(value)
        .map_err(|_| damaged("A value is missing, unknown or of the wrong type."))?;
    if record_id(file_name) != Some(json.id.as_str()) {
        return Err(damaged("The id differs from the file name."));
    }
    // A key of a later format in an earlier record is damage, as a build that reads only the
    // earlier format refuses the key as unknown.
    let late_key = (version < CUTTING_LENGTH_FORMAT && json.tool.contains_key("cutting_length_mm"))
        || (version < 3 && holds_format_3_key(&json.tool));
    if late_key || json.tool.keys().any(|k| !TOOL_KEYS.contains(&k.as_str())) {
        return Err(damaged("A value is missing, unknown or of the wrong type."));
    }
    let rows = json
        .tool
        .get("feeds")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    if rows > MAX_FEED_ROWS {
        return Err(damaged("The tool holds over 100 Feeds rows."));
    }
    if json.tool.get("rpm").and_then(Value::as_u64) == Some(0) {
        return Err(damaged("Spindle is 1 to 100,000 rpm."));
    }
    let mut entry = json.tool;
    entry.insert("id".into(), Value::from(json.id.as_str()));
    let max = Rpm::new(u64::from(Rpm::MAX)).ok_or_else(|| damaged(""))?;
    match Tool::of_json(&Value::Object(entry), max) {
        Some((tool, 0)) => Ok(LibraryTool {
            modified: json.modified,
            tool,
        }),
        _ => Err(damaged(
            "A value is out of its range or a name is too long.",
        )),
    }
}

/// The record text of `tool`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_tool_record(tool: &LibraryTool) -> String {
    let mut entry = match tool.tool.to_json() {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    entry.remove("id");
    // The lowest format that holds the content (CN50): 3 for a record with a key of format 3,
    // 2 for a V-bit's cutting length, else 1; every earlier record is written as it was.
    let format_version = if holds_format_3_key(&entry) {
        TOOL_FORMAT_VERSION
    } else if entry.contains_key("cutting_length_mm") {
        CUTTING_LENGTH_FORMAT
    } else {
        BASE_FORMAT_VERSION
    };
    pretty(&RecordJson {
        format_version,
        id: tool.tool.id.clone(),
        kind: Family::Cnc.key().to_owned(),
        modified: tool.modified,
        tool: entry,
    })
}

/// Merges the incoming tool record `incoming` against `local`, the record file `id` holds, by
/// this reader's outcome (criterion 67, `0116`).
#[must_use]
pub fn merge_tool_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_tool_record(&name, text)
            .map(|tool| tool.modified)
            .map_err(|error| match error {
                ToolError::Newer => MergeReason::Newer,
                ToolError::Damaged(_) => MergeReason::Damaged,
            })
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}
