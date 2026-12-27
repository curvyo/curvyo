//! `specs/bkdk-canonical-machine-interface` S1b-C1 (ADR x7wr decisions 1 and 2): the machine config type
//! holds exactly its two sections, reads formats 1 to N, refuses what it does not know by name, and a
//! golden of each shape reads and writes back the same bytes. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use machine_formats_core::gcode::{
    AirChoice, AirFlow, AirOutput, ChangeDescription, Changer, ChangerPath, ConfigHeader, Coord,
    Dialect, Drawbar, DrawbarWord, FORMAT_NEWEST, HookId, LaserSection, MachineConfig, Measure,
    PauseProbe, Pocket, Sensor, SpindleSection, WorkXy, Xy, check_format,
};
use machine_formats_core::laser;
use machine_formats_core::units::{
    ChangeHeightMm, DrawbarDwellS, PlateMm, ProbeDistance, ProbeFeedMmMin, SpinDownS, SpinUpS,
};
use serde_json::Value;

fn xy(x: f64, y: f64) -> Xy {
    Xy::new(x, y).unwrap()
}

fn z(mm: f64) -> Coord {
    Coord::new(mm).unwrap()
}

fn description(measure: Measure) -> ChangeDescription {
    ChangeDescription {
        safe_z_mm: z(-5.0),
        change_at_mm: Some(xy(-20.0, -30.0)),
        spin_down_s: SpinDownS::new(3.0).unwrap(),
        measure,
        probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel_mm: z(40.0),
        route_mm: vec![xy(-20.0, -60.0)],
    }
}

fn plate(thickness: f64) -> PlateMm {
    PlateMm::new(thickness).unwrap()
}

fn changer() -> Changer {
    Changer {
        path: ChangerPath::Written,
        pockets: vec![
            Pocket {
                tool: 1,
                at_mm: xy(-100.0, -20.0),
                pick_z_mm: z(-30.0),
            },
            Pocket {
                tool: 2,
                at_mm: xy(-120.0, -20.0),
                pick_z_mm: z(-30.0),
            },
        ],
        drawbar: Drawbar {
            word: DrawbarWord::M8,
            dwell_s: DrawbarDwellS::new(0.5).unwrap(),
        },
        sensor: Sensor {
            at_mm: xy(-30.0, -40.0),
            top_z_mm: z(-45.0),
        },
        safe_z_mm: z(-5.0),
        spin_down_s: SpinDownS::new(3.0).unwrap(),
        probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel_mm: z(40.0),
        route_mm: vec![xy(-60.0, -20.0)],
    }
}

/// A config that uses every field of format 1.
fn full() -> MachineConfig {
    let mut spindle = SpindleSection::new(Dialect::GrblHal);
    spindle.header = vec!["G21".to_owned(), "(maker's header)".to_owned()];
    spindle.footer = vec!["M30".to_owned()];
    spindle.change = Some(description(Measure::Sensor {
        at_mm: xy(-30.0, -40.0),
        top_z_mm: z(-45.0),
    }));
    spindle.probe = PauseProbe {
        on: true,
        plate_mm: plate(12.5),
        feed_mm_min: ProbeFeedMmMin::new(60.0).unwrap(),
        distance_mm: ProbeDistance::new(30.0).unwrap(),
    };
    spindle.changer = Some(changer());
    // not the defaults (30 mm, 3 s), so the golden holds both fields (S1b-C33)
    spindle.change_height_mm = ChangeHeightMm::new(45.0).unwrap();
    spindle.spin_up_s = SpinUpS::new(7.0).unwrap();
    let mut laser = LaserSection::new(laser::Dialect::GrblHal);
    laser.header = vec!["M8".to_owned()];
    laser.footer = vec!["M9".to_owned()];
    laser.air = AirChoice::Analog {
        output: AirOutput::new(2).unwrap(),
        default_flow_pct: AirFlow::new(80).unwrap(),
    };
    MachineConfig {
        spindle: Some(spindle),
        laser: Some(laser),
        outputs: Vec::new(),
    }
}

fn stock() -> MachineConfig {
    let mut spindle = SpindleSection::new(Dialect::Grbl);
    spindle.change = Some(description(Measure::PlateOnStock {
        at_mm: None,
        thickness_mm: plate(10.0),
    }));
    MachineConfig {
        spindle: Some(spindle),
        laser: None,
        outputs: Vec::new(),
    }
}

fn marker() -> MachineConfig {
    let mut laser = LaserSection::new(laser::Dialect::Grbl);
    laser.air = AirChoice::Marker {
        hook: HookId::new("air-pump").unwrap(),
        default_flow_pct: AirFlow::new(100).unwrap(),
    };
    MachineConfig {
        spindle: None,
        laser: Some(laser),
        outputs: Vec::new(),
    }
}

/// The bytes a config is stored as: pretty JSON and one newline (the `-io` writer's form).
fn bytes(config: &MachineConfig) -> String {
    let mut text = serde_json::to_string_pretty(config).unwrap();
    text.push('\n');
    text
}

fn path(name: &str) -> String {
    format!(
        "{}/tests/fixtures/config/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn goldens() -> Vec<(&'static str, MachineConfig)> {
    vec![
        ("config_v1.json", full()),
        ("config_v1_stock.json", stock()),
        ("config_v1_laser_marker.json", marker()),
        ("config_v1_empty.json", MachineConfig::default()),
    ]
}

#[test]
fn s1b_c01_a_golden_of_each_shape_reads_and_writes_back_the_same_bytes() {
    for (name, config) in goldens() {
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(path(name), bytes(&config)).unwrap();
        }
        let stored = std::fs::read_to_string(path(name)).unwrap();
        let read: MachineConfig = serde_json::from_str(&stored).unwrap();
        assert_eq!(
            read, config,
            "{name} reads as the config it was blessed from"
        );
        assert_eq!(bytes(&read), stored, "{name} writes back the same bytes");
    }
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn s1b_c01_the_config_holds_exactly_its_two_sections_and_their_fields() {
    let json = serde_json::to_value(full()).unwrap();
    assert_eq!(keys(&json), ["format", "laser", "spindle"]);
    assert_eq!(json["format"], 1);
    assert_eq!(
        keys(&json["spindle"]),
        [
            "change",
            "change_height_mm",
            "changer",
            "dialect",
            "footer",
            "header",
            "probe",
            "spin_up_s"
        ]
    );
    assert_eq!(
        keys(&json["spindle"]["change"]),
        [
            "change_at_mm",
            "max_probe_travel_mm",
            "measure",
            "probe_feed_mm_min",
            "route_mm",
            "safe_z_mm",
            "spin_down_s"
        ]
    );
    assert_eq!(
        keys(&json["spindle"]["probe"]),
        ["distance_mm", "feed_mm_min", "on", "plate_mm"]
    );
    assert_eq!(
        keys(&json["spindle"]["changer"]),
        [
            "drawbar",
            "max_probe_travel_mm",
            "path",
            "pockets",
            "probe_feed_mm_min",
            "route_mm",
            "safe_z_mm",
            "sensor",
            "spin_down_s"
        ]
    );
    assert_eq!(keys(&json["laser"]), ["air", "dialect", "footer", "header"]);
    // No laser maximum, no `S` maximum, no output map, no home first, no peck re-entry, and none
    // of the profile's own values (spindle range); the change height and the spin-up are the
    // spindle section's since Frage r4q1.
    let text = json.to_string();
    for absent in [
        "max_power",
        "s_max",
        "outputs",
        "home",
        "peck",
        "spindle_max",
        "spindle_min",
    ] {
        assert!(!text.contains(absent), "{absent} is not in format 1");
    }
}

#[test]
fn s1b_c01_the_dialect_key_is_of_its_sections_mode() {
    let json = serde_json::to_value(full()).unwrap();
    assert_eq!(json["spindle"]["dialect"], "mill-grblhal");
    assert_eq!(json["laser"]["dialect"], "laser-grblhal");
    for dialect in Dialect::ALL {
        let config = MachineConfig {
            spindle: Some(SpindleSection::new(dialect)),
            laser: None,
            outputs: Vec::new(),
        };
        let back: MachineConfig = serde_json::from_str(&bytes(&config)).unwrap();
        assert_eq!(back, config, "{}", dialect.key());
    }
    for dialect in laser::Dialect::ALL {
        let config = MachineConfig {
            spindle: None,
            laser: Some(LaserSection::new(dialect)),
            outputs: Vec::new(),
        };
        let back: MachineConfig = serde_json::from_str(&bytes(&config)).unwrap();
        assert_eq!(back, config, "{}", dialect.key());
    }
    let wrong = r#"{"format":1,"spindle":{"dialect":"laser-grbl"}}"#;
    let error = serde_json::from_str::<MachineConfig>(wrong)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("laser-grbl is not a mill-* dialect"),
        "{error}"
    );
    let wrong = r#"{"format":1,"laser":{"dialect":"mill-grbl","air":"none"}}"#;
    let error = serde_json::from_str::<MachineConfig>(wrong)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("mill-grbl is not a laser-* dialect"),
        "{error}"
    );
}

#[test]
fn s1b_c01_missing_fields_read_as_the_kinds_defaults() {
    let read: MachineConfig =
        serde_json::from_str(r#"{"format":1,"spindle":{"dialect":"mill-grbl"}}"#).unwrap();
    assert_eq!(read.spindle, Some(SpindleSection::new(Dialect::Grbl)));
    assert_eq!(read.laser, None);
    let probe = PauseProbe::default();
    assert!(!probe.on);
    assert_eq!(
        (
            probe.plate_mm.get(),
            probe.feed_mm_min.get(),
            probe.distance_mm.get()
        ),
        (10.0, 50.0, 25.0)
    );
    let read: MachineConfig = serde_json::from_str(r#"{"format":1}"#).unwrap();
    assert_eq!(read, MachineConfig::default());
}

#[test]
fn s1b_c01_an_unknown_field_is_refused_with_its_name_and_never_dropped() {
    for (text, name) in [
        (r#"{"format":1,"colour":1}"#, "colour"),
        (
            r#"{"format":1,"spindle":{"dialect":"mill-grbl","s_max":1000}}"#,
            "s_max",
        ),
        (
            r#"{"format":1,"laser":{"dialect":"laser-grbl","air":"none","max_power":1000}}"#,
            "max_power",
        ),
        (
            r#"{"format":1,"spindle":{"dialect":"mill-grbl","probe":{"on":true,"plate_mm":10.0,"feed_mm_min":50.0,"distance_mm":25.0,"home":1}}}"#,
            "home",
        ),
    ] {
        let error = serde_json::from_str::<MachineConfig>(text)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("unknown field") && error.contains(name),
            "{error}"
        );
    }
}

#[test]
fn s1b_c01_a_newer_format_is_refused_as_newer_and_this_version_reads_1_to_n() {
    assert_eq!(FORMAT_NEWEST, 2);
    assert!(check_format(1).is_ok());
    assert_eq!(
        check_format(3).unwrap_err().to_string(),
        "format: 3 was written by a newer version (this one reads 1 to 2)"
    );
    assert_eq!(
        check_format(0).unwrap_err().to_string(),
        "format: 0 is no format (this one reads 1 to 2)"
    );
    // The header is read alone, so a newer file's new fields do not hide that it is newer.
    let newer = r#"{"format":3,"spindle":{"dialect":"mill-grbl"},"outputs":[]}"#;
    let header: ConfigHeader = serde_json::from_str(newer).unwrap();
    assert_eq!(
        header.check().unwrap_err().to_string(),
        check_format(3).unwrap_err().to_string()
    );
    // Read whole, a newer format is refused with the same words.
    let newer = r#"{"format":3,"spindle":{"dialect":"mill-grbl"}}"#;
    let error = serde_json::from_str::<MachineConfig>(newer)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("format: 3 was written by a newer version (this one reads 1 to 2)"),
        "{error}"
    );
}

#[test]
fn s1b_c01_a_config_is_written_at_the_lowest_format_that_holds_it() {
    for (name, config) in goldens() {
        assert_eq!(config.format(), 1, "{name}");
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["format"], 1, "{name}");
    }
    assert_eq!(bytes(&MachineConfig::default()), "{\n  \"format\": 1\n}\n");
}

#[test]
fn s1b_c01_numbers_outside_their_range_or_not_finite_are_refused() {
    let with_probe = |probe: &str| {
        format!(r#"{{"format":1,"spindle":{{"dialect":"mill-grbl","probe":{probe}}}}}"#)
    };
    let error = serde_json::from_str::<MachineConfig>(&with_probe(
        r#"{"on":true,"plate_mm":60.0,"feed_mm_min":50.0,"distance_mm":25.0}"#,
    ))
    .unwrap_err()
    .to_string();
    assert!(error.contains("60 is outside 0 to 50"), "{error}");
    let error = serde_json::from_str::<MachineConfig>(&with_probe(
        r#"{"on":true,"plate_mm":10.0,"feed_mm_min":50.0,"distance_mm":0.5}"#,
    ))
    .unwrap_err()
    .to_string();
    assert!(error.contains("0.5 is outside 1 to 1000"), "{error}");
    assert!(Coord::new(f64::NAN).is_none());
    assert!(Coord::new(f64::INFINITY).is_none());
    assert!(Xy::new(0.0, f64::NAN).is_none());
    let error = serde_json::from_str::<Xy>("[1.0]").unwrap_err().to_string();
    assert!(error.contains("invalid length"), "{error}");
    for (text, rule) in [
        (
            r#"{"format":1,"laser":{"dialect":"laser-grbl","air":{"analog":{"output":16,"default_flow_pct":100}}}}"#,
            "16 is outside 0 to 15",
        ),
        (
            r#"{"format":1,"laser":{"dialect":"laser-grbl","air":{"analog":{"output":1,"default_flow_pct":101}}}}"#,
            "101 is outside 0 to 100",
        ),
        (
            r#"{"format":1,"laser":{"dialect":"laser-grbl","air":{"marker":{"hook":"Air pump","default_flow_pct":100}}}}"#,
            "is not 1 to 32 of a-z",
        ),
    ] {
        let error = serde_json::from_str::<MachineConfig>(text)
            .unwrap_err()
            .to_string();
        assert!(error.contains(rule), "{error}");
    }
}

#[test]
fn s1b_c01_the_four_scenarios_and_the_air_choices_read_back() {
    let measures = [
        Measure::None,
        Measure::Plate {
            at_mm: xy(-10.0, -10.0),
            thickness_mm: plate(5.0),
        },
        Measure::Sensor {
            at_mm: xy(-30.0, -40.0),
            top_z_mm: z(-45.0),
        },
        Measure::PlateOnStock {
            at_mm: Some(WorkXy::new(20.0, 30.0).unwrap()),
            thickness_mm: plate(10.0),
        },
        Measure::PlateOnStock {
            at_mm: None,
            thickness_mm: plate(10.0),
        },
    ];
    for measure in measures {
        let mut spindle = SpindleSection::new(Dialect::Grbl);
        spindle.change = Some(description(measure));
        let config = MachineConfig {
            spindle: Some(spindle),
            laser: None,
            outputs: Vec::new(),
        };
        let back: MachineConfig = serde_json::from_str(&bytes(&config)).unwrap();
        assert_eq!(back, config);
    }
    let mut laser = LaserSection::new(laser::Dialect::Grbl);
    for air in [
        full().laser.unwrap().air,
        marker().laser.unwrap().air,
        AirChoice::None,
    ] {
        laser.air = air;
        let config = MachineConfig {
            spindle: None,
            laser: Some(laser.clone()),
            outputs: Vec::new(),
        };
        let back: MachineConfig = serde_json::from_str(&bytes(&config)).unwrap();
        assert_eq!(back, config);
    }
}

#[test]
fn s1b_c01_a_line_break_inside_a_program_line_is_refused_with_its_path() {
    for (section, field) in [
        ("spindle", "header"),
        ("spindle", "footer"),
        ("laser", "header"),
        ("laser", "footer"),
    ] {
        let dialect = if section == "spindle" {
            "mill-grbl"
        } else {
            "laser-grbl"
        };
        for breaker in ["\\n", "\\r"] {
            let text = format!(
                r#"{{"format":1,"{section}":{{"dialect":"{dialect}","{field}":["G90","M5{breaker}M3 S1000"]}}}}"#
            );
            let error = serde_json::from_str::<MachineConfig>(&text)
                .unwrap_err()
                .to_string();
            assert!(error.contains(&format!("{section}.{field}[1]")), "{error}");
        }
    }
}

#[test]
fn s1b_c01_a_laser_section_without_air_reads_as_no_air_pump() {
    let read: MachineConfig =
        serde_json::from_str(r#"{"format":1,"laser":{"dialect":"laser-grbl"}}"#).unwrap();
    assert_eq!(read.laser, Some(LaserSection::new(laser::Dialect::Grbl)));
}

/// S1b-C33: a file written before the two fields existed reads with the defaults and writes back
/// the same bytes, so the unreleased format 1 stays 1.
#[test]
fn s1b_c33_a_config_without_change_height_and_spin_up_writes_back_byte_for_byte() {
    let stored = std::fs::read_to_string(path("config_v1_stock.json")).unwrap();
    assert!(!stored.contains("change_height_mm") && !stored.contains("spin_up_s"));
    let read: MachineConfig = serde_json::from_str(&stored).unwrap();
    let spindle = read.spindle.as_ref().unwrap();
    assert!((spindle.change_height_mm.get() - 30.0).abs() < 1e-9);
    assert!((spindle.spin_up_s.get() - 3.0).abs() < 1e-9);
    assert_eq!(bytes(&read), stored);
}
