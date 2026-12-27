//! Tester round 4 for `specs/bkdk-canonical-machine-interface` S2-C9 at the public session:
//! export and Send of a laser page whose connector holds the air pump as an output on a hook.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{
    Document, DocumentSize, NewOperation, NewOutputPage, Point, RectBounds, Timestamp, pack,
};
use curvyo_editor_wasm::Session;
use curvyo_laser_core::{MachineProfile, new_profile_id, record_file_name, write_record};
use serde_json::{Value, json};

const ADDR: &str = "127.0.0.1:9";
const CONNECTOR: &str = "workshop-pi";

/// A laser page on a connector profile with one cut rectangle; returns the session and the profile id.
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

fn held(config: &Value) -> String {
    json!({"type": "MachineConfig", "config": config, "base": "b2"}).to_string()
}

fn texts(s: &mut Session) -> (Option<String>, Option<String>) {
    let export = s
        .export_job("p.curvyo")
        .map(|e| String::from_utf8(e.bytes).unwrap());
    let sent = s.send_job().map(|e| String::from_utf8(e.bytes).unwrap());
    (export, sent)
}

fn checks(s: &Session) -> Vec<String> {
    let v: Value = serde_json::from_str(&s.output_group_json()).unwrap();
    v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            format!(
                "{} {}",
                c["severity"].as_str().unwrap(),
                c["text"].as_str().unwrap()
            )
        })
        .collect()
}

/// The connector holds the air pump as output 1 on the hook `air` (format 2).
fn hold_air_on_a_hook(s: &mut Session, id: &str) {
    s.set_machine_value(id, "addon_add", "air", 2).unwrap();
    let config = json!({
        "format": 2,
        "laser": {"dialect": "laser-grbl", "header": [], "air": {"output": {"output": 1, "default_flow_pct": 50}}},
        "outputs": [{"output": 1, "kind": "analog", "target": {"hook": {"id": "air", "safe": 0}}}]
    });
    s.connector_config_take(id, &held(&config), true, CONNECTOR, 20);
    s.machine_config_formats(id, "[1,2]");
    s.set_send_machine("idle", "");
    s.set_send_dialect_keys("laser-grbl");
    s.set_send_canonical("1");
}

/// S2-C9: while Send waits for Keep (the block of S1b-C19), Export is not blocked by the connector's
/// setup and writes the copy's dialect text; Send is disabled and hands out nothing.
#[test]
fn s2_c9_export_is_never_blocked_by_the_connector_while_send_waits_for_keep() {
    let (mut s, id) = page();
    hold_air_on_a_hook(&mut s, &id);
    let (export, sent) = texts(&mut s);
    assert_eq!(
        export.as_deref(),
        Some(
            "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\nG21\nG90\nG17\nM5\nM4 S0\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nM5\nG0 X0.000 Y0.000\n"
        )
    );
    assert_eq!(sent, None);
}

/// S2-C9: after Keep and Update, Export writes the dialect text with the hook's flow and Send
/// streams the canonical text of the same job (`M68 E1 Q50`); the export check names the hook output
/// as the only line, a warning, in the spec's words.
#[test]
fn s2_c9_export_and_send_carry_the_same_job_and_the_check_names_the_hook_output() {
    let (mut s, id) = page();
    hold_air_on_a_hook(&mut s, &id);
    assert!(s.machine_config_keep(&id, 21));
    assert!(s.pick_machine_profile(&id));
    let (export, sent) = texts(&mut s);
    assert_eq!(
        export.as_deref(),
        Some(
            "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\nG21\nG90\nG17\nM5\nM4 S0\nG4 P0\n(curvyo addon air 50)\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nM5\nG0 X0.000 Y0.000\n"
        )
    );
    assert_eq!(
        sent.as_deref(),
        Some(
            "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\nG21 G90 G17 G94\nM4 S0\nM68 E1 Q50\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nM5\nG0 X0 Y0\nM2\n"
        )
    );
    assert_eq!(
        checks(&s),
        vec![
            "warn Output 1 runs on a connector hook: a controller that is not a Curvyo connector ignores it"
                .to_owned()
        ]
    );
}
