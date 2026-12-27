//! Tester for `specs/bkdk-canonical-machine-interface` slice 2b at the public session: S2b-C2
//! (the stored key follows Undo and Redo and is absent without a pick), S2b-C3 (the words in the
//! texts Export and Send write), S2b-C4 to S2b-C6 (the refusals name the operation). Written from
//! the criteria before the production code was read; each text is compared whole.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{
    Document, DocumentSize, NewOperation, NewOutputPage, NodeId, Point, RectBounds, Timestamp,
    unpack,
};
use curvyo_editor_wasm::Session;
use curvyo_laser_core::{MachineProfile, new_profile_id, record_file_name, write_record};
use serde_json::{Value, json};

const ADDR: &str = "127.0.0.1:9";
const CONNECTOR: &str = "workshop-pi";

/// Two cuts on a connector profile: Cut 1 is the rectangle at the top, Cut 2 the one below it.
fn page() -> (Session, String, [NodeId; 2]) {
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
    let mut ops = Vec::new();
    for (i, top) in [10.0, 40.0].into_iter().enumerate() {
        let rect = doc.create_rect(RectBounds::from_corners(
            Point::new(page.origin.x + 10.0, page.origin.y + top),
            Point::new(page.origin.x + 30.0, page.origin.y + top + 10.0),
        ));
        ops.push(
            doc.add_operation(
                mfg,
                &NewOperation {
                    kind: "cut",
                    name: &format!("Cut {}", i + 1),
                    settings: None,
                },
                i,
                &[vec![rect]],
            )
            .unwrap(),
        );
    }
    let mut s = Session::open(5, &curvyo_document_core::pack(&doc, "t").unwrap()).unwrap();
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
    for op in &ops {
        let _ = s.edit_operation_setting(*op, "main", "power", 50.0);
        let _ = s.edit_operation_setting(*op, "main", "speed", 600.0);
    }
    (s, id, [ops[0], ops[1]])
}

/// Output 2 is the hook `relay` (safe 0), output 3 is pin 3, output 4 an analog hook `dimmer`.
fn outputs() -> Value {
    json!([
        {"output": 2, "name": "Relay", "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}},
        {"output": 3, "name": "Light", "kind": "digital", "target": {"pin": {"number": 3}}},
        {"output": 4, "kind": "analog", "target": {"hook": {"id": "dimmer", "safe": 0}}}
    ])
}

fn hold(s: &mut Session, id: &str, dialect: &str, outputs: &Value) {
    if dialect == "laser-grblhal" {
        assert_eq!(s.set_machine_value(id, "output", "grblhal", 3), Ok(None));
        assert!(s.follow_machine());
    }
    let config = json!({
        "format": 2,
        "laser": {"dialect": dialect, "header": []},
        "outputs": outputs
    });
    let message = json!({"type": "MachineConfig", "config": config, "base": "b2"}).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 20);
    s.set_send_machine("idle", "");
    s.set_send_dialect_keys(dialect);
    s.set_send_canonical("1");
}

/// The connector announces both hooks as usable.
fn announce(s: &mut Session) {
    s.set_connector_addons(
        &json!([
            {"id": "relay", "kind": "switch", "flow": false, "usable": true},
            {"id": "dimmer", "kind": "air-pump", "flow": true, "usable": true}
        ])
        .to_string(),
    );
}

fn export(s: &mut Session) -> Option<String> {
    s.export_job("p.curvyo")
        .map(|e| String::from_utf8(e.bytes).unwrap())
}

/// Send's text; the send is finished at once, so the next one is possible.
fn send(s: &mut Session) -> Option<String> {
    let sent = s.send_job()?;
    s.send_job_done(sent.token, 1_000);
    Some(String::from_utf8(sent.bytes).unwrap())
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.output_group_json()).unwrap()
}

fn stored(s: &Session) -> Vec<Option<Value>> {
    let doc = unpack(9, &s.pack("t").unwrap()).unwrap();
    let mfg = doc
        .manufacturings()
        .into_iter()
        .find(|m| doc.operations(m.id).map_or(0, |o| o.len()) == 2)
        .unwrap();
    doc.operations(mfg.id)
        .unwrap()
        .into_iter()
        .map(|op| op.settings.and_then(|v| v.get("output").cloned()))
        .collect()
}

/// S2b-C3 on a hook: the moves of Cut 1 sit between the on and the off marker pair; Cut 2 has none.
/// Export carries the dialect words and the marker, Send the canonical words.
#[test]
fn s2b_c3_export_and_send_carry_the_hook_pair_around_cut_1_only() {
    let (mut s, id, [cut1, _]) = page();
    hold(&mut s, &id, "laser-grbl", &outputs());
    announce(&mut s);
    let plain_send = send(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["send"]));
    assert_eq!(s.set_operation_machine_output(cut1, 2), Ok(true));
    assert_eq!(
        send(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["send"])),
        "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\n(2 Cut 2)\nG21 G90 G17 G94\nM4 S0\nM64 P2\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nM65 P2\nG0 X10 Y260\nG1 X30 Y260\nG1 X30 Y250\nG1 X10 Y250\nG1 X10 Y260\nM5\nG0 X0 Y0\nM2\n"
    );
    assert_eq!(
        export(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["export"])),
        "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\n; 2 Cut 2\nG21\nG90\nG17\nM5\nM4 S0\nG4 P0\n(curvyo addon relay 100)\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nG4 P0\n(curvyo addon relay 0)\nG0 X10.000 Y260.000\nG1 X30.000 Y260.000\nG1 X30.000 Y250.000\nG1 X10.000 Y250.000\nG1 X10.000 Y260.000\nM5\nG0 X0.000 Y0.000\n"
    );
    // taking the output back gives the bytes of before, whole
    assert_eq!(s.set_operation_machine_output(cut1, 0), Ok(true));
    assert_eq!(send(&mut s).unwrap(), plain_send);
    assert_eq!(stored(&s), [None, None], "None removes the key");
}

/// S2b-C3: two operations in a row with the same output and value carry the words once around both.
#[test]
fn s2b_c3_the_same_output_on_two_operations_in_a_row_is_switched_once() {
    let (mut s, id, [cut1, cut2]) = page();
    hold(&mut s, &id, "laser-grbl", &outputs());
    announce(&mut s);
    assert_eq!(s.set_operation_machine_output(cut1, 2), Ok(true));
    assert_eq!(s.set_operation_machine_output(cut2, 2), Ok(true));
    assert_eq!(
        send(&mut s).unwrap(),
        "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\n(2 Cut 2)\nG21 G90 G17 G94\nM4 S0\nM64 P2\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nG0 X10 Y260\nG1 X30 Y260\nG1 X30 Y250\nG1 X10 Y250\nG1 X10 Y260\nM65 P2\nM5\nG0 X0 Y0\nM2\n"
    );
}

/// S2b-C3 on grblHAL: a pin is written as its word, the analog hook as `M68` with its level.
#[test]
fn s2b_c3_a_pin_on_grblhal_and_an_analog_hook() {
    let (mut s, id, [cut1, cut2]) = page();
    hold(&mut s, &id, "laser-grblhal", &outputs());
    announce(&mut s);
    assert_eq!(s.set_operation_machine_output(cut1, 3), Ok(true));
    assert_eq!(s.set_operation_machine_output(cut2, 4), Ok(true));
    assert_eq!(s.set_operation_machine_output_level(cut2, "40"), Ok(true));
    let sent = send(&mut s).unwrap();
    assert_eq!(
        sent,
        "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\n(2 Cut 2)\nG21 G90 G17 G94\nM4 S0\nM62 P3\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nM63 P3\nM68 E4 Q40\nG0 X10 Y260\nG1 X30 Y260\nG1 X30 Y250\nG1 X10 Y250\nG1 X10 Y260\nM68 E4 Q0\nM5\nG0 X0 Y0\nM2\n"
    );
    assert_eq!(
        stored(&s),
        [Some(json!({"n": 3})), Some(json!({"n": 4, "pct": 40}))],
        "a digital output has no pct, an analog one has"
    );
    assert_eq!(
        s.set_operation_machine_output_level(cut2, "101"),
        Err("0 to 100".to_owned())
    );
}

/// S2b-C4: a pin on a dialect without pin words is refused at Send and Export with the operation
/// and the dialect key named; no text is handed out.
#[test]
fn s2b_c4_a_pin_on_laser_grbl_is_refused_with_operation_and_key() {
    let (mut s, id, [cut1, _]) = page();
    hold(&mut s, &id, "laser-grbl", &outputs());
    assert_eq!(s.set_operation_machine_output(cut1, 3), Ok(true));
    assert_eq!(send(&mut s), None);
    assert_eq!(export(&mut s), None);
    assert_eq!(
        view(&s)["send"]["text"],
        "Operation Cut 1: output 3 is a pin and laser-grbl writes no M62"
    );
}

/// S2b-C5: an output the machine lacks is refused by name, nothing is dropped from the project.
#[test]
fn s2b_c5_an_output_the_machine_lacks_is_refused_and_kept_in_the_project() {
    let (mut s, id, [cut1, _]) = page();
    hold(&mut s, &id, "laser-grbl", &outputs());
    assert_eq!(s.set_operation_machine_output(cut1, 2), Ok(true));
    hold(
        &mut s,
        &id,
        "laser-grbl",
        &json!([{"output": 4, "kind": "analog", "target": {"hook": {"id": "dimmer", "safe": 0}}}]),
    );
    assert_eq!(send(&mut s), None);
    assert_eq!(export(&mut s), None);
    assert_eq!(
        view(&s)["send"]["text"],
        "Operation Cut 1 switches output 2, which this machine does not have"
    );
    assert_eq!(
        stored(&s),
        [Some(json!({"n": 2})), None],
        "nothing is dropped"
    );
    // an output the setup never held cannot be picked
    assert!(s.set_operation_machine_output(cut1, 9).is_err());
}

/// S2b-C6: a hook the connector says is unusable refuses Send (the operation named), not Export.
#[test]
fn s2b_c6_a_missing_hook_refuses_send_and_not_export() {
    let (mut s, id, [cut1, _]) = page();
    hold(&mut s, &id, "laser-grbl", &outputs());
    assert_eq!(s.set_operation_machine_output(cut1, 2), Ok(true));
    s.set_connector_addons(
        &json!([{"id": "relay", "kind": "switch", "flow": false, "usable": false, "cause": "missing"}])
            .to_string(),
    );
    assert_eq!(send(&mut s), None);
    assert_eq!(
        view(&s)["send"]["text"],
        "Operation Cut 1: output 2: add-on relay is not available (Hook missing)"
    );
    assert!(export(&mut s).is_some(), "Export is not blocked");
}

/// S2b-C2 / Q4 open item: Undo and Redo keep the stored key; each pick is one step; the file holds
/// the key only while it is picked. (There is no copy, paste or duplicate of one operation at
/// session level; see the report.)
#[test]
fn s2b_c2_undo_and_redo_carry_the_key() {
    let (mut s, id, [cut1, cut2]) = page();
    hold(&mut s, &id, "laser-grblhal", &outputs());
    assert_eq!(stored(&s), [None, None]);
    let steps = s.undo_len();
    assert_eq!(s.set_operation_machine_output(cut1, 2), Ok(true));
    assert_eq!(s.set_operation_machine_output(cut2, 4), Ok(true));
    assert_eq!(s.undo_len(), steps + 2, "one step per pick");
    assert_eq!(
        stored(&s),
        [Some(json!({"n": 2})), Some(json!({"n": 4, "pct": 100}))]
    );
    assert!(s.undo().changed);
    assert_eq!(stored(&s), [Some(json!({"n": 2})), None]);
    assert!(s.undo().changed);
    assert_eq!(stored(&s), [None, None]);
    assert!(s.redo().changed);
    assert!(s.redo().changed);
    assert_eq!(
        stored(&s),
        [Some(json!({"n": 2})), Some(json!({"n": 4, "pct": 100}))]
    );
}

/// S2b-C14: every Outputs row has the hand switch, a pin row too, with its timing class; the switch
/// is enabled with no job and in a hold, greyed "A job is running" while a job runs, and the pin's
/// value shows when the connector reported it.
#[test]
fn s2b_c14_a_pin_row_has_the_switch_and_it_follows_the_machine_state() {
    let (mut s, id, _) = page();
    hold(&mut s, &id, "laser-grblhal", &outputs());
    s.machine_config_formats(&id, "[1,2]");
    let addons =
        json!([{"id": "relay", "kind": "switch", "flow": false, "usable": true}]).to_string();
    let pins = r#"[{"output":3,"value":100}]"#;
    let rows = |state: &str| -> Vec<(u64, String, String, Value, Value)> {
        let v: Value =
            serde_json::from_str(&s.machine_outputs_json(&id, &addons, state, pins)).unwrap();
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["output"].as_u64().unwrap(),
                    r["control"].as_str().unwrap().to_owned(),
                    r["timing"].as_str().unwrap().to_owned(),
                    r["value"].clone(),
                    r["greyed"].clone(),
                )
            })
            .collect()
    };
    for state in ["Idle", "Paused"] {
        let got = rows(state);
        assert_eq!(
            got[..2],
            [
                (
                    2,
                    "switch".into(),
                    "Between moves".into(),
                    Value::Null,
                    Value::Null
                ),
                (
                    3,
                    "switch".into(),
                    "With the motion".into(),
                    json!(100),
                    Value::Null
                ),
            ],
            "{state}"
        );
    }
    let running = rows("Running");
    assert_eq!(running[0].4, json!("A job is running"));
    assert_eq!(running[1].4, json!("A job is running"));
    assert_eq!(running[1].3, json!(100), "the pin's value stays shown");
}

/// Config with the air pump driven as output `air`, default flow 50, plus the shared outputs and one
/// analog pin (output 5, pin 4).
fn air_outputs() -> Value {
    let mut o = outputs();
    o.as_array_mut().unwrap().push(
        json!({"output": 5, "name": "Pump", "kind": "analog", "target": {"pin": {"number": 4}}}),
    );
    o
}

fn hold_with_air(s: &mut Session, id: &str, dialect: &str, air_output: u32) {
    assert_eq!(s.set_machine_value(id, "addon_add", "air", 2), Ok(None));
    assert!(s.follow_machine());
    if dialect == "laser-grblhal" {
        assert_eq!(s.set_machine_value(id, "output", "grblhal", 3), Ok(None));
        assert!(s.follow_machine());
    }
    let config = json!({
        "format": 2,
        "laser": {"dialect": dialect, "header": [],
                  "air": {"output": {"output": air_output, "default_flow_pct": 50}}},
        "outputs": air_outputs()
    });
    let message = json!({"type": "MachineConfig", "config": config, "base": "b2"}).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 20);
    s.machine_config_formats(id, "[1,2]");
    let _ = s.machine_config_keep(id, 21);
    let _ = s.pick_machine_profile(id);
    s.set_send_link("paired");
    s.set_send_machine("idle", "");
    s.set_send_dialect_keys(dialect);
    s.set_send_canonical("1");
}

/// L7 (a) as a whole text: the air pump on the analog hook writes the operation's flow 60 and not
/// its default 50 around Cut 1, and Cut 2 (no flow of its own) the default 50. Send carries the
/// canonical `M68` words; Export carries the markers (qg91 criterion 40: no other add-on text, the
/// connector's `end` stops the pump). One flow word before each operation.
#[test]
fn l7_the_air_pump_on_an_analog_hook_writes_the_flow_whole() {
    let (mut s, id, [cut1, _]) = page();
    hold_with_air(&mut s, &id, "laser-grblhal", 4);
    announce(&mut s);
    assert_eq!(s.set_operation_air_flow(cut1, "60"), Ok(true));
    assert_eq!(
        send(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["send"])),
        "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\n(2 Cut 2)\nG21 G90 G17 G94\nM4 S0\nM68 E4 Q60\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nM68 E4 Q50\nG0 X10 Y260\nG1 X30 Y260\nG1 X30 Y250\nG1 X10 Y250\nG1 X10 Y260\nM5\nG0 X0 Y0\nM2\n"
    );
    assert_eq!(
        export(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["export"])),
        "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\n; 2 Cut 2\nG21\nG90\nG17\nM5\nM4 S0\nG4 P0\n(curvyo addon dimmer 60)\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nG4 P0\n(curvyo addon dimmer 50)\nG0 X10.000 Y260.000\nG1 X30.000 Y260.000\nG1 X30.000 Y250.000\nG1 X10.000 Y250.000\nG1 X10.000 Y260.000\nM5\nG0 X0.000 Y0.000\n"
    );
}

/// L7 (a) as a whole text: the air pump on an analog pin of a grblHAL machine. Export writes the
/// pin's own word `M67 E4` and ends the pump with `Q0` before the return move; Send names the
/// output (`E5`) and leaves the off word to the connector's pin rule.
#[test]
fn l7_the_air_pump_on_an_analog_pin_writes_the_flow_whole() {
    let (mut s, id, [cut1, _]) = page();
    hold_with_air(&mut s, &id, "laser-grblhal", 5);
    announce(&mut s);
    assert_eq!(s.set_operation_air_flow(cut1, "60"), Ok(true));
    assert_eq!(
        send(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["send"])),
        "(curvyo canonical 1 laser)\n(Curvyo job: Laser 1)\n(Machine: K40)\n(1 Cut 1)\n(2 Cut 2)\nG21 G90 G17 G94\nM4 S0\nM67 E5 Q60\nG0 X10 Y280\nG1 X10 Y290 F600 S500\nG1 X30 Y290\nG1 X30 Y280\nG1 X10 Y280\nM67 E5 Q50\nG0 X10 Y260\nG1 X30 Y260\nG1 X30 Y250\nG1 X10 Y250\nG1 X10 Y260\nM5\nG0 X0 Y0\nM2\n"
    );
    assert_eq!(
        export(&mut s).unwrap_or_else(|| panic!("{}", view(&s)["export"])),
        "; Curvyo job: Laser 1\n; Machine: K40\n; 1 Cut 1\n; 2 Cut 2\nG21\nG90\nG17\nM5\nM4 S0\nM67 E4 Q60\nG0 X10.000 Y280.000\nG1 X10.000 Y290.000 F600 S500\nG1 X30.000 Y290.000\nG1 X30.000 Y280.000\nG1 X10.000 Y280.000\nM67 E4 Q50\nG0 X10.000 Y260.000\nG1 X30.000 Y260.000\nG1 X30.000 Y250.000\nG1 X10.000 Y250.000\nG1 X10.000 Y260.000\nM5\nM67 E4 Q0\nG0 X0.000 Y0.000\n"
    );
}
