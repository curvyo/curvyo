#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]
//! Acceptance tests of spec `3q0n` slice 1b at the session (S1b-C5, C6, C7, C10, C12 to C15) and
//! the safety rules S1 to S4 as the controller would see them: the rows a Write would send.
//! Written from the specification (playbook: tester); the session is driven only through its
//! public methods (the ones `WasmSession` forwards).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use curvyo_connector_core::virtual_grbl::GrblSettings;
use curvyo_editor_wasm::Session;
use serde_json::Value;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

/// What the assistant may ever write, and the highest cap of each (mill, laser).
const ALLOWED: [(&str, f64, f64); 13] = [
    ("$110", 6000.0, 12000.0),
    ("$111", 6000.0, 12000.0),
    ("$112", 2000.0, 12000.0),
    ("$120", 200.0, 1000.0),
    ("$121", 200.0, 1000.0),
    ("$122", 80.0, 1000.0),
    ("$11", 0.02, 0.02),
    ("$24", 100.0, 100.0),
    ("$25", 1000.0, 1000.0),
    ("$27", 5.0, 5.0),
    ("$13", 0.0, 0.0), // never allowed: sentinel with cap 0 (not in any proposal)
    ("$21", 0.0, 0.0),
    ("$22", 0.0, 0.0),
];

fn table_answer(lines: &[String]) -> String {
    let table = curvyo_connector_core::read_text(&lines.join("\n")).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    serde_json::json!({ "settings": settings, "table": table }).to_string()
}

fn grbl_with(sets: &[(u16, &str)]) -> GrblSettings {
    let mut g = GrblSettings::default();
    for (n, v) in sets {
        g.set(*n, v).unwrap();
    }
    g
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_401);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    (s, id)
}

fn laser() -> (Session, String) {
    let mut s = Session::new(98_402);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    (s, id)
}

fn view(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_setup_view_json(id, OWNER)).unwrap()
}

fn request(s: &Session, id: &str) -> BTreeMap<String, f64> {
    let v: Value = serde_json::from_str(&s.machine_setup_write_request(id)).unwrap();
    v["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| {
                    (
                        r["key"].as_str().unwrap().to_owned(),
                        r["value"].as_str().unwrap().parse().unwrap(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn marks(v: &Value) -> BTreeMap<String, String> {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_owned(),
                r["mark"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

const DEMO: &str = r#"{"kind":"mill_light","rigidity":"light","drive_x":"belt","drive_y":"belt","drive_z":"ball_screw","kinematics":"gantry"}"#;

#[test]
fn s1b_c15_the_demo_on_the_virtual_grbl_proposes_writes_and_reads_back() {
    let (mut s, id) = mill();
    let mut grbl = GrblSettings::default();
    assert!(s.machine_settings_take_read(&id, &table_answer(&grbl.listing()), 1));
    assert_eq!(
        s.machine_settings_changed(&id),
        0,
        "opening and reading changes nothing"
    );
    assert!(s.machine_setup_answer(&id, DEMO, 2));
    // Light mill, belt XY (500/20), ball-screw Z but not rigid (250/10), junction 0.005.
    // The virtual GRBL's defaults are 500 mm/min, 10 mm/s2, $11 0.010.
    let req = request(&s, &id);
    let want: BTreeMap<String, f64> = [
        ("$112", 250.0),
        ("$120", 20.0),
        ("$121", 20.0),
        ("$11", 0.005),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    assert_eq!(req, want);
    // S3 / S1b-C6: $120 and $121 are higher than the controller's 10: marked, not silent.
    let m = marks(&view(&s, &id));
    assert_eq!(m["$120"], "raise");
    assert_eq!(m["$121"], "raise");
    assert_eq!(m["$112"], "plain");
    assert_eq!(m["$11"], "plain");
    // The Settings tab has exactly those rows changed (C10).
    assert_eq!(s.machine_settings_changed(&id), 4);
    // Write on the virtual GRBL, read again: the values are there and nothing is left to do.
    let v: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    for r in v["rows"].as_array().unwrap() {
        let n: u16 = r["key"]
            .as_str()
            .unwrap()
            .trim_start_matches('$')
            .parse()
            .unwrap();
        grbl.set(n, r["value"].as_str().unwrap()).unwrap();
    }
    assert!(s.machine_settings_take_read(&id, &table_answer(&grbl.listing()), 3));
    assert_eq!(grbl.get(112), 250.0);
    assert_eq!(grbl.get(120), 20.0);
    assert_eq!(grbl.get(11), 0.005);
    assert_eq!(s.machine_settings_changed(&id), 0);
    assert!(request(&s, &id).is_empty());
    assert_eq!(s.machine_setup_write_request(&id), "{}");
}

#[test]
fn s1b_c03_skipping_every_question_changes_nothing_and_clears_earlier_assistant_rows() {
    let (mut s, id) = mill();
    let grbl = GrblSettings::default();
    s.machine_settings_take_read(&id, &table_answer(&grbl.listing()), 1);
    assert!(s.machine_setup_answer(&id, "{}", 2));
    assert_eq!(s.machine_settings_changed(&id), 0);
    assert_eq!(s.machine_setup_write_request(&id), "{}");
    assert!(s.machine_setup_answer(&id, DEMO, 3));
    assert!(s.machine_settings_changed(&id) > 0);
    // Clearing each answer (skipping again) leaves the Settings table as it was read.
    let clear = r#"{"kind":"","rigidity":"","drive_x":"","drive_y":"","drive_z":"","kinematics":"","limit_switches":""}"#;
    assert!(s.machine_setup_answer(&id, clear, 4));
    assert_eq!(s.machine_settings_changed(&id), 0);
    assert_eq!(s.machine_setup_write_request(&id), "{}");
    assert!(!view(&s, &id)["has_answers"].as_bool().unwrap());
}

#[test]
fn s1b_c03_i_do_not_know_on_every_question_gives_the_lowest_class() {
    let all = r#"{"kind":"unknown","rigidity":"unknown","drive_x":"unknown","drive_y":"unknown","drive_z":"unknown","kinematics":"unknown","limit_switches":"unknown"}"#;
    // a controller with fast values: lowering to the lowest class is plain.
    let fast = grbl_with(&[
        (110, "1500"),
        (111, "1500"),
        (112, "900"),
        (120, "60"),
        (121, "60"),
        (122, "30"),
    ]);
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &table_answer(&fast.listing()), 1);
    assert!(s.machine_setup_answer(&id, all, 2));
    let req = request(&s, &id);
    assert_eq!(req["$110"], 500.0);
    assert_eq!(req["$111"], 500.0);
    assert_eq!(req["$112"], 250.0);
    assert_eq!(req["$120"], 20.0);
    assert_eq!(req["$121"], 20.0);
    assert_eq!(req["$122"], 10.0);
    assert!(marks(&view(&s, &id)).values().all(|m| m == "plain"));
    let (mut l, lid) = laser();
    l.machine_settings_take_read(&lid, &table_answer(&fast.listing()), 1);
    assert!(l.machine_setup_answer(&lid, all, 2));
    let req = request(&l, &lid);
    assert_eq!(
        (req["$110"], req["$111"], req["$120"], req["$121"]),
        (2000.0, 2000.0, 100.0, 100.0)
    );
    assert!(
        !req.contains_key("$112") && !req.contains_key("$122"),
        "a laser has no Z row"
    );
}

/// A deterministic walk through answer combinations for a family.
fn combos(mill: bool) -> Vec<String> {
    let kinds: &[&str] = if mill {
        &["", "unknown", "mill_light", "mill_medium", "mill_heavy"]
    } else {
        &["", "unknown", "diode", "co2"]
    };
    let rigid = if mill {
        vec!["", "unknown", "light", "medium", "rigid"]
    } else {
        vec![""]
    };
    let drives = ["", "unknown", "belt", "lead_screw", "ball_screw", "rack"];
    let kin = ["", "unknown", "gantry", "corexy", "bed_x", "bed_y"];
    let lim = ["", "unknown", "yes", "no"];
    let mut out = Vec::new();
    let mut n = 0usize;
    for k in kinds {
        for r in &rigid {
            for dx in drives {
                for dz in drives {
                    for kn in kin {
                        for l in lim {
                            n += 1;
                            if !n.is_multiple_of(3) {
                                continue; // a third of the space: the core test is exhaustive
                            }
                            let mut m = serde_json::Map::new();
                            for (f, w) in [
                                ("kind", *k),
                                ("rigidity", *r),
                                ("drive_x", dx),
                                ("drive_y", dx),
                                ("drive_z", dz),
                                ("kinematics", kn),
                                ("limit_switches", l),
                            ] {
                                m.insert(f.to_owned(), w.into());
                            }
                            out.push(Value::Object(m).to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

#[test]
fn s1b_c05_c06_c07_s1_to_s4_the_rows_a_write_would_send_obey_the_rules() {
    // Controller tables: defaults, gentle, very low, above every cap, mixed.
    let tables: Vec<GrblSettings> = vec![
        GrblSettings::default(),
        grbl_with(&[
            (110, "1500"),
            (111, "1500"),
            (112, "1500"),
            (120, "60"),
            (121, "60"),
            (122, "30"),
        ]),
        grbl_with(&[
            (110, "50"),
            (111, "50"),
            (112, "50"),
            (120, "1"),
            (121, "1"),
            (122, "1"),
            (11, "0.001"),
        ]),
        grbl_with(&[
            (110, "20040"),
            (111, "20040"),
            (112, "20040"),
            (120, "2000"),
            (121, "1800"),
            (122, "200"),
            (11, "0.5"),
            (24, "500"),
            (25, "5000"),
            (27, "50"),
        ]),
        grbl_with(&[
            (110, "800"),
            (111, "9000"),
            (112, "100"),
            (120, "70"),
            (121, "5"),
            (122, "500"),
            (24, "7"),
            (25, "300"),
            (27, "3"),
        ]),
    ];
    for is_mill in [true, false] {
        let (mut s, id) = if is_mill { mill() } else { laser() };
        for (ti, grbl) in tables.iter().enumerate() {
            let read_listing = grbl.listing();
            assert!(s.machine_settings_take_read(&id, &table_answer(&read_listing), 1));
            for (ci, answers) in combos(is_mill).iter().enumerate() {
                assert!(s.machine_setup_answer(&id, answers, 2), "{answers}");
                let req = request(&s, &id);
                let v = view(&s, &id);
                let m = marks(&v);
                let ctx = format!("mill={is_mill} table={ti} combo={ci} {answers}");
                let homing_yes = answers.contains(r#""limit_switches":"yes""#);
                for (key, value) in &req {
                    // S4: only the allowed keys; never steps, travel, direction, homing on, laser mode.
                    let allowed = ALLOWED.iter().find(|a| a.0 == key && a.1 > 0.0);
                    let Some(&(_, mill_cap, laser_cap)) = allowed else {
                        panic!("{ctx}: row for {key}, never to be proposed");
                    };
                    assert!(
                        !matches!(key.as_str(), "$24" | "$25" | "$27") || homing_yes,
                        "{ctx}: homing without yes"
                    );
                    // S2/C4: never above the cap of the kind.
                    let cap = if is_mill { mill_cap } else { laser_cap };
                    assert!(*value <= cap + 1e-9, "{ctx}: {key}={value} above {cap}");
                    assert!(*value > 0.0, "{ctx}");
                    // $112/$122 never for a laser (no Z)
                    assert!(
                        is_mill || !matches!(key.as_str(), "$112" | "$122"),
                        "{ctx}: Z row on a laser"
                    );
                    // S3: a value higher than the controller has is marked a raise.
                    let n: u16 = key.trim_start_matches('$').parse().unwrap();
                    let base = grbl.get(n);
                    if *value > base + 0.0005 {
                        assert_eq!(
                            m.get(key).map(String::as_str),
                            Some("raise"),
                            "{ctx}: unmarked raise {key} {base}->{value}"
                        );
                    }
                    assert!((*value - base).abs() > 0.0005, "{ctx}: no-change row {key}");
                    // S2: a controller value above the cap is left alone, never written over.
                    assert!(
                        base <= cap + 0.0005,
                        "{ctx}: wrote over the maker's higher value {key} {base}"
                    );
                }
                // The Settings tab marks exactly the rows of the request (nothing else touched).
                assert_eq!(s.machine_settings_changed(&id) as usize, req.len(), "{ctx}");
                for (key, mark) in &m {
                    if mark == "your_value" {
                        assert!(!req.contains_key(key), "{ctx}: your value in the write");
                    }
                }
            }
        }
    }
}

#[test]
fn s1b_c05_a_value_the_maker_typed_above_the_cap_or_by_hand_is_kept() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &table_answer(&GrblSettings::default().listing()), 1);
    // typed above the mill's cap (2000) and a hand edit within it, then the assistant runs.
    assert_eq!(s.machine_settings_edit(&id, "$110", "9000"), "{}");
    assert_eq!(s.machine_settings_edit(&id, "$120", "5"), "{}");
    assert!(s.machine_setup_answer(&id, DEMO, 2));
    let req = request(&s, &id);
    assert!(
        !req.contains_key("$110"),
        "never proposes, steps to or writes above the cap"
    );
    let write: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    let rows: BTreeMap<String, String> = write["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_owned(),
                r["value"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        rows["$110"].parse::<f64>().unwrap(),
        9000.0,
        "the maker's own edit survives"
    );
    assert_eq!(
        rows["$120"].parse::<f64>().unwrap(),
        5.0,
        "a hand edit is not overwritten by a guess"
    );
    // And the other order: the assistant first, then the maker's edit wins.
    let (mut t, tid) = mill();
    t.machine_settings_take_read(&tid, &table_answer(&GrblSettings::default().listing()), 1);
    assert!(t.machine_setup_answer(&tid, DEMO, 2));
    assert_eq!(t.machine_settings_edit(&tid, "$121", "7"), "{}");
    assert!(t.machine_setup_answer(&tid, DEMO, 3));
    let write: Value = serde_json::from_str(&t.machine_settings_write_request(&tid)).unwrap();
    let r121 = write["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "$121");
    assert_eq!(
        r121.map(|r| r["value"].as_str().unwrap().parse::<f64>().unwrap()),
        Some(7.0)
    );
}

#[test]
fn s1b_c07_s4_homing_rows_only_on_yes_and_never_21_or_22() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &table_answer(&GrblSettings::default().listing()), 1);
    let base = r#""kind":"mill_light","drive_x":"belt","drive_y":"belt","drive_z":"lead_screw""#;
    for (lim, rows) in [("yes", true), ("no", false), ("unknown", false)] {
        assert!(s.machine_setup_answer(
            &id,
            &format!("{{{base},\"limit_switches\":\"{lim}\"}}"),
            2
        ));
        let keys: BTreeSet<String> = request(&s, &id).into_keys().collect();
        let homing = ["$24", "$25", "$27"].iter().any(|k| keys.contains(*k));
        assert_eq!(homing, rows, "limit switches {lim}: {keys:?}");
        assert!(!keys.contains("$21") && !keys.contains("$22") && !keys.contains("$23"));
    }
    // switching the answer back off removes the homing rows again
    assert!(s.machine_setup_answer(&id, r#"{"limit_switches":""}"#, 3));
    assert!(
        request(&s, &id)
            .keys()
            .all(|k| !["$24", "$25", "$27"].contains(&k.as_str()))
    );
}

#[test]
fn s1b_c01_unknown_fields_and_words_are_refused_and_change_nothing() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &table_answer(&GrblSettings::default().listing()), 1);
    assert!(s.machine_setup_answer(&id, DEMO, 2));
    let before = request(&s, &id);
    for bad in [
        r#"{"steps_per_mm":"80"}"#,
        r#"{"drive_x":"magic"}"#,
        r#"{"kinematics":"delta"}"#,
        r#"{"limit_switches":"maybe"}"#,
        "not json",
        r#"{"drive_x":"belt","drive_y":"magic"}"#,
    ] {
        assert!(!s.machine_setup_answer(&id, bad, 3), "{bad}");
        assert_eq!(request(&s, &id), before, "{bad}");
    }
    assert!(!s.machine_setup_answer("no-such-profile", DEMO, 3));
}

#[test]
fn s1b_c14_a_member_has_no_set_up_tab() {
    let (s, id) = mill();
    let v: Value = serde_json::from_str(&s.machine_setup_view_json(&id, MEMBER)).unwrap();
    assert_eq!(v["available"], false);
    assert!(v.get("rows").is_none());
    let v = view(&s, &id);
    assert_eq!(v["available"], true);
    let none: Value =
        serde_json::from_str(&s.machine_setup_view_json("no-such-profile", OWNER)).unwrap();
    assert_eq!(none["available"], false);
}

fn zip_formats(bytes: &[u8]) -> (BTreeMap<String, Option<String>>, bool) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    let mut leaked = false;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        let name = String::from_utf8_lossy(f.name_raw()).into_owned();
        let Ok(text) = String::from_utf8(buf) else {
            continue;
        };
        leaked |= text.contains("\"drive_x\"") || text.contains("\"limit_switches\"");
        let fv = text
            .find("\"format_version\"")
            .map(|p| text[p..].chars().take(40).collect::<String>());
        out.insert(name, fv);
    }
    (out, leaked)
}

#[test]
fn s1b_c13_answers_go_to_the_record_only_and_the_project_format_is_untouched() {
    for is_mill in [true, false] {
        let (mut s, id) = if is_mill { mill() } else { laser() };
        let _ = s.take_machine_writes_json();
        let (before, _) = zip_formats(&s.pack("0.1.0").unwrap());
        assert!(s.machine_setup_answer(&id, DEMO, 5));
        // one library write of the record, in the new record format, with the answers
        let writes: Value = serde_json::from_str(&s.take_machine_writes_json()).unwrap();
        let text = writes.to_string();
        assert!(text.contains("drive_x") && text.contains("belt"), "{text}");
        // the project file: same entries, same format_version lines, no answers in any entry
        let (after, leaked) = zip_formats(&s.pack("0.1.0").unwrap());
        assert!(!leaked, "answers leaked into the project");
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            before, after,
            "format_version lines of the project unchanged"
        );
        // re-answering the same thing writes nothing new (no history step, no churn)
        assert!(s.machine_setup_answer(&id, DEMO, 6));
        assert!(
            !s.take_machine_writes_json().contains("drive_x"),
            "same answers, same record"
        );
        // the record round-trips through the user's library into a new session
        let name = format!("{id}.json");
        let rec = writes
            .as_array()
            .unwrap()
            .iter()
            .find_map(|w| w["text"].as_str().filter(|t| t.contains("drive_x")))
            .map_or_else(|| panic!("no record text in {writes}"), str::to_owned);
        let mut t = Session::new(98_410);
        if !is_mill {
            t.add_page_of_kind("curvyo.laser", None).unwrap();
        }
        let lib = serde_json::json!([{ "name": name, "text": rec }]).to_string();
        t.load_machine_profiles_json(&lib);
        let seen = view(&t, &id);
        assert_eq!(seen["has_answers"], true, "{is_mill}");
        assert_eq!(seen["answers"]["drive_x"], "belt");
        assert_eq!(seen["answers"]["drive_z"], "ball_screw");
        assert_eq!(seen["mill"], is_mill);
    }
}
