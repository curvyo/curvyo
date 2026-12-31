//! Reads and writes one cutter profile record of kind `cutter` in `machines/`
//! (`specs/0159-cutting-plotter` criteria 2, 18, `adrs.md` PL2) on the shared record envelope
//! (ADR 0097 §4), and merges a synced record by the cutter reader's outcome.

use curvyo_library_core::{
    ConnectionJson, EnvelopeError, Family, MergeReason, NamedArea, RecordMerge, merge_record,
    open_family, pretty, record_file_name, record_id,
};
use serde::{Deserialize, Serialize};

use crate::numbers::{PressurePct, SpeedMmS};
use crate::picks::Carriage;
use crate::profile::{
    CutcutgoSettings, CutterProfile, CutterValues, ForceRange, GpglSettings, OriginCorner,
    OutputFormat,
};
use crate::tools::{Tool, legacy_tools, sorted_tools};

/// The record format this build reads up to: 15 adds `machine_id` in `connection`, the machine on the
/// connector (`specs/0177` MM13), written only when set (otherwise the record is written as 14) and
/// damaged below 15. Format 14 added the `CutcutGo` fields (criterion 90, `adrs.md` PL28),
/// so a build without them skips it as newer. Format 13 may name the output format `dxf`
/// (criterion 82, `adrs.md` PL27), so a build without DXF skips it as newer. Format 12 added the Carriages
/// and GP-GL numbers (criterion 74, `adrs.md` PL26), so a build that knows only the Tools list
/// skips those as newer. Format 11 reads
/// with one carriage and the Silhouette's GP-GL numbers; format 10 (named work areas) and 9 (one
/// work area and mats) still read, with every tool for Design Space SVG and none for HPGL.
pub const RECORD_FORMAT_VERSION: u64 = 15;
/// The first format with `machine_id`, whatever the newest one is.
const MACHINE_FORMAT_VERSION: u64 = 15;
/// The record format written without a machine on the connector.
const NO_MACHINE_FORMAT_VERSION: u64 = 14;
/// The record format of DXF without the `CutcutGo` fields.
const DXF_FORMAT_VERSION: u64 = 13;
/// The record format of the Tools list without carriages.
const TOOLS_FORMAT_VERSION: u64 = 11;
/// The record format of the named work areas without a Tools list.
const WORK_AREAS_FORMAT_VERSION: u64 = 10;
/// The oldest record format this build reads: 9, the first cutter record (PL2).
const OLDEST_FORMAT_VERSION: u64 = 9;
/// The largest record text that is read.
pub const MAX_RECORD_BYTES: usize = 64 * 1024;

/// Why a record was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// Not a valid cutter record: skipped, counted, left untouched.
    #[error("the record is damaged")]
    Damaged,
    /// Written by a newer build: skipped and never overwritten.
    #[error("the record is from a newer version")]
    Newer,
    /// A record of another machine family: that family's reader reads it.
    #[error("the record is of another machine family")]
    OtherFamily,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordJson {
    format_version: u64,
    id: String,
    kind: String,
    modified: i64,
    name: String,
    /// Format 9 only: the one work area of a matless profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    work_area_mm: Option<AreaJson>,
    /// Format 10: the named work areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    work_areas: Vec<NamedAreaJson>,
    origin: String,
    output_format: String,
    force_min: u64,
    force_max: u64,
    max_speed_mm_s: SpeedMmS,
    default_pressure_pct: PressurePct,
    default_speed_mm_s: SpeedMmS,
    /// Format 9 only: the mats ("12x12", "12x24"), each now a work area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mats: Option<Vec<String>>,
    connection: ConnectionJson,
    /// Format 11: the tools the machine has on, in criterion 45's order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<String>>,
    /// Format 12: the tool carriages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    carriages: Option<u64>,
    /// Format 12: the GP-GL step and speed levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gpgl: Option<GpglJson>,
    /// Format 14: the `CutcutGo` Z and margin fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cutcutgo: Option<CutcutgoJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutcutgoJson {
    tool_up_z_mm: f64,
    tool_down_z_mm: f64,
    z_feed_mm_min: u64,
    left_margin_mm: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GpglJson {
    step_um: u64,
    speed_levels: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AreaJson {
    width: f64,
    height: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedAreaJson {
    name: String,
    width_mm: f64,
    height_mm: f64,
}

/// The profile the record file `file_name` holds.
///
/// # Errors
/// [`RecordError::OtherFamily`] for a record of another known family; [`RecordError::Newer`] for
/// a `format_version` above 15 or an unknown `kind`; [`RecordError::Damaged`] for a text over
/// 64 KiB, a JSON or type error, a missing or unknown key, a value out of its range, an unknown
/// spelling, an id that differs from the file name, or invalid values. Nothing is written on read.
pub fn read_record(file_name: &str, text: &str) -> Result<CutterProfile, RecordError> {
    let (value, version) = open_family(
        text,
        MAX_RECORD_BYTES,
        Family::Cutter,
        OLDEST_FORMAT_VERSION,
        RECORD_FORMAT_VERSION,
    )
    .map_err(|error| match error {
        EnvelopeError::Newer => RecordError::Newer,
        EnvelopeError::OtherFamily(_) => RecordError::OtherFamily,
        _ => RecordError::Damaged,
    })?;
    let json: RecordJson = serde_json::from_value(value).map_err(|_| RecordError::Damaged)?;
    if json.kind != Family::Cutter.key() || record_id(file_name) != Some(json.id.as_str()) {
        return Err(RecordError::Damaged);
    }
    let work_areas = if version == OLDEST_FORMAT_VERSION {
        legacy_areas(json.work_area_mm.as_ref(), json.mats.as_deref())
    } else if json.work_area_mm.is_some() || json.mats.is_some() {
        None
    } else {
        json.work_areas
            .iter()
            .map(|a| NamedArea::new(&a.name, a.width_mm, a.height_mm))
            .collect()
    }
    .ok_or(RecordError::Damaged)?;
    let mut values = CutterValues {
        name: json.name,
        work_areas,
        origin: OriginCorner::parse(&json.origin).ok_or(RecordError::Damaged)?,
        output_format: OutputFormat::parse(&json.output_format).ok_or(RecordError::Damaged)?,
        force: ForceRange::new(json.force_min, json.force_max).ok_or(RecordError::Damaged)?,
        max_speed: json.max_speed_mm_s,
        default_pressure: json.default_pressure_pct,
        default_speed: json.default_speed_mm_s,
        connection: json
            .connection
            .read(holds_machine_id(version))
            .ok_or(RecordError::Damaged)?,
        tools: Vec::new(),
        carriages: 1,
        gpgl: GpglSettings::SILHOUETTE,
        cutcutgo: CutcutgoSettings::DEFAULT,
        cut_carriage: Carriage::Tool1,
    };
    match (version, json.cutcutgo) {
        (v, None) if v <= DXF_FORMAT_VERSION => {}
        (v, Some(c)) if v > DXF_FORMAT_VERSION => {
            values.cutcutgo = CutcutgoSettings::new(
                c.tool_up_z_mm,
                c.tool_down_z_mm,
                c.z_feed_mm_min,
                c.left_margin_mm,
            )
            .ok_or(RecordError::Damaged)?;
        }
        _ => return Err(RecordError::Damaged),
    }
    match (version, json.carriages, json.gpgl) {
        (v, None, None) if v <= TOOLS_FORMAT_VERSION => {}
        (v, Some(carriages), Some(gpgl)) if v > TOOLS_FORMAT_VERSION => {
            values.carriages = u8::try_from(carriages).map_err(|_| RecordError::Damaged)?;
            values.gpgl =
                GpglSettings::new(gpgl.step_um, gpgl.speed_levels).ok_or(RecordError::Damaged)?;
        }
        _ => return Err(RecordError::Damaged),
    }
    values.tools = match (version, json.tools) {
        (v, None) if v <= WORK_AREAS_FORMAT_VERSION => legacy_tools(&values),
        (v, Some(ids)) if v > WORK_AREAS_FORMAT_VERSION => {
            let tools: Option<Vec<Tool>> = ids.iter().map(|id| Tool::parse(id)).collect();
            tools.and_then(sorted_tools).ok_or(RecordError::Damaged)?
        }
        _ => return Err(RecordError::Damaged),
    };
    if !values.is_valid() {
        return Err(RecordError::Damaged);
    }
    Ok(CutterProfile {
        id: json.id,
        modified: json.modified,
        values,
    })
}

/// The record text of `profile`: canonical, so read, write, read is the identity.
#[must_use]
pub fn write_record(profile: &CutterProfile) -> String {
    let v = &profile.values;
    pretty(&RecordJson {
        format_version: if v.connection.machine_id.is_some() {
            MACHINE_FORMAT_VERSION
        } else {
            NO_MACHINE_FORMAT_VERSION
        },
        id: profile.id.clone(),
        kind: Family::Cutter.key().to_owned(),
        modified: profile.modified,
        name: v.name.clone(),
        work_area_mm: None,
        work_areas: v
            .work_areas
            .iter()
            .map(|a| NamedAreaJson {
                name: a.name.clone(),
                width_mm: a.area.width_mm(),
                height_mm: a.area.height_mm(),
            })
            .collect(),
        origin: v.origin.key().to_owned(),
        output_format: v.output_format.key().to_owned(),
        force_min: u64::from(v.force.min()),
        force_max: u64::from(v.force.max()),
        max_speed_mm_s: v.max_speed,
        default_pressure_pct: v.default_pressure,
        default_speed_mm_s: v.default_speed,
        mats: None,
        connection: ConnectionJson::from(&v.connection),
        tools: Some(v.tools.iter().map(|t| t.key().to_owned()).collect()),
        carriages: Some(u64::from(v.carriages)),
        gpgl: Some(GpglJson {
            step_um: u64::from(v.gpgl.step_um()),
            speed_levels: u64::from(v.gpgl.speed_levels()),
        }),
        cutcutgo: Some(CutcutgoJson {
            tool_up_z_mm: v.cutcutgo.tool_up_mm(),
            tool_down_z_mm: v.cutcutgo.tool_down_mm(),
            z_feed_mm_min: u64::from(v.cutcutgo.z_feed()),
            left_margin_mm: v.cutcutgo.left_margin_mm(),
        }),
    })
}

/// Whether a record of format `version` may name the machine on the connector.
const fn holds_machine_id(version: u64) -> bool {
    version >= MACHINE_FORMAT_VERSION
}

/// The work areas of a format-9 record: one per mat (its 11.5 in cut area), else its one work
/// area; `None` for an unknown mat or a work area out of range.
fn legacy_areas(work_area: Option<&AreaJson>, mats: Option<&[String]>) -> Option<Vec<NamedArea>> {
    let mats = mats?;
    if mats.is_empty() {
        let area = work_area?;
        return Some(vec![NamedArea::new("Work area", area.width, area.height)?]);
    }
    mats.iter()
        .map(|key| match key.as_str() {
            "12x12" => NamedArea::new("12 x 12 in mat", 292.1, 292.1),
            "12x24" => NamedArea::new("12 x 24 in mat", 292.1, 596.9),
            _ => None,
        })
        .collect()
}

/// Merges the incoming cutter record `incoming` against `local`, the record file `id` holds, by
/// the cutter reader's outcome (criterion 18, ADR 0097 §4).
#[must_use]
pub fn merge_cutter_record(id: &str, incoming: &str, local: Option<&str>) -> RecordMerge {
    let name = record_file_name(id);
    let read = |text: &str| {
        read_record(&name, text)
            .map(|profile| profile.modified)
            .map_err(|error| match error {
                RecordError::Newer => MergeReason::Newer,
                RecordError::OtherFamily => MergeReason::OtherFamily,
                RecordError::Damaged => MergeReason::Damaged,
            })
    };
    merge_record(
        incoming,
        read(incoming),
        local.map(|local| (local, read(local))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::CRICUT_MAKER_3;

    const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

    fn user() -> CutterProfile {
        let mut profile = CRICUT_MAKER_3.profile();
        profile.id = ID.to_owned();
        profile.modified = 1_700_000_000_000;
        profile.values.name = "My Maker".to_owned();
        profile
    }

    /// `specs/0177` criterion 18: a format 15 record keeps its machine when a later format comes.
    #[test]
    fn c18_the_machine_id_belongs_to_format_15_and_every_later_one() {
        let holds = [14, 15, 16, 40].map(holds_machine_id);
        assert_eq!(holds, [false, true, true, true]);
    }

    #[test]
    fn a_record_writes_format_14_of_kind_cutter_and_reads_back() {
        let mut profile = user();
        profile.values.tools.retain(|t| *t != Tool::FoilTool);
        let text = write_record(&profile);
        assert!(text.contains("\"format_version\": 14"), "{text}");
        assert!(
            text.contains("\"tools\": [\n    \"scoring_wheel\""),
            "{text}"
        );
        assert!(text.contains("\"kind\": \"cutter\""));
        let read = read_record(&record_file_name(ID), &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_record(&read), text);
    }

    #[test]
    fn a_laser_record_is_another_family_and_a_damaged_one_is_damaged() {
        let name = record_file_name(ID);
        let laser =
            format!(r#"{{"format_version": 8, "id": "{ID}", "kind": "laser", "modified": 1}}"#);
        assert_eq!(read_record(&name, &laser), Err(RecordError::OtherFamily));
        let text = write_record(&user()).replace("596.9", "5.0");
        assert_eq!(read_record(&name, &text), Err(RecordError::Damaged));
        let newer =
            write_record(&user()).replace("\"format_version\": 14", "\"format_version\": 16");
        assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
        let repeat = write_record(&user()).replace("\"rotary_blade\"", "\"knife_blade\"");
        assert_eq!(
            read_record(&name, &repeat),
            Err(RecordError::Damaged),
            "PL17"
        );
        let unknown = write_record(&user()).replace("\"foil_tool\"", "\"laser\"");
        assert_eq!(read_record(&name, &unknown), Err(RecordError::Damaged));
    }

    /// Criterion 45: a format-10 record has every tool for Design Space SVG, none for HPGL.
    #[test]
    fn a_format_10_record_reads_its_tools_by_its_output_format() {
        let mut maker = user();
        maker.values.tools = Vec::new();
        let old = |profile: &CutterProfile| {
            let text = format_11(&write_record(profile))
                .replace("\"format_version\": 11", "\"format_version\": 10");
            let start = text.find(",\n  \"tools\"").unwrap();
            let end = start + text[start..].find(']').unwrap() + 1;
            format!("{}{}", &text[..start], &text[end..])
        };
        let read = read_record(&record_file_name(ID), &old(&maker)).unwrap();
        assert_eq!(read.values.tools, Tool::ALL);
        maker.values.output_format = OutputFormat::Hpgl;
        let read = read_record(&record_file_name(ID), &old(&maker)).unwrap();
        assert_eq!(read.values.tools, []);
    }

    /// Criterion 82: a DXF profile writes the record and reads back.
    #[test]
    fn c82_a_dxf_record_writes_and_reads_back() {
        let mut profile = crate::builtins::BROTHER_SCANNCUT_SDX.profile();
        profile.id = ID.to_owned();
        let text = write_record(&profile);
        assert!(text.contains("\"output_format\": \"dxf\""), "{text}");
        assert!(text.contains("\"format_version\": 14"), "{text}");
        assert_eq!(read_record(&record_file_name(ID), &text).unwrap(), profile);
    }

    /// `text` of format 14 as format 11: no carriages, GP-GL numbers or `CutcutGo` fields.
    fn format_11(text: &str) -> String {
        let start = text.find(",\n  \"carriages\"").unwrap();
        let end = text.rfind("\n}").unwrap();
        format!("{}{}", &text[..start], &text[end..])
            .replace("\"format_version\": 14", "\"format_version\": 11")
    }

    /// `text` of format 14 as format 13: no `CutcutGo` fields.
    fn format_13(text: &str) -> String {
        let start = text.find(",\n  \"cutcutgo\"").unwrap();
        let end = text.rfind("\n}").unwrap();
        format!("{}{}", &text[..start], &text[end..])
            .replace("\"format_version\": 14", "\"format_version\": 13")
    }

    /// Criterion 90: a `CutcutGo` profile writes record 14 with its fields and reads back; a
    /// format-13 record reads the defaults; Tool down Z above Tool up Z is damaged.
    #[test]
    fn c90_a_cutcutgo_record_keeps_its_z_and_margin_fields() {
        let mut profile = crate::builtins::CRICUT_MAKER_CUTCUTGO.profile();
        profile.id = ID.to_owned();
        profile.values.cutcutgo = CutcutgoSettings::new(1.5, -8.25, 20, 35.0).unwrap();
        let text = write_record(&profile);
        assert!(text.contains("\"output_format\": \"cutcutgo\""), "{text}");
        assert!(text.contains("\"tool_down_z_mm\": -8.25"), "{text}");
        let name = record_file_name(ID);
        assert_eq!(read_record(&name, &text).unwrap(), profile);
        let old = read_record(&name, &format_13(&text)).unwrap();
        assert_eq!(old.values.cutcutgo, CutcutgoSettings::DEFAULT);
        let upside = text.replace("-8.25", "2.0");
        assert_eq!(read_record(&name, &upside), Err(RecordError::Damaged));
        let missing = format_13(&text).replace("\"format_version\": 13", "\"format_version\": 14");
        assert_eq!(read_record(&name, &missing), Err(RecordError::Damaged));
    }

    /// Criterion 74: a GPGL copy writes its carriages and GP-GL numbers and reads them back; a
    /// format-11 record reads with one carriage; Carriages 0 is damaged.
    #[test]
    fn c74_a_gpgl_record_keeps_its_carriages_and_gpgl_numbers() {
        let mut profile = crate::builtins::GRAPHTEC_CE6000_60_PLUS.profile();
        profile.id = ID.to_owned();
        let text = write_record(&profile);
        assert!(
            text.contains("\"carriages\": 1,\n  \"gpgl\": {\n    \"step_um\": 100"),
            "{text}"
        );
        assert_eq!(read_record(&record_file_name(ID), &text).unwrap(), profile);
        let mut cameo = crate::builtins::SILHOUETTE_CAMEO_4.profile();
        cameo.id = ID.to_owned();
        let old = format_11(&write_record(&cameo));
        let read = read_record(&record_file_name(ID), &old).unwrap();
        assert_eq!(read.values.carriages, 1);
        let zero = write_record(&cameo).replace("\"carriages\": 2", "\"carriages\": 0");
        assert_eq!(
            read_record(&record_file_name(ID), &zero),
            Err(RecordError::Damaged)
        );
        let step = write_record(&cameo).replace("\"step_um\": 50", "\"step_um\": 30");
        assert_eq!(
            read_record(&record_file_name(ID), &step),
            Err(RecordError::Damaged)
        );
    }

    /// A format-9 record of the customer's branch build: its mats become its work areas.
    #[test]
    fn a_format_9_record_reads_its_mats_as_work_areas() {
        let text = format!(
            r#"{{"format_version": 9, "id": "{ID}", "kind": "cutter", "modified": 5,
            "name": "Old Maker", "work_area_mm": {{"width": 304.8, "height": 609.6}},
            "origin": "top_left", "output_format": "design_space_svg", "force_min": 1,
            "force_max": 100, "max_speed_mm_s": 800, "default_pressure_pct": 40,
            "default_speed_mm_s": 200, "mats": ["12x12", "12x24"],
            "connection": {{"connector_address": "", "controller_port": "", "baud_rate": 115200}}}}"#
        );
        let read = read_record(&record_file_name(ID), &text).unwrap();
        assert_eq!(
            read.values.work_areas,
            CRICUT_MAKER_3.profile().values.work_areas
        );
    }

    #[test]
    fn the_newer_record_wins_a_merge() {
        let local = user();
        let mut incoming = user();
        incoming.modified += 1;
        incoming.values.name = "From the other device".to_owned();
        let (local, incoming) = (write_record(&local), write_record(&incoming));
        assert_eq!(
            merge_cutter_record(ID, &incoming, Some(&local)),
            RecordMerge::IncomingWins {
                loser: Some(local.clone())
            }
        );
        let laser = format!(r#"{{"format_version": 8, "id": "{ID}", "kind": "laser"}}"#);
        assert_eq!(
            merge_cutter_record(ID, &laser, Some(&local)),
            RecordMerge::SkipIncoming {
                reason: MergeReason::OtherFamily
            }
        );
    }
}
