//! Tester round 2 for `specs/bkdk-canonical-machine-interface` slice 4 at the public session:
//! S4-C10 (Send enabled exactly for `FluidNC` on a GRBL connector and Smoothieware on a Smoothie
//! connector; Marlin shows "Export only" and offers no Send), S4-C2 and S4-C14 (Export of one laser
//! page per dialect writes the dialect's file), S4-C5 and S4-C6 (a refusal writes and sends no byte).
//! Every expectation is a whole text, written from the specification and the Smoothie, `FluidNC` and
//! Marlin documentation cited in the ADR; all three tables are unverified against firmware.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{
    Document, DocumentSize, NewOperation, NewOutputPage, Point, RectBounds, Timestamp, pack,
};
use curvyo_editor_wasm::Session;
use curvyo_laser_core::{MachineProfile, new_profile_id, record_file_name, write_record};
use serde_json::Value;

const ADDR: &str = "127.0.0.1:9";

fn page() -> (Session, String) {
    let doc = Document::new(1);
    let laser = doc
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let page = doc.pages().into_iter().find(|p| p.id == laser.id).unwrap();
    let mfg = page.kind.manufacturing().unwrap();
    let rect = doc.create_rect(RectBounds::from_corners(
        Point::new(page.origin.x + 10.0, page.origin.y + 10.0),
        Point::new(page.origin.x + 30.0, page.origin.y + 20.0),
    ));
    let op = doc
        .add_operation(
            mfg,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![rect]],
        )
        .unwrap();
    let mut s = Session::open(5, &pack(&doc, "t").unwrap()).unwrap();
    s.set_clock(|| Timestamp::from_secs(1_762_948_800));
    assert!(s.activate_page(&laser.id));
    let mut profile = MachineProfile::generic_laser();
    profile.id = new_profile_id([9; 16]);
    profile.modified = 1_000;
    "K40".clone_into(&mut profile.values.name);
    profile.work_area = DocumentSize::from_mm(400.0, 300.0);
    ADDR.clone_into(&mut profile.connection.connector_address);
    let id = profile.id.clone();
    s.load_machine_profiles(&[(record_file_name(&profile.id), write_record(&profile))]);
    assert!(s.pick_machine_profile(&profile.id));
    s.set_send_link("paired");
    let _ = s.edit_operation_setting(op, "main", "power", 50.0);
    let _ = s.edit_operation_setting(op, "main", "speed", 600.0);
    (s, id)
}

fn group(s: &Session) -> Value {
    serde_json::from_str(&s.output_group_json()).unwrap()
}

fn export_text(s: &mut Session) -> Option<String> {
    s.export_job("p.curvyo")
        .map(|e| String::from_utf8(e.bytes).unwrap())
}

fn send_text(s: &mut Session) -> Option<String> {
    s.send_job().map(|e| String::from_utf8(e.bytes).unwrap())
}

fn pick_row(s: &Session, id: &str, format: &str) -> Value {
    let view = serde_json::to_value(s.machines_view()).unwrap();
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["rows"].as_array().unwrap().clone())
        .find(|row| row["id"] == id)
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "output")
        .unwrap()["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == format)
        .unwrap()
        .clone()
}

fn choose(s: &mut Session, id: &str, format: &str) {
    assert_eq!(s.set_machine_value(id, "output", format, 3), Ok(None));
    let _ = s.follow_machine();
}

fn connect(s: &mut Session, id: &str, name: &str, keys: &str) {
    s.set_send_controller_name(name);
    s.set_send_dialect_keys(keys);
    s.connector_config_take(id, "unsupported", true, "workshop-pi", 10);
}

const HEADER: &str = "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\n";
const RECT_GRBL: &str = "G21\nG90\nG17\nM5\nM4 S0\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nM5\nG0 X0.000 Y0.000\n";

/// S4-C10 and S4-C2: Send is enabled for the two dialects with a link, the three files are written
/// whole; `FluidNC`'s equals GRBL's (the ADR cites no difference), Smoothieware has fractions and no
/// M4, Marlin has integers 0 to 255 and inline power.
#[test]
fn s4_c10_c2_export_and_send_per_dialect_on_the_fitting_controller() {
    let (mut s, id) = page();
    choose(&mut s, &id, "fluidnc");
    connect(&mut s, &id, "GRBL", "mill-grbl,laser-grbl,laser-fluidnc");
    assert_eq!(
        group(&s)["send"]["enabled"],
        true,
        "{:?}",
        group(&s)["send"]
    );
    assert_eq!(export_text(&mut s), Some(format!("{HEADER}{RECT_GRBL}")));
    assert_eq!(send_text(&mut s), Some(format!("{HEADER}{RECT_GRBL}")));

    let (mut s, id) = page();
    choose(&mut s, &id, "smoothie");
    connect(&mut s, &id, "Smoothieware", "mill-smoothie,laser-smoothie");
    assert_eq!(
        group(&s)["send"]["enabled"],
        true,
        "{:?}",
        group(&s)["send"]
    );
    let smoothie = format!(
        "{HEADER}G21\nG90\nG17\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S0.500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nG0 X0.000 Y0.000\n"
    );
    assert_eq!(export_text(&mut s), Some(smoothie.clone()));
    assert_eq!(send_text(&mut s), Some(smoothie));
}

/// S4-C10: Marlin is Export only: the pick says so, the page has no Send, and Export writes the file.
#[test]
fn s4_c10_marlin_shows_export_only_and_offers_no_send() {
    let (mut s, id) = page();
    choose(&mut s, &id, "marlin");
    let row = pick_row(&s, &id, "marlin");
    // ux-notes 9.2 reads S4-C10's "shows Export only" as no caption (the missing Send says it); the
    // spec line still says "shows"; reported as a finding for the lead. The row says what it can.
    assert_eq!(row["status"], "Untested on hardware");
    let view = serde_json::to_value(s.machines_view()).unwrap();
    let body = view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|x| x["rows"].as_array().unwrap().clone())
        .find(|r| r["id"] == id)
        .unwrap();
    assert!(
        body["connection"].is_null(),
        "no Connection group for Marlin"
    );
    connect(&mut s, &id, "GRBL", "mill-grbl,laser-grbl,laser-fluidnc");
    assert!(
        group(&s)["send"].is_null() || group(&s)["send"]["enabled"] == false,
        "{:?}",
        group(&s)["send"]
    );
    assert_eq!(send_text(&mut s), None);
    let marlin = export_text(&mut s).unwrap();
    // Integer S 0 to 255 (50 % is 128) and the power switched inline (`M4 I`, `M5 I`).
    assert_eq!(
        marlin,
        format!(
            "{HEADER}G90\nM5\nM4 I S0\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S128\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nM5 I\nG0 X0.000 Y0.000\n"
        )
    );
}

/// S4-C9 at the page: a dialect key the connector's controller does not list gives no Send and no byte.
#[test]
fn s4_c9_a_controller_that_does_not_list_the_key_gets_no_send() {
    for (format, name, keys) in [
        ("fluidnc", "Smoothieware", "mill-smoothie,laser-smoothie"),
        ("smoothie", "GRBL", "mill-grbl,laser-grbl,laser-fluidnc"),
        ("fluidnc", "GRBL", "mill-grbl,laser-grbl"),
    ] {
        let (mut s, id) = page();
        choose(&mut s, &id, format);
        connect(&mut s, &id, name, keys);
        assert_eq!(
            group(&s)["send"]["enabled"],
            false,
            "{format} on {name}: {:?}",
            group(&s)["send"]
        );
        assert_eq!(send_text(&mut s), None, "{format} on {name}");
        assert!(
            export_text(&mut s).is_some(),
            "Export is never blocked by the link ({format})"
        );
    }
}

/// S4-C6: Smoothieware has no constant power mode; Laser mode off asks for it, so neither Export
/// nor Send writes a byte, in one sentence naming the mode.
#[test]
fn s4_c6_a_missing_power_mode_refuses_export_and_send_by_name() {
    let (mut s, id) = page();
    choose(&mut s, &id, "smoothie");
    connect(&mut s, &id, "Smoothieware", "mill-smoothie,laser-smoothie");
    assert_eq!(s.set_machine_value(&id, "laser_mode", "off", 4), Ok(None));
    let _ = s.follow_machine();
    assert_eq!(export_text(&mut s), None);
    assert_eq!(send_text(&mut s), None);
    let g = group(&s);
    let texts: Vec<&str> = g["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["text"].as_str())
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Smoothieware has no constant power mode")),
        "{texts:?}"
    );
}

/// S4-C15 (fix round 2, tester round 3): the save dialog's file type of GRBL and grblHAL does not
/// change, and only the three dialects of record 17 read ", untested on hardware".
#[test]
fn s4_c15_the_file_type_line_gains_untested_only_for_the_three_dialects() {
    let want = [
        ("grbl", "GRBL G-code"),
        ("grblhal", "grblHAL G-code"),
        ("smoothie", "Smoothieware G-code, untested on hardware"),
        ("fluidnc", "FluidNC G-code, untested on hardware"),
        ("marlin", "Marlin G-code, untested on hardware"),
    ];
    for (format, line) in want {
        let (mut s, id) = page();
        choose(&mut s, &id, format);
        let exported = s.export_job("p.curvyo").unwrap();
        assert_eq!(exported.file_type, line, "{format}");
    }
}

const SMOOTHIE_FILE: &str = "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\nG21\nG90\nG17\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S0.500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nG0 X0.000 Y0.000\n";

/// S4-C10 (closing round): the real Smoothieware connector still reports mode "spindle" through
/// `set_send_controller`; a laser page of the Smoothieware output still gets Send and the whole file.
/// A GRBL connector reporting "spindle" still gets neither Send nor a byte for a laser page.
#[test]
fn s4_c10_a_smoothie_connector_reporting_spindle_sends_the_whole_laser_file() {
    let (mut s, id) = page();
    choose(&mut s, &id, "smoothie");
    connect(&mut s, &id, "Smoothieware", "mill-smoothie,laser-smoothie");
    s.set_send_controller("gcode", "spindle");
    assert_eq!(
        group(&s)["send"]["enabled"],
        true,
        "{:?}",
        group(&s)["send"]
    );
    assert_eq!(send_text(&mut s), Some(SMOOTHIE_FILE.to_owned()));

    let (mut g, id) = page();
    choose(&mut g, &id, "fluidnc");
    connect(&mut g, &id, "GRBL", "mill-grbl,laser-grbl,laser-fluidnc");
    g.set_send_controller("gcode", "spindle");
    assert_eq!(
        group(&g)["send"]["enabled"],
        false,
        "{:?}",
        group(&g)["send"]
    );
    assert_eq!(send_text(&mut g), None);
}

/// S4-C8 (closing round): the project-file golden of a laser page naming the unknown output format
/// "reprap" opens, blocks Export with the damaged-profile words, writes nothing and does not fall back to GRBL.
#[test]
fn s4_c8_the_unknown_output_format_golden_blocks_by_name_and_writes_nothing() {
    let bytes = std::fs::read(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-document-core/tests/fixtures/laser_output_unknown_format_v110.curvyo"),
    )
    .unwrap();
    let page = curvyo_document_core::unpack(3, &bytes)
        .unwrap()
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap();
    let mut s = Session::open(3, &bytes).unwrap();
    s.load_machine_profiles_json("[]");
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&page.id));
    let v = group(&s);
    assert_eq!(v["export"]["enabled"], false, "{v}");
    let blocks: Vec<&str> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["severity"] == "block")
        .map(|c| c["text"].as_str().unwrap())
        .collect();
    // the page's own machine value is unreadable: the existing "damaged" words (S1b-C23's "newer Curvyo" is for machine keys)
    assert_eq!(
        blocks,
        [
            "The machine profile of this page is damaged.",
            "Nothing runs. Assign items to an operation."
        ],
        "{v}"
    );
    assert_eq!(v["machine"], "Machine profile damaged", "{v}");
    assert_eq!(
        v["export"]["tooltip"], "The machine profile of this page is damaged.",
        "{v}"
    );
    assert_eq!(export_text(&mut s), None);
}
