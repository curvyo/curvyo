//! `specs/0140` slice 3b in the laser crate (criterion 2; adrs P1; ux-notes LP8): the Frame power
//! field of the profile record (format 18, written only above 0, never in the page copy), its
//! clamp, and the frame bytes at a power: at 0 % exactly today's, above it the approach dark, one
//! `M4`, the outline at `floor(permille × S max / 1000)` and `M5` before any move back.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the files; review the diff.
#![allow(clippy::unwrap_used, clippy::missing_panics_doc)]

mod job_fixtures;

use std::path::PathBuf;

use curvyo_connector_core::{JobMode, check_frame_power, frame_s_cap};
use curvyo_laser_core::job::{
    FrameShape, PlanCache, Start, build_frame_job, frame_s, write_frame, write_frame_at,
};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_laser_core::{
    FramePermille, MachineProfile, OriginCorner, RecordError, clamp_frame_power, read_record,
    record_file_name, write_record,
};
use job_fixtures::{Page, leaf, own, plain, rect};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path)
}

fn golden(path: &str, text: &str) {
    let file = fixture(path);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&file, text).unwrap();
    }
    let stored = std::fs::read_to_string(&file).unwrap_or_else(|_| panic!("missing golden {path}"));
    assert_eq!(text, stored, "{path} differs from its golden");
}

fn page(start: Start) -> Page {
    let mut page = Page::new().corner(OriginCorner::BottomLeft).start(start);
    page.operation(
        Cut,
        "Cut 1",
        own(Cut, 90.0, 300, 1),
        plain(),
        vec![leaf(vec![rect(20.0, 20.0, 30.0, 20.0)])],
    );
    page
}

fn frame(start: Start, permille: u16) -> String {
    let page = page(start);
    let built = build_frame_job(&page.input, &[], &mut PlanCache::default());
    let format = page.input.machine.values.output_format;
    let power = FramePermille::new(u64::from(permille)).unwrap();
    String::from_utf8(write_frame_at(format, &built.job, FrameShape::Rectangle, power).unwrap())
        .unwrap()
}

fn permille(n: u64) -> FramePermille {
    FramePermille::new(n).unwrap()
}

#[test]
fn c2_at_zero_percent_the_frame_is_todays_byte_for_byte() {
    for start in [Start::MachineOrigin, Start::HeadPosition] {
        let page = page(start);
        let built = build_frame_job(&page.input, &[], &mut PlanCache::default());
        let format = page.input.machine.values.output_format;
        assert_eq!(
            write_frame_at(
                format,
                &built.job,
                FrameShape::Rectangle,
                FramePermille::default()
            ),
            write_frame(format, &built.job, FrameShape::Rectangle),
            "{start:?}"
        );
    }
}

#[test]
fn c2_a_powered_frame_lights_after_the_approach_and_ends_with_m5() {
    // 1.0 % of S max 1000 is S10.
    let text = frame(Start::MachineOrigin, 10);
    golden("output/grbl_frame/frame_rectangle_power_10.gcode", &text);
    let code: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
    let m4 = code.iter().position(|l| *l == "M4").unwrap();
    let first_move = code.iter().position(|l| l.starts_with("G1 ")).unwrap();
    assert_eq!(m4, first_move + 1, "M4 right after the approach");
    assert!(code[first_move].ends_with(" S0"), "the approach is dark");
    for line in &code[m4 + 1..code.len() - 1] {
        assert!(line.ends_with(" S10"), "{line}");
    }
    assert_eq!(code.last(), Some(&"M5"), "M5 last");
    assert_eq!(code.iter().filter(|l| l.contains("M4")).count(), 1);
    assert!(!text.contains("M3"));
    // The written frame passes the connector's own check at its cap, 5 % of 1000, as powered.
    let checked = check_frame_power(
        &text,
        Some(JobMode::Laser),
        frame_s_cap(Some(true), Some(1_000)),
    );
    assert!(checked.unwrap().powered);
    // One `S` above the cap is refused by the same check.
    let hot = text.replace(" S10", " S51");
    assert!(
        check_frame_power(
            &hot,
            Some(JobMode::Laser),
            frame_s_cap(Some(true), Some(1_000))
        )
        .is_err()
    );
}

#[test]
fn c2_a_powered_head_position_frame_goes_home_dark() {
    let text = frame(Start::HeadPosition, 10);
    let code: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
    let m5 = code.iter().rposition(|l| *l == "M5").unwrap();
    assert_eq!(m5, code.len() - 2, "M5 before the way home");
    assert!(code.last().unwrap().ends_with(" S0"), "{text}");
}

#[test]
fn c2_s_is_rounded_down_from_the_per_mille_of_s_max() {
    assert_eq!(frame_s(permille(10), 1_000), 10);
    assert_eq!(frame_s(permille(50), 255), 12);
    assert_eq!(frame_s(permille(13), 255), 3);
    assert_eq!(frame_s(permille(0), 1_000), 0);
}

#[test]
fn lp8_the_typed_frame_power_is_set_into_0_to_5_percent_in_tenths() {
    let typed = |value: f64| {
        let limited = clamp_frame_power(value).unwrap();
        (limited.value.get(), limited.notice)
    };
    assert_eq!(typed(1.0), (10, None));
    assert_eq!(
        typed(7.0),
        (50, Some("Frame power limited to 5 %.".to_owned()))
    );
    assert_eq!(
        typed(-1.0),
        (0, Some("Frame power limited to 0 %.".to_owned()))
    );
    assert_eq!(
        typed(1.26),
        (13, Some("Frame power rounded to 1.3 %.".to_owned()))
    );
    assert!(clamp_frame_power(f64::NAN).is_none());
    assert_eq!(FramePermille::MAX, 50);
    assert_eq!(FramePermille::default().get(), 0);
}

fn profile(permille: u16) -> MachineProfile {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    profile.frame_power = FramePermille::new(u64::from(permille)).unwrap();
    profile
}

#[test]
fn p1_a_record_with_frame_power_is_format_18_and_reads_back() {
    let text = write_record(&profile(13));
    golden("machine_profiles/format18_frame_power.json", &text);
    assert!(text.starts_with("{\n  \"format_version\": 18,"), "{text}");
    assert!(text.contains("\"frame_power_permille\": 13"));
    let read = read_record(&record_file_name(ID), &text).unwrap();
    assert_eq!(read.frame_power.get(), 13);
    assert_eq!(write_record(&read), text, "read, write is the identity");
}

#[test]
fn p1_a_record_at_zero_percent_keeps_its_older_format_and_bytes() {
    let text = write_record(&profile(0));
    assert!(!text.contains("frame_power"), "{text}");
    assert!(!text.contains("\"format_version\": 18"), "{text}");
    assert_eq!(
        text,
        write_record(&MachineProfile {
            id: ID.to_owned(),
            ..MachineProfile::generic_laser()
        })
    );
}

#[test]
fn p1_the_key_in_an_older_record_is_damaged_and_out_of_range_too() {
    let text = write_record(&profile(13));
    let name = record_file_name(ID);
    for older in [17, 16, 11] {
        let old = text.replacen(
            "\"format_version\": 18",
            &format!("\"format_version\": {older}"),
            1,
        );
        assert_eq!(
            read_record(&name, &old),
            Err(RecordError::Damaged),
            "{older}"
        );
    }
    let over = text.replacen(
        "\"frame_power_permille\": 13",
        "\"frame_power_permille\": 51",
        1,
    );
    assert_eq!(read_record(&name, &over), Err(RecordError::Damaged));
}
