//! The CNC profile copy of a CNC page (`specs/0161-cnc-output` criterion 20, ADR 0039 via
//! `adrs.md` CN2): the opaque `mfg_profile` map, every value read on its own with the default
//! built-in's value on damage; the tool change values (criterion 82) default to the machine's.
//! The connection stays on the record.

use curvyo_document_core::{DocumentSize, Length, PageAnchor, PageCorner};
use curvyo_library_core::{Connection, ProgramLines, limited};
use serde_json::{Map, Value};

use crate::builtins::{DEFAULT_BUILTIN, builtin};
use crate::gcode::OutputFormat;
use crate::profile::{
    CncProfile, CncValues, MAX_NAME_CHARS, MIN_SAFE_HEIGHT_MM, WORK_AREA_MM, Z_TRAVEL_MM,
};
use crate::tool_change::{MIN_PROBE_DISTANCE_MM, ToolChange};
use crate::units::{AccelMmS2, FeedMmMin, PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

const ID: &str = "id";
const NAME: &str = "name";
const OUTPUT_FORMAT: &str = "output_format";
const WIDTH: &str = "work_width_mm";
const HEIGHT: &str = "work_height_mm";
const Z_TRAVEL: &str = "z_travel_mm";
const SPINDLE_MIN: &str = "spindle_min_rpm";
const SPINDLE_MAX: &str = "spindle_max_rpm";
const MAX_RATE: &str = "max_rate_mm_min";
const ACCELERATION: &str = "acceleration_mm_s2";
const SAFE_HEIGHT: &str = "safe_height_mm";
const CHANGE_HEIGHT: &str = "change_height_mm";
const SPIN_UP: &str = "spin_up_s";
const PROBE: &str = "probe";
const PLATE: &str = "probe_plate_mm";
const PROBE_FEED: &str = "probe_feed_mm_min";
const PROBE_DISTANCE: &str = "probe_distance_mm";
const PROGRAM_HEADER: &str = "program_header";
const PROGRAM_FOOTER: &str = "program_footer";
const CHANGE_SETUP: &str = "change_setup";
const CHANGER: &str = "changer";

/// The copy a CNC page uses: the library id it came from and the copied values.
#[derive(Debug, Clone, PartialEq)]
pub struct CncCopy {
    /// The record it came from; `None` for a missing id.
    pub id: Option<String>,
    /// The copied values (the connection is the default: it lives on the record).
    pub values: CncValues,
}

impl CncCopy {
    /// The copy of `profile`.
    #[must_use]
    pub fn of(profile: &CncProfile) -> Self {
        Self {
            id: Some(profile.id.clone()),
            values: profile.values.clone(),
        }
    }
}

/// The point a CNC page keeps when its size changes (ADR 0098 decision 1): the front-left
/// corner, the work zero the G-code counts from (CN10).
#[must_use]
pub fn resize_anchor(copy: &CncCopy) -> PageAnchor {
    let _ = copy;
    PageAnchor::Corner(PageCorner {
        right: false,
        bottom: true,
    })
}

/// Whether the page's `copy` differs from the library `record` it names (ADR 0098 decision 5):
/// the values, the work area among them.
#[must_use]
pub fn differs(copy: &CncCopy, record: &CncProfile) -> bool {
    // The connection lives in the record only (the Machines tab writes it, no step).
    let plain = |v: &CncValues| CncValues {
        connection: Connection::default(),
        ..v.clone()
    };
    plain(&copy.values) != plain(&record.values)
}

/// A copy as read and how many of its values were damaged.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyRead {
    /// The copy.
    pub copy: CncCopy,
    /// How many present values did not read.
    pub damaged: usize,
}

fn mm_in(value: &Value, (min, max): (f64, f64)) -> Option<Length> {
    value
        .as_f64()
        .filter(|v| (min..=max).contains(v))
        .map(Length::from_mm)
}

fn triple<T>(value: &Value, make: fn(f64) -> Option<T>) -> Option<[T; 3]> {
    let items = value.as_array().filter(|a| a.len() == 3)?;
    let mut out = items.iter().map(|v| v.as_f64().and_then(make));
    Some([out.next()??, out.next()??, out.next()??])
}

/// Reads the spindle range of a copy into `v`: the maximum, then the minimum, which reads 0 when it
/// is absent or above the maximum (`specs/hhhm-cnc-materials` criterion 20); how many values were
/// damaged.
fn read_spindle(stored: &Map<String, Value>, v: &mut CncValues) -> usize {
    let mut damaged = 0;
    if let Some(value) = stored.get(SPINDLE_MAX) {
        match value.as_u64().and_then(Rpm::new) {
            Some(max) => v.spindle_max = max,
            None => damaged += 1,
        }
    }
    v.spindle_min = Rpm::new(0).unwrap_or(v.spindle_max);
    if let Some(value) = stored.get(SPINDLE_MIN) {
        let max = v.spindle_max;
        match value.as_u64().and_then(Rpm::new).filter(|r| *r <= max) {
            Some(min) => v.spindle_min = min,
            None => damaged += 1,
        }
    }
    damaged
}

/// Reads the header and footer lines of a copy into `program` (ADR hg07): the texts of each list,
/// what is no text counted; how many values were damaged.
fn read_program(stored: &Map<String, Value>, program: &mut ProgramLines) -> usize {
    let mut damaged = 0;
    for (key, lines) in [
        (PROGRAM_HEADER, &mut program.header),
        (PROGRAM_FOOTER, &mut program.footer),
    ] {
        let Some(value) = stored.get(key) else {
            continue;
        };
        let Some(list) = value.as_array() else {
            damaged += 1;
            continue;
        };
        let texts: Vec<String> = list
            .iter()
            .filter_map(|line| line.as_str().map(str::to_owned))
            .collect();
        damaged += list.len() - texts.len();
        *lines = limited(texts);
    }
    damaged
}

/// The copy `stored` holds; no copy reads as the default built-in. A damaged value reads as the
/// built-in's (the copy's own built-in when its id names one), counted.
#[must_use]
pub fn read_copy(stored: Option<&Map<String, Value>>) -> CopyRead {
    let default = DEFAULT_BUILTIN.profile();
    let Some(stored) = stored else {
        return CopyRead {
            copy: CncCopy::of(&default),
            damaged: 0,
        };
    };
    let id = stored.get(ID).and_then(Value::as_str).map(str::to_owned);
    let mut v = id.as_deref().and_then(builtin).unwrap_or(default).values;
    let mut damaged = read_spindle(stored, &mut v);
    let mut take = |key: &str, ok: &mut dyn FnMut(&Value) -> bool| {
        if let Some(value) = stored.get(key)
            && !ok(value)
        {
            damaged += 1;
        }
    };
    take(NAME, &mut |x| {
        x.as_str()
            .filter(|n| (1..=MAX_NAME_CHARS).contains(&n.trim().chars().count()))
            .map(|n| n.clone_into(&mut v.name))
            .is_some()
    });
    take(OUTPUT_FORMAT, &mut |x| {
        x.as_str()
            .and_then(OutputFormat::parse)
            .map(|f| v.output_format = f)
            .is_some()
    });
    let (mut width, mut height) = (v.work_area.width, v.work_area.height);
    take(WIDTH, &mut |x| {
        mm_in(x, WORK_AREA_MM).map(|l| width = l).is_some()
    });
    take(HEIGHT, &mut |x| {
        mm_in(x, WORK_AREA_MM).map(|l| height = l).is_some()
    });
    v.work_area = DocumentSize::from_mm(width.as_mm(), height.as_mm());
    take(Z_TRAVEL, &mut |x| {
        mm_in(x, Z_TRAVEL_MM).map(|l| v.z_travel = l).is_some()
    });
    take(MAX_RATE, &mut |x| {
        triple(x, FeedMmMin::new).map(|r| v.max_rate = r).is_some()
    });
    take(ACCELERATION, &mut |x| {
        triple(x, AccelMmS2::new)
            .map(|a| v.acceleration = a)
            .is_some()
    });
    let z = v.z_travel.as_mm();
    take(SAFE_HEIGHT, &mut |x| {
        mm_in(x, (MIN_SAFE_HEIGHT_MM, z))
            .map(|l| v.safe_height = l)
            .is_some()
    });
    // A copy without the change values (before slice 6) reads the defaults of its machine.
    let mut c = ToolChange::default_for(v.safe_height, v.z_travel);
    let safe = v.safe_height.as_mm();
    take(CHANGE_HEIGHT, &mut |x| {
        mm_in(x, (safe, z)).map(|l| c.change_height = l).is_some()
    });
    take(SPIN_UP, &mut |x| {
        x.as_f64()
            .and_then(SpinUpS::new)
            .map(|s| c.spin_up = s)
            .is_some()
    });
    take(PROBE, &mut |x| x.as_bool().map(|p| c.probe = p).is_some());
    take(PLATE, &mut |x| {
        x.as_f64()
            .and_then(PlateMm::new)
            .map(|p| c.plate = p)
            .is_some()
    });
    take(PROBE_FEED, &mut |x| {
        x.as_f64()
            .and_then(ProbeFeedMmMin::new)
            .map(|f| c.probe_feed = f)
            .is_some()
    });
    take(PROBE_DISTANCE, &mut |x| {
        mm_in(x, (MIN_PROBE_DISTANCE_MM, z))
            .map(|l| c.probe_distance = l)
            .is_some()
    });
    v.change = c;
    damaged += read_program(stored, &mut v.program);
    // A description that does not read is no description (never a guessed one), counted.
    v.change_setup = None;
    if let Some(value) = stored.get(CHANGE_SETUP) {
        v.change_setup = crate::change_setup_file::read_setup(value);
        damaged += usize::from(v.change_setup.is_none());
    }
    v.changer = None;
    if let Some(value) = stored.get(CHANGER) {
        v.changer = crate::changer_file::read_changer(value).map(Box::new);
        damaged += usize::from(v.changer.is_none());
    }
    CopyRead {
        copy: CncCopy { id, values: v },
        damaged,
    }
}

/// The `mfg_profile` map of `copy`.
#[must_use]
pub fn write_copy(copy: &CncCopy) -> Map<String, Value> {
    let v = &copy.values;
    let mut map = Map::new();
    if let Some(id) = &copy.id {
        map.insert(ID.to_owned(), Value::from(id.as_str()));
    }
    map.insert(NAME.to_owned(), Value::from(v.name.as_str()));
    map.insert(OUTPUT_FORMAT.to_owned(), Value::from(v.output_format.key()));
    map.insert(WIDTH.to_owned(), Value::from(v.work_area.width.as_mm()));
    map.insert(HEIGHT.to_owned(), Value::from(v.work_area.height.as_mm()));
    map.insert(Z_TRAVEL.to_owned(), Value::from(v.z_travel.as_mm()));
    map.insert(SPINDLE_MIN.to_owned(), Value::from(v.spindle_min.get()));
    map.insert(SPINDLE_MAX.to_owned(), Value::from(v.spindle_max.get()));
    map.insert(
        MAX_RATE.to_owned(),
        Value::from(v.max_rate.map(FeedMmMin::get).to_vec()),
    );
    map.insert(
        ACCELERATION.to_owned(),
        Value::from(v.acceleration.map(AccelMmS2::get).to_vec()),
    );
    map.insert(SAFE_HEIGHT.to_owned(), Value::from(v.safe_height.as_mm()));
    let c = &v.change;
    map.insert(
        CHANGE_HEIGHT.to_owned(),
        Value::from(c.change_height.as_mm()),
    );
    map.insert(SPIN_UP.to_owned(), Value::from(c.spin_up.get()));
    map.insert(PROBE.to_owned(), Value::from(c.probe));
    map.insert(PLATE.to_owned(), Value::from(c.plate.get()));
    map.insert(PROBE_FEED.to_owned(), Value::from(c.probe_feed.get()));
    map.insert(
        PROBE_DISTANCE.to_owned(),
        Value::from(c.probe_distance.as_mm()),
    );
    // Written only when not empty, so a page without lines stores what it stored before (ADR
    // hg07, feature `cnc.program_lines`).
    for (key, lines) in [
        (PROGRAM_HEADER, &v.program.header),
        (PROGRAM_FOOTER, &v.program.footer),
    ] {
        if !lines.is_empty() {
            map.insert(key.to_owned(), Value::from(lines.clone()));
        }
    }
    if let Some(setup) = &v.change_setup {
        map.insert(
            CHANGE_SETUP.to_owned(),
            crate::change_setup_file::write_setup(setup),
        );
    }
    if let Some(changer) = &v.changer {
        map.insert(
            CHANGER.to_owned(),
            crate::changer_file::write_changer(changer),
        );
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::GENERIC_GRBL_ROUTER;

    #[test]
    fn a_cnc_page_keeps_its_front_left_and_differs_by_value() {
        let router = GENERIC_GRBL_ROUTER.profile();
        let mut copy = CncCopy::of(&router);
        assert_eq!(
            resize_anchor(&copy),
            PageAnchor::Corner(PageCorner {
                right: false,
                bottom: true
            })
        );
        assert!(!differs(&copy, &router));
        copy.values.name = "Mine".to_owned();
        assert!(differs(&copy, &router));
    }

    #[test]
    fn a_copy_writes_and_reads_back() {
        let copy = CncCopy::of(&GENERIC_GRBL_ROUTER.profile());
        let read = read_copy(Some(&write_copy(&copy)));
        assert_eq!(read, CopyRead { copy, damaged: 0 });
        assert_eq!(read_copy(None).copy.values.name, "Generic GRBL router");
    }

    #[test]
    fn a_damaged_value_reads_as_its_builtin_value() {
        let copy = CncCopy::of(&GENERIC_GRBL_ROUTER.profile());
        let mut map = write_copy(&copy);
        map.insert(SAFE_HEIGHT.into(), Value::from(500.0));
        map.insert(MAX_RATE.into(), Value::from(vec![1.0, 0.0]));
        // `specs/0161` criterion 82: Plate thickness -1 mm reads as the default, counted.
        map.insert(PLATE.into(), Value::from(-1.0));
        let read = read_copy(Some(&map));
        assert_eq!(read.damaged, 3);
        assert_eq!(read.copy.values.change.plate.get(), 10.0);
        assert_eq!(read.copy.values.safe_height.as_mm(), 5.0);
        assert_eq!(read.copy.values.max_rate[0].get(), 500.0);
    }

    /// `specs/hhhm-cnc-materials` criterion 20: a copy without a spindle minimum reads 0, one above
    /// the maximum reads 0 and is counted.
    #[test]
    fn a_missing_spindle_minimum_reads_0_and_one_above_the_maximum_reads_0_counted() {
        let mut copy = CncCopy::of(&GENERIC_GRBL_ROUTER.profile());
        copy.values.spindle_min = Rpm::new(2_000).unwrap();
        let mut stored = write_copy(&copy);
        assert_eq!(
            read_copy(Some(&stored)),
            CopyRead {
                copy: copy.clone(),
                damaged: 0
            }
        );
        stored.insert(SPINDLE_MIN.to_owned(), Value::from(12_001));
        let read = read_copy(Some(&stored));
        assert_eq!((read.copy.values.spindle_min.get(), read.damaged), (0, 1));
        stored.remove(SPINDLE_MIN);
        let read = read_copy(Some(&stored));
        assert_eq!((read.copy.values.spindle_min.get(), read.damaged), (0, 0));
    }
}
