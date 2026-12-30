//! Canonical jobs translated with the stored machine config and the job's tool table
//! (`specs/bkdk-canonical-machine-interface` S1b-C9 to S1b-C11, S1b-C21, S1b-C29, adrs.md C15,
//! ADR x7wr decisions 1 and 5). Byte equality with the 3q0n goldens is proved where the generators
//! are, in `curvyo-cnc-core` and `curvyo-laser-core` (their round trip sends every golden through
//! a connector that holds the matching config); these tests pin the positions, the words and the
//! refusals.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig, dialect_keys};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMode, JobTool, Machine, Message, Options, Output, Peer,
    RejectReason, Role, TravelBox,
};
use machine_formats_core::gcode::{
    AirChoice, AirFlow, AirOutput, ChangeDescription, Changer, ChangerPath, Coord, Dialect as Mill,
    Drawbar, DrawbarWord, HookId, LaserSection, MachineConfig, Measure, PauseProbe, Pocket, Sensor,
    SpindleSection, WorkXy, Xy,
};
use machine_formats_core::laser::Dialect as LaserDialect;
use machine_formats_core::units::{DrawbarDwellS, PlateMm, ProbeFeedMmMin, SpinDownS};

fn fixture(name: &str) -> String {
    common::fixture(&format!("canonical/{name}"))
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn stored(config: MachineConfig) -> StoredConfig {
    StoredConfig {
        config,
        base: "b1".to_owned(),
    }
}

fn xy(x: f64, y: f64) -> Xy {
    Xy::new(x, y).unwrap()
}

fn coord(v: f64) -> Coord {
    Coord::new(v).unwrap()
}

/// A connected controller of `family` driving `mode` with `$30` = `s_max`, holding `config`.
fn machine(family: Family, mode: JobMode, s_max: u32, config: Option<MachineConfig>) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(mode))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(s_max),
    }));
    m.set_machine_config(config.map(stored));
    m
}

fn mill(config: Option<MachineConfig>) -> Machine {
    machine(Family::Grbl, JobMode::Spindle, 1000, config)
}

/// Uploads `text` as a canonical job with `tools`; every message the machine answered.
fn upload(m: &mut Machine, text: &str, tools: Vec<JobTool>) -> Vec<Message> {
    let mut out: Output = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools,
            looped: false,
            replaces: None,
        },
        owner(),
    ));
    out.messages.extend(
        m.handle(Event::Message(common::chunk(0, text), owner()))
            .messages,
    );
    out.messages
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

/// The refusal's reason, line and text.
fn refusal(messages: &[Message]) -> (RejectReason, u32, String) {
    messages
        .iter()
        .find_map(|m| match m {
            Message::JobRejected {
                reason,
                detail: Some(d),
                ..
            } => Some((*reason, d.line, d.text.clone())),
            Message::JobRejected { reason, .. } => Some((*reason, 0, String::new())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal in {messages:?}"))
}

fn held(m: &Machine) -> String {
    m.held_job().expect("a held job").text.to_string()
}

fn spindle_config(section: SpindleSection) -> MachineConfig {
    MachineConfig {
        spindle: Some(section),
        laser: None,
        outputs: Vec::new(),
    }
}

fn tool(number: u32, name: &str, description: &str) -> JobTool {
    JobTool {
        number,
        name: Some(name.to_owned()),
        description: Some(description.to_owned()),
        rpm: Some(12_000),
    }
}

fn plate_change(measure: Measure) -> ChangeDescription {
    ChangeDescription {
        safe_z_mm: coord(-5.0),
        change_at_mm: Some(xy(-10.0, -10.0)),
        spin_down_s: SpinDownS::new(3.0).unwrap(),
        measure,
        probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel_mm: coord(45.0),
        route_mm: Vec::new(),
    }
}

fn plate() -> Measure {
    Measure::Plate {
        at_mm: xy(-100.0, -50.0),
        thickness_mm: PlateMm::new(10.0).unwrap(),
    }
}

fn changer(pockets: &[(u32, f64)], path: ChangerPath) -> Changer {
    Changer {
        path,
        pockets: pockets
            .iter()
            .map(|&(tool, x)| Pocket {
                tool,
                at_mm: xy(x, -20.0),
                pick_z_mm: coord(-30.0),
            })
            .collect(),
        drawbar: Drawbar {
            word: DrawbarWord::M8,
            dwell_s: DrawbarDwellS::new(1.5).unwrap(),
        },
        sensor: Sensor {
            at_mm: xy(-30.0, -40.0),
            top_z_mm: coord(-50.0),
        },
        safe_z_mm: coord(-5.0),
        spin_down_s: SpinDownS::new(3.0).unwrap(),
        probe_feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel_mm: coord(55.0),
        route_mm: vec![xy(-60.0, -10.0)],
    }
}

fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|l| l == needle)
        .unwrap_or_else(|| panic!("{needle:?} is not a line of\n{text}"))
}

// ---- S1b-C11: no config ----------------------------------------------------------------------

#[test]
fn s1b_c11_a_machine_without_a_config_translates_with_the_defaults_of_slice_1() {
    let want = fixture("hello_mill.mill-grbl.gcode");
    let mut m = mill(None);
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    assert_eq!(held(&m), want);
}

#[test]
fn s1b_c11_a_config_with_the_other_modes_section_only_leaves_a_job_at_the_defaults() {
    let laser_only = MachineConfig {
        spindle: None,
        laser: Some(LaserSection::new(LaserDialect::Grbl)),
        outputs: Vec::new(),
    };
    let mut m = mill(Some(laser_only));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    assert_eq!(held(&m), fixture("hello_mill.mill-grbl.gcode"));
    // the base of the config held is recorded all the same (ADR x7wr decision 5)
    assert_eq!(m.stored_blocks()[0].1.base.as_deref(), Some("b1"));
}

// ---- S1b-C9: header and footer lines ---------------------------------------------------------

#[test]
fn s1b_c09_header_and_footer_lines_stand_where_the_dialect_puts_them() {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.header = vec![
        "(maker start)".to_owned(),
        "M101 P{tool} Q{rpm}".to_owned(),
        "{s_max}".to_owned(),
    ];
    section.footer = vec!["(maker end)".to_owned(), "M201 P{tool}".to_owned()];
    let mut m = mill(Some(spindle_config(section)));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    let text = held(&m);
    let plain = fixture("hello_mill.mill-grbl.gcode");
    // nothing else changed: the maker's five lines are the only difference
    let without: Vec<&str> = text
        .lines()
        .filter(|l| {
            ![
                "(maker start)",
                "M101 P1 Q12000",
                "{s_max}",
                "(maker end)",
                "M201 P1",
            ]
            .contains(l)
        })
        .collect();
    assert_eq!(without.join("\n") + "\n", plain);
    // after the dialect's start-up lines, before the first move, and `{s_max}` of a mill stays
    let first_move = text.lines().position(|l| l.starts_with("G0 ")).unwrap();
    let start_up = line_of(&text, "G21 G90 G17 G94");
    for (i, want) in ["(maker start)", "M101 P1 Q12000", "{s_max}"]
        .into_iter()
        .enumerate()
    {
        let at = line_of(&text, want);
        assert!(start_up < at && at < first_move, "{want}");
        assert_eq!(at, line_of(&text, "(maker start)") + i, "one per row");
    }
    // after the last move, in the order typed, before the dialect's end
    let (end_text, end_code) = (line_of(&text, "(maker end)"), line_of(&text, "M201 P1"));
    assert_eq!(end_code, end_text + 1);
    let retract = text
        .lines()
        .collect::<Vec<_>>()
        .iter()
        .rposition(|l| *l == "M5")
        .unwrap();
    assert!(retract < end_text, "after the spindle stops");
    assert!(end_code < text.lines().count() - 1, "before the end");
    // and the lines name no canonical block
    let map = &m.stored_blocks()[0].1.line_map;
    assert_eq!(map[line_of(&text, "(maker start)")], 0);
    assert_eq!(map[end_text], 0);
}

/// S1b-C9: every mill dialect that takes jobs writes the maker's lines where it puts them for GRBL;
/// the whole program is a golden per dialect (`hello_mill.<key>.header_footer.gcode`), the lines
/// `(maker start)`, `M101 P{tool} Q{rpm}`, `{s_max}` after the start-up and `(maker end)`,
/// `M201 P{tool}` after the last move. The plain program of the same job is the golden without them.
#[test]
fn s1b_c09_every_dialect_writes_the_lines_and_nothing_else() {
    let header = [
        "(maker start)".to_owned(),
        "M101 P{tool} Q{rpm}".to_owned(),
        "{s_max}".to_owned(),
    ];
    let footer = ["(maker end)".to_owned(), "M201 P{tool}".to_owned()];
    let without = |text: &str| {
        text.lines()
            .filter(|l| {
                ![
                    "(maker start)",
                    "M101 P1 Q12000",
                    "{s_max}",
                    "(maker end)",
                    "M201 P1",
                ]
                .contains(l)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // every mill key a controller family takes jobs for, from the connector's own table
    let mut table: Vec<String> = [Family::Grbl, Family::GrblHal]
        .into_iter()
        .flat_map(dialect_keys)
        .filter(|key| key.starts_with("mill-"))
        .collect();
    table.sort();
    table.dedup();
    let mut looped = Vec::new();
    for key in &table {
        let key = key.as_str();
        let dialect = Mill::parse(key).expect("the table names a dialect of the writer");
        let family = if dialect_keys(Family::Grbl).iter().any(|k| k == key) {
            Family::Grbl
        } else {
            Family::GrblHal
        };
        looped.push(key.to_owned());
        let run = |header: &[String], footer: &[String]| {
            let mut section = SpindleSection::new(dialect);
            section.header = header.to_vec();
            section.footer = footer.to_vec();
            let mut m = machine(
                family,
                JobMode::Spindle,
                1000,
                Some(spindle_config(section)),
            );
            let told = upload(&mut m, &fixture("hello_mill.ngc"), Vec::new());
            assert!(accepted(&told), "{dialect:?}: {told:?}");
            held(&m)
        };
        let golden = format!("hello_mill.{key}.header_footer.gcode");
        let with = run(&header, &footer);
        assert_eq!(with, fixture(&golden), "{key}: the whole program");
        // nothing but the maker's five lines differs from the same job without them
        assert_eq!(without(&with), run(&[], &[]).trim_end(), "{key}");
    }
    looped.sort();
    assert_eq!(
        looped, table,
        "every key the connector takes jobs for has its golden"
    );
    assert!(looped.len() >= 2, "the table is not empty: {looped:?}");
    for (dialect, family) in [
        (LaserDialect::Grbl, Family::Grbl),
        (LaserDialect::GrblHal, Family::GrblHal),
    ] {
        let run = |lines: bool| {
            let mut section = LaserSection::new(dialect);
            if lines {
                // a laser's lines fill only `{s_max}`
                section.header = vec!["(maker start)".to_owned()];
                section.footer = vec!["(maker end)".to_owned()];
            }
            let config = MachineConfig {
                spindle: None,
                laser: Some(section),
                outputs: Vec::new(),
            };
            let mut m = machine(family, JobMode::Laser, 1000, Some(config));
            let told = upload(&mut m, &fixture("raster_grey_m4.ngc"), Vec::new());
            assert!(accepted(&told), "{dialect:?}: {told:?}");
            held(&m)
        };
        let (plain, with) = (run(false), run(true));
        assert_eq!(without(&with), plain.trim_end(), "{dialect:?}");
        assert!(with.contains("(maker start)\n"), "{dialect:?}");
    }
}

#[test]
fn s1b_c09_a_laser_s_maximum_is_the_controllers_in_a_header_line() {
    let mut section = LaserSection::new(LaserDialect::Grbl);
    section.header = vec!["(S max {s_max}, T{tool})".to_owned()];
    section.footer = vec!["{s_max}".to_owned()];
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: Vec::new(),
    };
    let mut m = machine(Family::Grbl, JobMode::Laser, 255, Some(config));
    let told = upload(&mut m, &fixture("raster_grey_m4.ngc"), Vec::new());
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(text.contains("(S max 255, T{tool})\n"), "{text}");
    assert!(text.ends_with("\n255\n"), "the footer is filled: {text}");
    assert!(!text.contains("{s_max}"), "no placeholder is left: {text}");
    assert_eq!(
        text,
        fixture("raster_grey_m4.laser-grbl.s255.header_footer.gcode"),
        "the whole program, header and footer filled"
    );
}

// ---- S1b-C21: the controller's $30 scales a laser's S ------------------------------------------

#[test]
fn s1b_c21_a_laser_s_is_scaled_with_the_controllers_maximum_for_1000_and_255() {
    for (s_max, golden) in [
        (255, "raster_grey_m4.laser-grbl.s255.gcode"),
        (1000, "raster_grey_m4.laser-grbl.s1000.gcode"),
    ] {
        let config = MachineConfig {
            spindle: None,
            laser: Some(LaserSection::new(LaserDialect::Grbl)),
            outputs: Vec::new(),
        };
        let mut m = machine(Family::Grbl, JobMode::Laser, s_max, Some(config));
        let told = upload(&mut m, &fixture("raster_grey_m4.ngc"), Vec::new());
        assert!(accepted(&told), "{told:?}");
        assert_eq!(held(&m), fixture(golden), "$30 = {s_max}");
    }
}

#[test]
fn s1b_c21_a_controller_without_a_maximum_gets_no_laser_job_even_with_a_config() {
    let config = MachineConfig {
        spindle: None,
        laser: Some(LaserSection::new(LaserDialect::Grbl)),
        outputs: Vec::new(),
    };
    let mut m = machine(Family::Grbl, JobMode::Laser, 0, Some(config));
    let (reason, _, text) = refusal(&upload(&mut m, &fixture("raster_grey_m4.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert!(text.contains("reports no S maximum"), "{text}");
}

fn air_job(
    config_air: AirChoice,
    family: Family,
    dialect: LaserDialect,
) -> (Machine, Vec<Message>) {
    let mut section = LaserSection::new(dialect);
    section.air = config_air;
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: Vec::new(),
    };
    let mut m = machine(family, JobMode::Laser, 1000, Some(config));
    m.set_addons(vec![("air-pump".to_owned(), true)]);
    let told = upload(&mut m, &fixture("air_pump.ngc"), Vec::new());
    (m, told)
}

fn analog() -> AirChoice {
    AirChoice::Analog {
        output: AirOutput::new(2).unwrap(),
        default_flow_pct: AirFlow::new(100).unwrap(),
    }
}

#[test]
fn s1b_c21_an_analog_pump_is_m67_on_laser_grblhal_and_never_on_laser_grbl() {
    let (m, told) = air_job(analog(), Family::GrblHal, LaserDialect::GrblHal);
    assert!(accepted(&told), "{told:?}");
    assert!(held(&m).contains("M67 E2 Q50\n"), "{}", held(&m));
    // laser-grbl has no analog output: the pump is not written, and the job that names its flow
    // is refused instead of sent without it
    let (_, told) = air_job(analog(), Family::Grbl, LaserDialect::Grbl);
    let (reason, _, text) = refusal(&told);
    assert_eq!(reason, RejectReason::NotCanonical);
    assert!(text.contains("add-on air is not mapped"), "{text}");
}

#[test]
fn s1b_c21_a_marker_pump_writes_the_marker_lines_on_both_dialects() {
    let marker = AirChoice::Marker {
        hook: HookId::new("air-pump").unwrap(),
        default_flow_pct: AirFlow::new(100).unwrap(),
    };
    for (family, dialect) in [
        (Family::Grbl, LaserDialect::Grbl),
        (Family::GrblHal, LaserDialect::GrblHal),
    ] {
        let (m, told) = air_job(marker.clone(), family, dialect);
        assert!(accepted(&told), "{told:?}");
        let text = held(&m);
        assert!(
            text.contains("G4 P0\n(curvyo addon air-pump 50)\n"),
            "{text}"
        );
        assert!(!text.contains("M67"), "{text}");
    }
}

// ---- S1b-C10: tool names, descriptions and the changer -----------------------------------------

fn described(measure: Measure) -> MachineConfig {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.change = Some(plate_change(measure));
    spindle_config(section)
}

#[test]
fn s1b_c10_the_tool_table_names_the_header_and_the_change_pause() {
    let mut m = mill(Some(described(Measure::None)));
    let told = upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        vec![
            tool(1, "Drill 3 mm", "Drill 3 mm"),
            tool(2, "Flat 3.175 mm", "Flat 3.175 mm, 2 flutes"),
        ],
    );
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(
        text.contains("(T1: Drill 3 mm)\n(T2: Flat 3.175 mm, 2 flutes)\n"),
        "{text}"
    );
    assert!(
        text.contains("(Tool change: T2 Flat 3.175 mm)\nM0\n"),
        "{text}"
    );
    // the description's own lines: spin down, safe Z, the change position
    assert!(
        text.contains("M5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-10 Y-10\n(Tool change: T2"),
        "{text}"
    );
}

#[test]
fn s1b_c10_a_tool_the_table_does_not_list_is_named_t_n() {
    let mut m = mill(Some(described(Measure::None)));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        vec![tool(7, "x", "y")]
    )));
    let text = held(&m);
    assert!(text.contains("(T1: T1)\n(T2: T2)\n"), "{text}");
    assert!(text.contains("(Tool change: T2)\nM0\n"), "{text}");
}

#[test]
fn s1b_c10_a_tool_name_cannot_break_out_of_its_comment() {
    let mut m = mill(Some(described(Measure::None)));
    let told = upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        vec![tool(2, "a) M3 S9000 (b", "x;y\n$H")],
    );
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(
        text.contains("(Tool change: T2 a_ M3 S9000 _b)\n"),
        "{text}"
    );
    // the description stays inside its comment: no line but a comment holds the `$H`
    assert!(
        text.lines()
            .filter(|l| l.contains("$H"))
            .all(|l| l.starts_with('(') && l.ends_with(')')),
        "{text}"
    );
    assert!(!text.contains(';'), "{text}");
}

#[test]
fn s1b_c10_a_plate_on_the_workpiece_needs_its_touch_point_in_the_config() {
    let on_stock = |at| Measure::PlateOnStock {
        at_mm: at,
        thickness_mm: PlateMm::new(10.0).unwrap(),
    };
    let mut m = mill(Some(described(on_stock(None))));
    let (reason, line, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(line, 15, "the line of T2 M6");
    assert_eq!(
        text,
        "Line 15: a plate on the workpiece needs its touch point in the machine config or the job's stock centre"
    );
    let mut m = mill(Some(described(on_stock(Some(
        WorkXy::new(100.0, 75.0).unwrap(),
    )))));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    assert!(held(&m).contains("G0 X100 Y75\nG91 G38.2 Z-45 F50\nG90\nG10 L20 P0 Z10\n"));
    // a job with one tool changes nothing, so it needs no touch point
    let one_tool =
        "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nG1 X5 F300\nM5\nM2\n";
    let mut m = mill(Some(described(on_stock(None))));
    assert!(accepted(&upload(&mut m, one_tool, Vec::new())));
}

#[test]
fn s1b_c10_the_probe_fields_of_the_manual_pause_come_from_the_config() {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.probe = PauseProbe {
        on: true,
        plate_mm: PlateMm::new(12.5).unwrap(),
        feed_mm_min: ProbeFeedMmMin::new(75.0).unwrap(),
        distance_mm: machine_formats_core::units::ProbeDistance::new(30.0).unwrap(),
    };
    let mut m = mill(Some(spindle_config(section)));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    let text = held(&m);
    assert!(text.contains("Fit the probe clip."), "{text}");
    assert!(
        text.contains("G91 G38.2 Z-30 F75\nG90\nG10 L20 P0 Z12.5\n"),
        "{text}"
    );
}

#[test]
fn s1b_c10_a_changer_writes_the_pockets_and_a_tool_in_no_pocket_is_refused() {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.changer = Some(changer(&[(1, -100.0), (2, -120.0)], ChangerPath::Written));
    let mut m = mill(Some(spindle_config(section.clone())));
    let told = upload(&mut m, &fixture("hello_mill.ngc"), Vec::new());
    assert!(accepted(&told), "{told:?}");
    let text = held(&m);
    assert!(text.contains("G49\n"), "the sensor's reference run: {text}");
    assert!(
        text.contains("M8\n(Tool is out of the holder: T1)\nM0\n")
            || text.contains("(Tool is out of the holder"),
        "{text}"
    );
    section.changer = Some(changer(&[(1, -100.0)], ChangerPath::Written));
    let mut m = mill(Some(spindle_config(section)));
    let (reason, line, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(
        (line, text.as_str()),
        (15, "Line 15: T2 is in no pocket of the magazine")
    );
}

#[test]
fn s1b_c10_a_changer_the_dialect_cannot_use_is_refused_never_written_plain() {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.changer = Some(changer(
        &[(1, -100.0), (2, -120.0)],
        ChangerPath::ControllerMacro,
    ));
    let mut m = mill(Some(spindle_config(section)));
    let (_, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert!(
        text.contains("the controller's changer macro needs grblHAL"),
        "{text}"
    );
    // on grblHAL the macro is `T<n> M6` itself
    let mut section = SpindleSection::new(Mill::GrblHal);
    section.changer = Some(changer(
        &[(1, -100.0), (2, -120.0)],
        ChangerPath::ControllerMacro,
    ));
    let mut m = machine(
        Family::GrblHal,
        JobMode::Spindle,
        1000,
        Some(spindle_config(section)),
    );
    let told = upload(&mut m, &fixture("hello_mill.ngc"), Vec::new());
    assert!(accepted(&told), "{told:?}");
    assert!(held(&m).contains("T2 M6\n"));
}

// ---- the section is checked again when the job is taken ----------------------------------------

fn travel() -> Event {
    Event::Travel(Some(TravelBox {
        min: [-400.0, -300.0],
        max: [0.0, 0.0],
        z: Some([-60.0, 0.0]),
    }))
}

#[test]
fn a_dialect_key_of_another_controller_is_refused_with_the_words_of_a_set() {
    let config = spindle_config(SpindleSection::new(Mill::LinuxCnc));
    let mut m = mill(Some(config));
    let (reason, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(
        text,
        "spindle.dialect: mill-linuxcnc is not for a GRBL controller"
    );
}

#[test]
fn a_position_outside_the_travel_now_is_refused_and_one_inside_is_not() {
    let mut section = SpindleSection::new(Mill::Grbl);
    let mut change = plate_change(Measure::None);
    change.change_at_mm = Some(xy(-900.0, -10.0));
    section.change = Some(change);
    let mut m = mill(Some(spindle_config(section.clone())));
    m.handle(travel());
    let (_, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(
        text,
        "spindle.change.change_at_mm.x: -900 is outside the travel (X -400 to 0)"
    );
    // a route point and a pick height were never checked by the Set
    let mut change = plate_change(plate());
    change.route_mm = vec![xy(-60.0, 50.0)];
    section.change = Some(change);
    let mut m = mill(Some(spindle_config(section.clone())));
    m.handle(travel());
    let (_, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(
        text,
        "spindle.change.route_mm.0.y: 50 is outside the travel (Y -300 to 0)"
    );
    let mut deep = changer(&[(1, -100.0), (2, -120.0)], ChangerPath::Written);
    deep.pockets[1].pick_z_mm = coord(-70.0);
    section.change = None;
    section.changer = Some(deep);
    let mut m = mill(Some(spindle_config(section)));
    m.handle(travel());
    let (_, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(
        text,
        "spindle.changer.pockets.1.pick_z_mm: -70 is below the Z travel (Z -60 to 0)"
    );
}

#[test]
fn a_header_line_with_a_byte_outside_ascii_is_refused_as_dialect_text_is() {
    let mut section = SpindleSection::new(Mill::Grbl);
    section.header = vec!["(Grüße)".to_owned()];
    let mut m = mill(Some(spindle_config(section)));
    let told = upload(&mut m, &fixture("hello_mill.ngc"), Vec::new());
    assert_eq!(refusal(&told).0, RejectReason::NotAscii);
}

// ---- S1b-C29: a held job keeps its translation ---------------------------------------------------

#[test]
fn s1b_c29_a_held_job_keeps_the_translation_made_when_it_was_assembled() {
    let mut first = SpindleSection::new(Mill::Grbl);
    first.header = vec!["(first header)".to_owned()];
    let mut m = mill(Some(spindle_config(first)));
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    let before = held(&m);
    assert!(before.contains("(first header)\n"));
    let blocks_before = m.stored_blocks()[0].1.clone();
    let mut second = SpindleSection::new(Mill::Grbl);
    second.header = vec!["(second header)".to_owned()];
    m.set_machine_config(Some(StoredConfig {
        config: spindle_config(second),
        base: "b2".to_owned(),
    }));
    assert_eq!(held(&m), before, "the held text");
    assert_eq!(
        m.stored_blocks()[0].1,
        blocks_before,
        "the table keeps base b1"
    );
    assert_eq!(m.stored_blocks()[0].1.base.as_deref(), Some("b1"));
    // the job that streams is the held one
    let out = m.handle(Event::Message(
        Message::Start {
            job_id: common::job_id(),
        },
        owner(),
    ));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, curvyo_connector_core::ControllerCommand::Start { .. })),
        "{out:?}"
    );
    assert_eq!(held(&m), before, "the job that streams is the held one");
}

// ---- S1b-C26: Continue over a described change ---------------------------------------------------

/// What Continue offers of the interrupted row: its restart cause and the entry lines.
fn continue_row(m: &Machine) -> (Option<String>, Vec<u32>) {
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!("a job list")
    };
    let row = waiting
        .into_iter()
        .find(|e| e.interrupted_at.is_some())
        .expect("the interrupted row");
    (
        row.restart_cause.clone(),
        row.entry_points.iter().map(|p| p.line).collect(),
    )
}

#[test]
fn s1b_c26_a_job_with_a_described_change_is_interrupted_at_every_output_line() {
    let text = fixture("hello_mill.ngc");
    let mut probe = mill(Some(described(plate())));
    assert!(accepted(&upload(&mut probe, &text, Vec::new())));
    let lines = u32::try_from(held(&probe).lines().count()).unwrap();
    let spans = probe.stored_blocks()[0].1.change_spans();
    assert!(!spans.is_empty(), "the second tool is a described change");
    let mut offered = 0;
    for line in 1..=lines {
        let mut m = mill(Some(described(plate())));
        assert!(accepted(&upload(&mut m, &text, Vec::new())));
        m.handle(Event::Message(
            Message::Start {
                job_id: common::job_id(),
            },
            owner(),
        ));
        m.handle(Event::Progress {
            line,
            elapsed_ms: 100,
        });
        m.handle(Event::ControllerLost);
        m.handle(Event::ControllerConnected);
        m.handle(Event::MachinePosition {
            machine: Some([-50.0, -50.0, 0.0].map(curvyo_connector_core::Millimetres)),
            offset: Some([0.0; 3].map(curvyo_connector_core::Millimetres)),
        });
        m.handle(Event::Homed);
        let (cause, points) = continue_row(&m);
        if let Some(&(first, last)) = spans.iter().find(|&&(a, b)| (a..=b).contains(&line)) {
            // a stop in a change is a stop at it, or the entry after the measured new tool
            // (x0k2 slice 3): never a line inside the change before its last hold
            assert!(
                points.iter().all(|&p| p <= first || p > last)
                    || cause.as_deref() == Some("Stopped at a tool change"),
                "line {line}: {points:?} {cause:?} in {first}..{last}"
            );
            if cause.as_deref() == Some("Stopped at a tool change") {
                assert!(points.is_empty(), "line {line}: {points:?}");
            }
        }
        offered += usize::from(!points.is_empty());
    }
    assert!(
        offered > 5,
        "entries are offered outside the change: {offered}"
    );
}

// ---- review findings of step 3 ---------------------------------------------------------------

fn grblhal_with(changer: Option<Changer>, change: Option<ChangeDescription>) -> Machine {
    let mut section = SpindleSection::new(Mill::GrblHal);
    section.changer = changer;
    section.change = change;
    machine(
        Family::GrblHal,
        JobMode::Spindle,
        1000,
        Some(spindle_config(section)),
    )
}

#[test]
fn s1b_c10_a_changer_macro_wins_over_a_description_as_the_apps_export_does() {
    let macro_changer = || changer(&[(1, -100.0), (2, -120.0)], ChangerPath::ControllerMacro);
    let mut both = grblhal_with(Some(macro_changer()), Some(plate_change(plate())));
    let told = upload(&mut both, &fixture("hello_mill.ngc"), Vec::new());
    assert!(accepted(&told), "{told:?}");
    let mut only = grblhal_with(Some(macro_changer()), None);
    assert!(accepted(&upload(
        &mut only,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
    assert_eq!(held(&both), held(&only), "the description is not written");
    assert!(held(&both).contains("T2 M6\n"));
    assert!(!held(&both).contains("G53"), "{}", held(&both));
}

#[test]
fn s1b_c10_an_air_marker_the_connector_has_no_add_on_for_is_refused() {
    let marker = AirChoice::Marker {
        hook: HookId::new("air-pump").unwrap(),
        default_flow_pct: AirFlow::new(100).unwrap(),
    };
    let mut section = LaserSection::new(LaserDialect::Grbl);
    section.air = marker;
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: Vec::new(),
    };
    let mut m = machine(Family::Grbl, JobMode::Laser, 1000, Some(config));
    let (reason, _, text) = refusal(&upload(&mut m, &fixture("air_pump.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(
        text,
        "The air add-on air-pump is not configured on this connector"
    );
    m.set_addons(vec![("air-pump".to_owned(), false)]);
    let (_, _, text) = refusal(&upload(&mut m, &fixture("air_pump.ngc"), Vec::new()));
    assert_eq!(
        text,
        "The air add-on air-pump takes no flow steps (set flow = true)"
    );
    m.set_addons(vec![
        ("other".to_owned(), true),
        ("air-pump".to_owned(), true),
    ]);
    assert!(accepted(&upload(
        &mut m,
        &fixture("air_pump.ngc"),
        Vec::new()
    )));
}

#[test]
fn s1b_c23_a_config_this_connector_cannot_read_refuses_canonical_jobs_and_takes_dialect_text() {
    let mut m = mill(None);
    m.set_config_unreadable(true);
    let (reason, _, text) = refusal(&upload(&mut m, &fixture("hello_mill.ngc"), Vec::new()));
    assert_eq!(reason, RejectReason::NotCanonical);
    assert_eq!(text, "This machine needs a newer connector");
    m.set_config_unreadable(false);
    assert!(accepted(&upload(
        &mut m,
        &fixture("hello_mill.ngc"),
        Vec::new()
    )));
}

#[test]
fn s1b_c18_a_changer_the_dialect_cannot_use_is_refused_when_stored() {
    use curvyo_connector_core::machine_config::{Known, check};
    let mut section = SpindleSection::new(Mill::Grbl);
    section.changer = Some(changer(&[(1, -100.0)], ChangerPath::ControllerMacro));
    let known = Known {
        travel: None,
        dialect_keys: None,
        controller: "GRBL",
    };
    let refused = check(&spindle_config(section.clone()), &known).unwrap_err();
    assert_eq!(
        refused.0,
        "spindle.changer.path: the controller's changer macro needs grblHAL"
    );
    section.dialect = Mill::GrblHal;
    check(&spindle_config(section.clone()), &known).unwrap();
    section.dialect = Mill::LinuxCnc;
    section.changer = Some(changer(&[(1, -100.0)], ChangerPath::Written));
    let refused = check(&spindle_config(section), &known).unwrap_err();
    assert_eq!(
        refused.0,
        "spindle.changer.path: the changer's written moves are for GRBL and grblHAL only"
    );
}
