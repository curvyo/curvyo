//! `specs/qg91-machine-heads` slice 4 in the laser core (criteria 34 to 41; `adrs.md` H13 to H15):
//! the Air pump in the record and the page copy, the operation's air flow, the dialect `grblhal`
//! and the flow lines the job writer emits (`M67` or connector markers).
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the G-code goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_laser_core::job::{AirOut, PlanCache, build_job};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_laser_core::settings::{SettingsDamage, SettingsRead, read_settings};
use curvyo_laser_core::{
    Addon, AddonError, AirPump, AnalogOutput, DefaultNumbers, Drive, FlowPercent, HookAddonId,
    OutputFormat, ProfileCopy, RecordError, add_air_pump, air_pump, read_copy, read_record,
    record_file_name, write_copy, write_record,
};
use job_fixtures::{Page, leaf, line, own, plain, settings};
use serde_json::json;

const DIODE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn fixture(dir: &str, name: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests/fixtures", dir, name]
        .iter()
        .collect();
    std::fs::read_to_string(path).unwrap()
}

fn golden(name: &str, text: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/output/addons")
        .join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "{name}");
}

fn pump(drive: Drive, output: u64, hook: Option<&str>) -> Addon {
    Addon::AirPump(AirPump {
        default_flow: FlowPercent::new(80).unwrap(),
        drive,
        output: AnalogOutput::new(output).unwrap(),
        hook: hook.map(|id| HookAddonId::parse(id).unwrap()),
    })
}

/// Three cuts with own flows 40, 40 and none (the default 80), the third at flow 0 when `zero`.
fn three_cuts(zero: bool) -> Page {
    let mut page = Page::new();
    let flows = [Some(40), Some(40), if zero { Some(0) } else { None }];
    for (n, flow) in (1_u32..).zip(flows) {
        let y = 280.0 - 20.0 * f64::from(n);
        let mut value = json!({"main": {"power_pct": 50.0, "speed_mm_min": 600, "passes": 1}});
        if let Some(flow) = flow {
            value["air_flow_pct"] = json!(flow);
        }
        page.operation(
            Cut,
            &format!("Cut {n}"),
            settings(Cut, value),
            plain(),
            vec![leaf(vec![line(Point::new(20.0, y), Point::new(120.0, y))])],
        );
    }
    page
}

fn text_of(page: &Page) -> String {
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    let bytes = write(page.input.machine.values.output_format, &built.job);
    String::from_utf8(bytes).unwrap()
}

fn addon_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("M67") || l.starts_with("G4") || l.starts_with("(curvyo"))
        .collect()
}

/// Criterion 34: a machine without an Air pump writes today's bytes, also with air assist and on
/// `grblhal` (adrs H14); the Air pump adds flow lines only and `M8`/`M9` stay.
#[test]
fn c34_without_an_air_pump_the_file_is_unchanged_and_air_assist_stays() {
    let mut page = three_cuts(false);
    page.values().air_assist = true;
    let grbl = text_of(&page);
    assert_eq!(addon_lines(&grbl), Vec::<&str>::new());
    page.values().output_format = OutputFormat::GrblHal;
    assert_eq!(
        text_of(&page),
        grbl,
        "grblhal without an add-on is GRBL's file"
    );
    page.values().addons = vec![pump(Drive::Controller, 2, None)];
    let with = text_of(&page);
    let without_flow: Vec<&str> = with.lines().filter(|l| !l.starts_with("M67")).collect();
    assert_eq!(without_flow, grbl.lines().collect::<Vec<_>>());
    assert!(with.lines().any(|l| l == "M8"));
}

/// Criterion 35: one Air pump per machine; Default flow 0 to 100 and Output 0 to 15, whole;
/// both drives' values are kept.
#[test]
fn c35_the_air_pump_fields_and_their_ranges() {
    let mut addons = Vec::new();
    add_air_pump(&mut addons, HookAddonId::parse("air")).unwrap();
    assert_eq!(add_air_pump(&mut addons, None), Err(AddonError::TooMany));
    let Addon::AirPump(pump) = &mut addons[0];
    assert_eq!(
        (pump.drive, pump.default_flow),
        (Drive::Hook, FlowPercent::FULL)
    );
    assert_eq!(pump.set_default_flow(-1.0), Err(AddonError::Flow));
    assert_eq!(pump.set_output(15.5), Err(AddonError::Output));
    pump.set_output(7.0).unwrap();
    pump.drive = Drive::Controller;
    assert_eq!(
        pump.hook.as_ref().unwrap().as_str(),
        "air",
        "the stored id stays"
    );
}

/// Criterion 36: an operation's `air_flow_pct` round-trips, absent is the default, a bad value
/// is damage.
#[test]
fn c36_an_operations_air_flow_round_trips() {
    let value =
        json!({"main": {"power_pct": 50.0, "speed_mm_min": 600, "passes": 1}, "air_flow_pct": 0});
    let SettingsRead::Stored(stored) = read_settings(Some(&value), Cut, DefaultNumbers::BUILT_IN)
    else {
        panic!()
    };
    assert_eq!(stored.air_flow_pct, Some(FlowPercent::OFF));
    assert_eq!(stored.to_value(), value);
    let SettingsRead::Stored(plain) = own(Cut, 50.0, 600, 1) else {
        panic!()
    };
    assert_eq!(plain.air_flow_pct, None);
    for bad in [json!(101), json!(40.5), json!("40")] {
        let mut damaged = value.clone();
        damaged["air_flow_pct"] = bad;
        assert_eq!(
            read_settings(Some(&damaged), Cut, DefaultNumbers::BUILT_IN),
            SettingsRead::Damaged(SettingsDamage::BadFlow)
        );
    }
}

/// Criterion 37: record 11 with an Air pump and `grblhal` writes back byte for byte; the keys in
/// a format 10 record are damage; the copy carries the add-on, differs on a change and skips a
/// damaged entry, counted.
#[test]
fn c37_the_air_pump_rides_record_11_and_the_page_copy() {
    let text = fixture("machine_profiles", "format11_spot_air_pump.json");
    let name = record_file_name(DIODE);
    let mut profile = read_record(&name, &text).unwrap();
    assert_eq!(profile.values.output_format, OutputFormat::GrblHal);
    assert_eq!(air_pump(&profile.values.addons).unwrap().output.get(), 2);
    assert_eq!(write_record(&profile), text);
    let ten = text.replacen("\"format_version\": 11", "\"format_version\": 10", 1);
    let ten = ten
        .replace("      \"spot_mm\": 0.15\n", "")
        .replace(",\n      \"spot_mm\": 0.08", "");
    assert_eq!(read_record(&name, &ten), Err(RecordError::Damaged));
    for (from, to) in [
        ("\"default_flow_pct\": 80", "\"default_flow_pct\": 101"),
        ("\"drive\": \"controller\"", "\"drive\": \"usb\""),
        ("\"output\": 2", "\"output\": 16"),
    ] {
        assert_eq!(
            read_record(&name, &text.replacen(from, to, 1)),
            Err(RecordError::Damaged),
            "{to}"
        );
    }

    let copy = ProfileCopy::of(&profile);
    let mut map = write_copy(&copy);
    assert_eq!(map["addons"][0]["kind"], json!("air-pump"));
    assert_eq!(read_copy(Some(&map), None).copy, copy);
    let page = profile.work_area;
    assert!(!curvyo_laser_core::differs(&copy, page, &profile));
    profile.values.addons.clear();
    assert!(curvyo_laser_core::differs(&copy, page, &profile));
    assert!(!write_copy(&ProfileCopy::of(&profile)).contains_key("addons"));
    map.insert(
        "addons".to_owned(),
        json!([{"kind": "camera", "default_flow_pct": 1, "drive": "hook", "output": 0}]),
    );
    let read = read_copy(Some(&map), None);
    assert_eq!(read.copy.values.addons, []);
    assert_eq!(read.addons_damaged, 1);
}

/// Criterion 38: Controller (analog) on `grblhal` writes `M67 E<n> Q<flow>` before each operation
/// whose flow differs from the previous one, the laser off, and `Q0` after the last; flow 0
/// writes `Q0`.
#[test]
fn c38_analog_flow_writes_m67_at_each_change() {
    let mut page = three_cuts(false);
    page.values().output_format = OutputFormat::GrblHal;
    page.values().addons = vec![pump(Drive::Controller, 2, None)];
    let text = text_of(&page);
    golden("air_pump_analog.gcode", &text);
    assert_eq!(
        addon_lines(&text),
        ["M67 E2 Q40", "M67 E2 Q80", "M67 E2 Q0"]
    );
    let lines: Vec<&str> = text.lines().collect();
    let last = lines.iter().rposition(|l| *l == "M67 E2 Q0").unwrap();
    assert_eq!(lines[last - 1], "M5", "after the last operation, laser off");

    let mut zero = three_cuts(true);
    zero.values().output_format = OutputFormat::GrblHal;
    zero.values().addons = vec![pump(Drive::Controller, 2, None)];
    assert_eq!(
        addon_lines(&text_of(&zero)),
        ["M67 E2 Q40", "M67 E2 Q0", "M67 E2 Q0"]
    );
}

/// Criterion 39: Controller (analog) on GRBL writes no `M67` (the Output check is the editor's).
#[test]
fn c39_analog_flow_on_grbl_writes_nothing() {
    let mut page = three_cuts(false);
    page.values().addons = vec![pump(Drive::Controller, 2, None)];
    assert_eq!(AirOut::for_export(&page.input.machine.values), None);
    assert_eq!(addon_lines(&text_of(&page)), Vec::<&str>::new());
}

/// Criterion 40: Connector hook "air" writes `G4 P0` and the marker before each operation whose
/// flow differs, and no other add-on text.
#[test]
fn c40_hook_flow_writes_a_dwell_and_a_marker() {
    let mut page = three_cuts(false);
    page.values().addons = vec![pump(Drive::Hook, 0, Some("air"))];
    let text = text_of(&page);
    golden("air_pump_hook.gcode", &text);
    assert_eq!(
        addon_lines(&text),
        [
            "G4 P0",
            "(curvyo addon air 40)",
            "G4 P0",
            "(curvyo addon air 80)"
        ]
    );
    assert_eq!(text.matches("curvyo addon").count(), 2);
    let mut no_id = three_cuts(false);
    no_id.values().addons = vec![pump(Drive::Hook, 0, None)];
    assert!(addon_lines(&text_of(&no_id)).is_empty(), "no id, no marker");
}

/// Criterion 41: an on/off add-on gets 0 or 100.
#[test]
fn c41_an_on_off_hook_writes_0_or_100() {
    let mut page = three_cuts(true);
    page.values().addons = vec![pump(Drive::Hook, 0, Some("air"))];
    let mut built = build_job(&page.input, &[], &mut PlanCache::default());
    built.job.air = Some(AirOut::Marker {
        id: HookAddonId::parse("air").unwrap(),
        flow_capable: false,
    });
    let text = String::from_utf8(write(OutputFormat::Grbl, &built.job)).unwrap();
    assert_eq!(
        addon_lines(&text),
        [
            "G4 P0",
            "(curvyo addon air 100)",
            "G4 P0",
            "(curvyo addon air 0)"
        ]
    );
}
