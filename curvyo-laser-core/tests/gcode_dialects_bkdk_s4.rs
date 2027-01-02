//! `specs/bkdk-canonical-machine-interface` S4-C8 and the app half of S4-C9 in the laser core: the
//! three further G-code dialects are output formats (stored `smoothie`, `fluidnc`, `marlin`), ride
//! record 17, round-trip through the record and the page copy, and an older build reads any of
//! them as damaged, never as GRBL. `CURVYO_UPDATE_GOLDEN=1` rewrites the record golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod job_fixtures;

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write;
use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_laser_core::job::{FrameShape, PlanCache, Start, build_job, dialect, write_frame};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_laser_core::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, MachineProfile, OutputFormat,
    ProfileCopy, RecordError, read_copy, read_record, record_file_name, write_copy, write_record,
};
use job_fixtures::{Page, leaf, line, plain, settings};
use serde_json::json;

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const THREE: [OutputFormat; 3] = [
    OutputFormat::Smoothie,
    OutputFormat::FluidNc,
    OutputFormat::Marlin,
];

fn profile_in(format: OutputFormat) -> MachineProfile {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    profile.values.output_format = format;
    profile
}

fn one_cut(format: OutputFormat) -> Page {
    let mut page = Page::new();
    page.values().output_format = format;
    page.operation(
        Cut,
        "Cut 1",
        settings(
            Cut,
            json!({"main": {"power_pct": 50.0, "speed_mm_min": 600, "passes": 1}}),
        ),
        plain(),
        vec![leaf(vec![line(
            Point::new(20.0, 20.0),
            Point::new(120.0, 20.0),
        )])],
    );
    page
}

/// The pick lists the five formats in the order of `Dialect::ALL`, each with the key of its writer.
#[test]
fn the_pick_lists_five_formats_in_the_order_of_the_dialect_table() {
    let keys: Vec<&str> = OutputFormat::ALL
        .iter()
        .map(|format| dialect(*format).key())
        .collect();
    let table: Vec<&str> = machine_formats_core::laser::Dialect::ALL
        .iter()
        .map(|dialect| dialect.key())
        .collect();
    assert_eq!(keys, table);
    assert_eq!(
        keys,
        [
            "laser-grbl",
            "laser-grblhal",
            "laser-smoothie",
            "laser-fluidnc",
            "laser-marlin"
        ]
    );
    for format in OutputFormat::ALL {
        assert_eq!(OutputFormat::parse(format.as_str()), Some(*format));
        assert_eq!(curvyo_laser_core::job::extension(*format), "gcode");
    }
    for format in THREE {
        assert!(format.is_gcode_dialect());
        assert!(
            !format.hardware_tested(),
            "{format:?} is from documentation"
        );
        assert!(!format.has_analog_output());
    }
    assert!(!OutputFormat::GrblHal.is_gcode_dialect());
}

/// S4-C8: a profile in one of the three round-trips through the library record, written as 17; a
/// GRBL or grblHAL record is written as before.
#[test]
fn a_profile_in_one_of_the_three_round_trips_through_the_record_as_format_17() {
    for format in THREE {
        let profile = profile_in(format);
        let text = write_record(&profile);
        assert!(text.starts_with("{\n  \"format_version\": 17,"), "{text}");
        assert!(text.contains(&format!("\"output_format\": \"{}\"", format.as_str())));
        let read = read_record(&record_file_name(ID), &text).unwrap();
        assert_eq!(read, profile);
        assert_eq!(write_record(&read), text, "read, write is the identity");
    }
    for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
        let text = write_record(&profile_in(format));
        assert!(!text.contains("\"format_version\": 17"), "{format:?}");
    }
}

/// S4-C8: the golden record 17 reads and writes back byte for byte.
#[test]
fn the_record_17_golden_reads_and_writes_back() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/machine_profiles/format17_gcode_dialect.json");
    let text = write_record(&profile_in(OutputFormat::FluidNc));
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let golden = std::fs::read_to_string(&path).unwrap();
    assert_eq!(golden, text);
    let read = read_record(&record_file_name(ID), &golden).unwrap();
    assert_eq!(read.values.output_format, OutputFormat::FluidNc);
    assert_eq!(write_record(&read), golden);
}

/// S4-C8: a record of format 16 or below naming one of the three is damaged (an older build read
/// it as an unknown format, never GRBL), and a record of format 20 is newer.
#[test]
fn an_older_record_naming_one_of_the_three_is_damaged_and_a_newer_one_is_skipped() {
    for format in THREE {
        let text = write_record(&profile_in(format));
        let name = record_file_name(ID);
        for older in [16, 15, 11, 6] {
            let old = text.replacen(
                "\"format_version\": 17",
                &format!("\"format_version\": {older}"),
                1,
            );
            assert_eq!(
                read_record(&name, &old),
                Err(RecordError::Damaged),
                "{format:?} in format {older}"
            );
        }
        let newer = text.replacen("\"format_version\": 17", "\"format_version\": 20", 1);
        assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
    }
}

/// S4-C8: the page copy of a project carries the stored spelling and reads it back; a spelling the
/// build does not know is damaged and never GRBL (what an older build sees).
#[test]
fn the_page_copy_round_trips_and_an_unknown_spelling_is_never_grbl() {
    for format in THREE {
        let copy = ProfileCopy::of(&profile_in(format));
        let map = write_copy(&copy);
        assert_eq!(map["output_format"], json!(format.as_str()));
        let read = read_copy(Some(&map), None);
        assert!(!read.output_format_damaged);
        assert_eq!(read.copy, copy);
    }
    let mut map = write_copy(&ProfileCopy::of(&profile_in(OutputFormat::Marlin)));
    map.insert("output_format".to_owned(), json!("reprap"));
    assert!(read_copy(Some(&map), None).output_format_damaged);
}

/// S4-C8: each of the three writes its file through its own writer (the S1-C6 round trip runs in
/// `write`), names itself, and only the GRBL protocol frames.
#[test]
fn each_of_the_three_writes_names_itself_and_only_fluidnc_frames() {
    let mut texts = Vec::new();
    for format in THREE {
        let page = one_cut(format);
        let built = build_job(&page.input, &[], &mut PlanCache::default());
        let bytes = write(format, &built.job);
        assert!(!bytes.is_empty(), "{format:?}");
        texts.push(String::from_utf8(bytes).unwrap());
        let frame = write_frame(format, &built.job, FrameShape::Rectangle);
        assert_eq!(
            frame.is_some(),
            format == OutputFormat::FluidNc,
            "{format:?}"
        );
    }
    assert_ne!(texts[0], texts[1], "Smoothieware is not FluidNC's file");
    assert_ne!(texts[1], texts[2], "Marlin is not FluidNC's file");
    assert_eq!(
        curvyo_laser_core::job::name(OutputFormat::FluidNc),
        "FluidNC"
    );
    assert_eq!(
        curvyo_laser_core::job::file_type(OutputFormat::Smoothie),
        "Smoothieware G-code"
    );
}

/// The writer never turns constant power into dynamic or drops a word: a job the dialect lacks something for is refused
/// (a typed error naming the dialect), the same facts `job_refusals` words for Export and Send.
#[test]
fn write_refuses_a_job_the_dialect_cannot_write_instead_of_changing_it() {
    use machine_formats_core::laser::Lack;
    let mut page = one_cut(OutputFormat::Smoothie);
    page.values().laser_mode = false;
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    let refused = curvyo_laser_core::job::write(OutputFormat::Smoothie, &built.job).unwrap_err();
    assert_eq!(refused.dialect, "Smoothieware");
    assert!(refused.lacks.contains(&Lack::ConstantPower), "{refused}");
    assert_eq!(
        curvyo_laser_core::job::job_refusals(&built.job).len(),
        refused.lacks.len()
    );
    // the same job in dynamic power writes
    let mut page = one_cut(OutputFormat::Smoothie);
    page.values().laser_mode = true;
    let built = build_job(&page.input, &[], &mut PlanCache::default());
    assert!(curvyo_laser_core::job::write(OutputFormat::Smoothie, &built.job).is_ok());
}

/// `job_refusals` reads the job, `write` the program built from it: both must find the same lacks.
#[test]
fn job_refusals_and_write_find_the_same_lacks_for_every_kind_of_job() {
    use curvyo_laser_core::job::{AirOut, job_refusals, lack_sentence, write_with_air};
    let pump = |drive| {
        vec![Addon::AirPump(AirPump {
            default_flow: FlowPercent::new(50).unwrap(),
            drive,
            output: AnalogOutput::new(0).unwrap(),
            hook: (drive == Drive::Hook).then(|| HookAddonId::parse("air").unwrap()),
        })]
    };
    let mut found = std::collections::BTreeSet::new();
    for &format in OutputFormat::ALL {
        for bits in 0..16_u8 {
            for drive in [None, Some(Drive::Controller), Some(Drive::Hook)] {
                let mut page = if bits & 1 == 0 {
                    one_cut(format)
                } else {
                    Page::new()
                };
                let values = page.values();
                values.output_format = format;
                values.laser_mode = bits & 2 == 0;
                values.air_assist = bits & 4 == 0;
                values.addons = drive.map_or_else(Vec::new, pump);
                if bits & 8 != 0 {
                    page = page.start(Start::HomeThenOrigin);
                }
                let job = build_job(&page.input, &[], &mut PlanCache::default()).job;
                // the machine's own drive: an export drops a pump the dialect cannot drive, the pick names it
                let air = drive.map(|drive| match drive {
                    Drive::Controller => AirOut::Analog {
                        output: AnalogOutput::new(0).unwrap(),
                    },
                    Drive::Hook => AirOut::Marker {
                        id: HookAddonId::parse("air").unwrap(),
                        flow_capable: true,
                    },
                });
                let lacks = write_with_air(format, &job, air.as_ref())
                    .err()
                    .map_or_else(Vec::new, |e| e.lacks);
                let words: Vec<String> = lacks.iter().map(|&l| lack_sentence(format, l)).collect();
                assert_eq!(job_refusals(&job), words, "{format:?} {bits:04b}");
                found.extend(lacks.iter().map(|l| l.words()));
            }
        }
    }
    // every lack a laser job can have came up; its outputs are the connector's
    assert_eq!(found.len(), 4, "{found:?}");
}
