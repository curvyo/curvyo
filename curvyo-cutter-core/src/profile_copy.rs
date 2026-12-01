//! The cutter profile copy of a plotter page (`specs/0159-cutting-plotter` criterion 17, ADR 0039
//! via `adrs.md` PL3): the opaque `mfg_profile` map, every value read on its own with the default
//! built-in's value on damage.

use curvyo_document_core::{PageAnchor, PageCorner};
use curvyo_library_core::{Connection, NamedArea, areas_of, areas_value};
use serde_json::{Map, Value};

use crate::builtins::{DEFAULT_BUILTIN, builtin};
use crate::numbers::{PressurePct, SpeedMmS};
use crate::profile::{
    CutcutgoSettings, CutterProfile, CutterValues, ForceRange, GpglSettings, OriginCorner,
    OutputFormat,
};
use crate::tools::{Tool, legacy_tools, sorted_tools};

const ID: &str = "id";
const NAME: &str = "name";
const WORK_AREAS: &str = "work_areas";
const ORIGIN: &str = "origin";
const OUTPUT_FORMAT: &str = "output_format";
const FORCE_MIN: &str = "force_min";
const FORCE_MAX: &str = "force_max";
const MAX_SPEED: &str = "max_speed_mm_s";
const DEFAULT_PRESSURE: &str = "default_pressure_pct";
const DEFAULT_SPEED: &str = "default_speed_mm_s";
/// The Tools list (criterion 54): absent in a copy of format 78 or lower.
const TOOLS: &str = "tools";
/// The tool carriages (criterion 74): written on a GPGL copy only.
const CARRIAGES: &str = "carriages";
/// The GP-GL step and speed levels `{ step_um, speed_levels }` (criterion 74): GPGL copies only.
const GPGL: &str = "gpgl";
/// The `CutcutGo` fields `{ tool_up_z_mm, tool_down_z_mm, z_feed_mm_min, left_margin_mm }`
/// (criterion 90): `CutcutGo` copies only.
const CUTCUTGO: &str = "cutcutgo";

/// The copy a plotter page uses: the library id it came from and the copied values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutterCopy {
    /// The record it came from; `None` for a missing id.
    pub id: Option<String>,
    /// The copied values.
    pub values: CutterValues,
}

impl CutterCopy {
    /// The copy of `profile`.
    #[must_use]
    pub fn of(profile: &CutterProfile) -> Self {
        Self {
            id: Some(profile.id.clone()),
            values: profile.values.clone(),
        }
    }
}

/// The point a plotter page keeps when its size changes (ADR 0098 decision 1): the machine's
/// origin corner, which the exports count from.
#[must_use]
pub fn resize_anchor(copy: &CutterCopy) -> PageAnchor {
    PageAnchor::Corner(PageCorner {
        right: false,
        bottom: copy.values.origin == OriginCorner::BottomLeft,
    })
}

/// Whether the page's `copy` differs from the library `record` it names (ADR 0098 decision 5):
/// the values, not the page size, which follows the page's work area.
#[must_use]
pub fn differs(copy: &CutterCopy, record: &CutterProfile) -> bool {
    // The connection lives in the record only (the Machines tab writes it, no step).
    // The Cut carriage is not stored: a copy of an own machine reads Tool 1 whatever the record.
    let plain = |v: &CutterValues| CutterValues {
        connection: Connection::default(),
        cut_carriage: crate::Carriage::Tool1,
        ..v.clone()
    };
    plain(&copy.values) != plain(&record.values)
}

/// A copy as read and how many of its values were damaged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRead {
    /// The copy.
    pub copy: CutterCopy,
    /// How many present values did not read.
    pub damaged: usize,
}

/// The copy `stored` holds; no copy reads as the default built-in. A damaged value reads as the
/// built-in's (the copy's own built-in when its id names one), counted.
#[must_use]
pub fn read_copy(stored: Option<&Map<String, Value>>) -> CopyRead {
    let default = DEFAULT_BUILTIN.profile();
    let Some(stored) = stored else {
        return CopyRead {
            copy: CutterCopy::of(&default),
            damaged: 0,
        };
    };
    let id = stored.get(ID).and_then(Value::as_str).map(str::to_owned);
    let base = id.as_deref().and_then(builtin).unwrap_or(default).values;
    let mut damaged = 0;
    let mut v = base;
    let mut read = |key: &str, parse: &dyn Fn(&Value) -> Option<Read>| -> Option<Read> {
        let value = stored.get(key)?;
        let read = parse(value);
        if read.is_none() {
            damaged += 1;
        }
        read
    };
    let name = read(NAME, &|x| {
        x.as_str()
            .filter(|n| valid_name(n))
            .map(|n| Read::Text(n.to_owned()))
    });
    let num = |x: &Value| x.as_u64().map(Read::Number);
    let areas = read(WORK_AREAS, &|x| areas_of(x).map(Read::Areas));
    let origin = read(ORIGIN, &|x| {
        x.as_str().and_then(OriginCorner::parse).map(Read::Origin)
    });
    let format = read(OUTPUT_FORMAT, &|x| {
        x.as_str().and_then(OutputFormat::parse).map(Read::Format)
    });
    let force = (read(FORCE_MIN, &num), read(FORCE_MAX, &num));
    let max_speed = read(MAX_SPEED, &|x| {
        x.as_u64().and_then(SpeedMmS::new).map(Read::Speed)
    });
    let pressure = read(DEFAULT_PRESSURE, &|x| {
        x.as_u64().and_then(PressurePct::new).map(Read::Pressure)
    });
    let speed = read(DEFAULT_SPEED, &|x| {
        x.as_u64().and_then(SpeedMmS::new).map(Read::Speed)
    });
    if let Some(Read::Text(name)) = name {
        v.name = name;
    }
    if let Some(Read::Areas(areas)) = areas {
        v.work_areas = areas;
    }
    if let Some(Read::Origin(origin)) = origin {
        v.origin = origin;
    }
    if let Some(Read::Format(format)) = format {
        v.output_format = format;
    }
    if let (Some(Read::Number(min)), Some(Read::Number(max))) = force {
        match ForceRange::new(min, max) {
            Some(force) => v.force = force,
            None => damaged += 1,
        }
    }
    if let Some(Read::Speed(s)) = max_speed {
        v.max_speed = s;
    }
    if let Some(Read::Pressure(p)) = pressure {
        v.default_pressure = p;
    }
    if let Some(Read::Speed(s)) = speed {
        v.default_speed = s;
    }
    v.tools = match stored.get(TOOLS) {
        // A copy from before the Tools list: every tool on Design Space SVG, none on HPGL.
        None => legacy_tools(&v),
        Some(value) => tools_of(value).unwrap_or_else(|| {
            damaged += 1;
            v.tools.clone()
        }),
    };
    if let Some(value) = stored.get(CARRIAGES) {
        match value.as_u64().filter(|n| (1..=2).contains(n)) {
            // invariant: 1 or 2
            Some(n) => v.carriages = u8::try_from(n).unwrap_or(1),
            None => damaged += 1,
        }
    }
    if let Some(value) = stored.get(GPGL) {
        match gpgl_of(value) {
            Some(gpgl) => v.gpgl = gpgl,
            None => damaged += 1,
        }
    }
    damaged += read_cutcutgo(stored, &mut v);
    if v.default_speed > v.max_speed {
        v.default_speed = v.max_speed;
        damaged += 1;
    }
    CopyRead {
        copy: CutterCopy { id, values: v },
        damaged,
    }
}

/// The `mfg_profile` map of `copy`.
#[must_use]
pub fn write_copy(copy: &CutterCopy) -> Map<String, Value> {
    let v = &copy.values;
    let mut map = Map::new();
    if let Some(id) = &copy.id {
        map.insert(ID.to_owned(), Value::from(id.as_str()));
    }
    map.insert(NAME.to_owned(), Value::from(v.name.as_str()));
    map.insert(WORK_AREAS.to_owned(), areas_value(&v.work_areas));
    map.insert(ORIGIN.to_owned(), Value::from(v.origin.key()));
    map.insert(OUTPUT_FORMAT.to_owned(), Value::from(v.output_format.key()));
    map.insert(FORCE_MIN.to_owned(), Value::from(v.force.min()));
    map.insert(FORCE_MAX.to_owned(), Value::from(v.force.max()));
    map.insert(MAX_SPEED.to_owned(), Value::from(v.max_speed.get()));
    map.insert(
        DEFAULT_PRESSURE.to_owned(),
        Value::from(v.default_pressure.get()),
    );
    map.insert(DEFAULT_SPEED.to_owned(), Value::from(v.default_speed.get()));
    map.insert(
        TOOLS.to_owned(),
        Value::from(v.tools.iter().map(|t| t.key()).collect::<Vec<_>>()),
    );
    if v.output_format == OutputFormat::Gpgl {
        map.insert(CARRIAGES.to_owned(), Value::from(v.carriages));
        let mut gpgl = Map::new();
        gpgl.insert("step_um".to_owned(), Value::from(v.gpgl.step_um()));
        gpgl.insert(
            "speed_levels".to_owned(),
            Value::from(v.gpgl.speed_levels()),
        );
        map.insert(GPGL.to_owned(), Value::Object(gpgl));
    }
    if v.output_format == OutputFormat::CutcutGo {
        let c = v.cutcutgo;
        let mut z = Map::new();
        z.insert("tool_up_z_mm".to_owned(), Value::from(c.tool_up_mm()));
        z.insert("tool_down_z_mm".to_owned(), Value::from(c.tool_down_mm()));
        z.insert("z_feed_mm_min".to_owned(), Value::from(c.z_feed()));
        z.insert("left_margin_mm".to_owned(), Value::from(c.left_margin_mm()));
        map.insert(CUTCUTGO.to_owned(), Value::Object(z));
    }
    map
}

/// Reads the `CutcutGo` fields of `stored` into `v`; 1 when they are damaged (criterion 90: a
/// Tool down Z above Tool up Z reads as the defaults), else 0.
fn read_cutcutgo(stored: &Map<String, Value>, v: &mut CutterValues) -> usize {
    let Some(value) = stored.get(CUTCUTGO) else {
        return 0;
    };
    if let Some(c) = cutcutgo_of(value) {
        v.cutcutgo = c;
        0
    } else {
        v.cutcutgo = CutcutgoSettings::DEFAULT;
        1
    }
}

/// The stored `CutcutGo` fields, `None` for a map that does not read.
fn cutcutgo_of(value: &Value) -> Option<CutcutgoSettings> {
    let map = value.as_object()?;
    CutcutgoSettings::new(
        map.get("tool_up_z_mm")?.as_f64()?,
        map.get("tool_down_z_mm")?.as_f64()?,
        map.get("z_feed_mm_min")?.as_u64()?,
        map.get("left_margin_mm")?.as_f64()?,
    )
}

/// The stored GP-GL numbers, `None` for a map that does not read.
fn gpgl_of(value: &Value) -> Option<GpglSettings> {
    let map = value.as_object()?;
    GpglSettings::new(
        map.get("step_um")?.as_u64()?,
        map.get("speed_levels")?.as_u64()?,
    )
}

/// A stored Tools list, `None` for one that is no list of known ids each once.
fn tools_of(value: &Value) -> Option<Vec<Tool>> {
    let tools: Option<Vec<Tool>> = value
        .as_array()?
        .iter()
        .map(|id| id.as_str().and_then(Tool::parse))
        .collect();
    tools.and_then(sorted_tools)
}

/// One value as read.
enum Read {
    Text(String),
    Areas(Vec<NamedArea>),
    Number(u64),
    Origin(OriginCorner),
    Format(OutputFormat),
    Speed(SpeedMmS),
    Pressure(PressurePct),
}

fn valid_name(name: &str) -> bool {
    (1..=crate::profile::MAX_NAME_CHARS).contains(&name.trim().chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_its_origin_corner() {
        let maker = crate::builtins::DEFAULT_BUILTIN.profile();
        let mut copy = CutterCopy::of(&maker);
        assert_eq!(
            resize_anchor(&copy),
            PageAnchor::Corner(PageCorner::default())
        );
        copy.values.origin = OriginCorner::BottomLeft;
        assert_eq!(
            resize_anchor(&copy),
            PageAnchor::Corner(PageCorner {
                right: false,
                bottom: true
            })
        );
        assert!(differs(&copy, &maker));
        assert!(!differs(&CutterCopy::of(&maker), &maker));
    }
    use crate::builtins::GENERIC_HPGL_CUTTER;

    #[test]
    fn a_copy_writes_and_reads_back() {
        let copy = CutterCopy::of(&GENERIC_HPGL_CUTTER.profile());
        let read = read_copy(Some(&write_copy(&copy)));
        assert_eq!(read, CopyRead { copy, damaged: 0 });
        assert_eq!(read_copy(None).copy.values.name, "Cricut Maker 3");
    }

    /// Criterion 90: a `CutcutGo` copy keeps its fields; Tool down Z above Tool up Z reads as
    /// the defaults, counted.
    #[test]
    fn c90_a_cutcutgo_copy_keeps_its_fields_and_reads_a_bad_pair_as_the_defaults() {
        let mut copy = CutterCopy::of(&crate::builtins::CRICUT_MAKER_CUTCUTGO.profile());
        copy.values.cutcutgo = CutcutgoSettings::new(2.0, -5.0, 30, 50.0).unwrap();
        let mut map = write_copy(&copy);
        assert_eq!(map[CUTCUTGO]["left_margin_mm"], 50.0);
        assert_eq!(read_copy(Some(&map)), CopyRead { copy, damaged: 0 });
        map[CUTCUTGO]["tool_down_z_mm"] = Value::from(3.0);
        let read = read_copy(Some(&map));
        assert_eq!(read.damaged, 1);
        assert_eq!(read.copy.values.cutcutgo, CutcutgoSettings::DEFAULT);
        let hpgl = write_copy(&CutterCopy::of(&GENERIC_HPGL_CUTTER.profile()));
        assert!(!hpgl.contains_key(CUTCUTGO), "CutcutGo copies only");
    }

    #[test]
    fn a_damaged_value_reads_as_its_builtin_value() {
        let copy = CutterCopy::of(&GENERIC_HPGL_CUTTER.profile());
        let mut map = write_copy(&copy);
        map.insert(OUTPUT_FORMAT.into(), Value::from("fcm"));
        map.insert(DEFAULT_PRESSURE.into(), Value::from(400));
        let read = read_copy(Some(&map));
        assert_eq!(read.damaged, 2);
        assert_eq!(read.copy.values.output_format, OutputFormat::Hpgl);
        assert_eq!(read.copy.values.default_pressure.get(), 40);
    }

    #[test]
    fn a_copy_carries_its_tools_and_an_old_one_reads_them_by_its_format() {
        let mut copy = CutterCopy::of(&crate::builtins::CRICUT_MAKER_3.profile());
        copy.values.tools = vec![Tool::DebossingTip];
        let mut map = write_copy(&copy);
        assert_eq!(read_copy(Some(&map)).copy, copy, "criterion 54");
        map.remove(TOOLS);
        assert_eq!(read_copy(Some(&map)).copy.values.tools, Tool::ALL);
        map.insert(TOOLS.into(), Value::from(vec!["laser"]));
        let read = read_copy(Some(&map));
        assert_eq!((read.copy.values.tools.len(), read.damaged), (7, 1));
        let mut hpgl = write_copy(&CutterCopy::of(&GENERIC_HPGL_CUTTER.profile()));
        hpgl.remove(TOOLS);
        assert_eq!(read_copy(Some(&hpgl)).copy.values.tools, []);
    }

    /// Criterion 74: a GPGL copy stores its carriages and GP-GL numbers; Carriages 0 and 3 read
    /// as the built-in's with a count; another format's copy writes neither.
    #[test]
    fn c74_a_gpgl_copy_keeps_its_carriages_and_gpgl_numbers() {
        let copy = CutterCopy::of(&crate::builtins::SILHOUETTE_CAMEO_4.profile());
        let mut map = write_copy(&copy);
        assert_eq!(map[CARRIAGES], 2);
        assert_eq!(map[GPGL]["step_um"], 50);
        assert_eq!(read_copy(Some(&map)).copy, copy);
        for bad in [0, 3] {
            map.insert(CARRIAGES.into(), Value::from(bad));
            let read = read_copy(Some(&map));
            assert_eq!((read.copy.values.carriages, read.damaged), (2, 1));
        }
        assert!(!write_copy(&CutterCopy::of(&GENERIC_HPGL_CUTTER.profile())).contains_key(GPGL));
    }
}
