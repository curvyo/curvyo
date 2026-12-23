//! Tester's acceptance tests of spec `cac8` slice 3 at the session: the database listing lists every
//! entry with its reason (criterion 17), a pick in the Machines tab is one step "Add machine" and
//! changes no page (18), a pick in the Add page group is one step "Add laser page" or "Add CNC page"
//! that one Undo removes entirely (18), nothing reported changes (20), refused picks change nothing
//! (17, 32), the format stays (34). Written from the specification, the UX notes section 10 and ADR
//! cac8 MS15 before the implementation's tests were read; the session's signatures were read only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    missing_docs
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use curvyo_document_core::CURRENT_FORMAT_VERSION;
use curvyo_editor_wasm::Session;
use serde_json::Value;

const NOW: i64 = 1_762_171_200_000;
const RANDOM: [u8; 16] = [0x5a; 16];

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-connector-core/machine-database/data/machines")
}

/// Every entry file name's stem: the ids the copy holds.
fn stems() -> BTreeSet<String> {
    fs::read_dir(data_dir())
        .unwrap()
        .flatten()
        .map(|e| {
            e.file_name()
                .to_string_lossy()
                .trim_end_matches(".toml")
                .to_owned()
        })
        .collect()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
}

/// The family key of the process (`curvyo.laser`, `curvyo.cnc`) from the families JSON.
fn family_of(s: &Session, process: &str) -> String {
    let fams = json(&s.database_families_json());
    fams.as_array()
        .unwrap()
        .iter()
        .find(|f| f["process"] == process)
        .and_then(|f| f["family"].as_str())
        .unwrap_or_else(|| panic!("a family for {process}"))
        .to_owned()
}

/// The rows of a family's listing.
fn rows(s: &Session, family: &str) -> Vec<Value> {
    json(&s.database_listing_json(family))["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn ids_in_machines(s: &Session) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(id)) = m.get("id") {
                    out.push(id.clone());
                }
                m.values().for_each(|x| walk(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&json(&s.machines_view_json()), &mut out);
    out
}

/// The number of pages in the document, from the session's pages JSON.
fn page_count(s: &Session) -> usize {
    match json(&s.pages_json()) {
        Value::Array(a) => a.len(),
        v => v["pages"].as_array().map_or(0, Vec::len),
    }
}

/// The history labels, both lists, as one text.
fn history_text(s: &mut Session) -> String {
    format!(
        "{}{}",
        s.history_items_json(false, 0, 20),
        s.history_items_json(true, 0, 20)
    )
}

fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} is listed"))
}

/// A reported travel and rate as the connector sends settings (the cac8 slice 1 shape).
const REPORTED: &str = r#"{"travel":[300.0,400.0]}"#;

// ---- Criterion 17: every entry listed, each with a reason ----

#[test]
fn c17_every_database_entry_is_listed_once_with_no_entry_left_out() {
    let s = Session::new(4_001);
    let laser = family_of(&s, "curvyo.laser");
    let cnc = family_of(&s, "curvyo.cnc");
    let mut listed: Vec<String> = rows(&s, &laser)
        .iter()
        .chain(rows(&s, &cnc).iter())
        .map(|r| r["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(listed.len(), 53, "53 rows: 22 laser and 31 CNC");
    listed.sort();
    let unique: BTreeSet<String> = listed.iter().cloned().collect();
    assert_eq!(unique.len(), 53, "no entry twice");
    assert_eq!(unique, stems(), "every file of the copy is a row");
}

#[test]
fn c17_the_listing_names_the_release_as_tag_and_seven_character_commit() {
    let s = Session::new(4_002);
    let laser = family_of(&s, "curvyo.laser");
    let v = json(&s.database_listing_json(&laser));
    let tag = v["release"]["tag"].as_str().unwrap();
    let commit = v["release"]["commit"].as_str().unwrap();
    assert!(tag == "main" || tag == "v1", "tag is main or v1, got {tag}");
    assert_eq!(commit.len(), 7, "seven characters of the commit");
    assert_eq!(
        commit, "71ac7d9",
        "the commit of the pin of 2026-12-22 (71ac7d9…)"
    );
}

#[test]
fn c17_states_and_their_lines_follow_the_ux_texts() {
    let s = Session::new(4_003);
    let laser = family_of(&s, "curvyo.laser");
    let cnc = family_of(&s, "curvyo.cnc");
    let all: Vec<Value> = rows(&s, &laser).into_iter().chain(rows(&s, &cnc)).collect();
    let count = |st: &str| all.iter().filter(|r| r["state"] == st).count();
    assert_eq!(count("pickable"), 29, "29 pickable (13 laser, 16 CNC)");
    assert_eq!(count("unsupported"), 5, "5 not supported yet");
    assert_eq!(count("placeholder"), 19, "19 known, not yet described");
    assert_eq!(count("unreadable"), 0, "none unreadable in the release");
    for r in &all {
        match r["state"].as_str().unwrap() {
            "placeholder" => assert_eq!(r["line2"], "Known, not yet described"),
            "unsupported" => {
                let line = r["line2"].as_str().unwrap();
                assert!(
                    line.starts_with("Not supported yet (") && line.ends_with(')'),
                    "{line}"
                );
            }
            _ => {}
        }
    }
}

#[test]
fn c17_a_pickable_row_reads_work_area_and_format_as_ux_10_3() {
    let s = Session::new(4_004);
    let laser = family_of(&s, "curvyo.laser");
    let cnc = family_of(&s, "curvyo.cnc");
    assert_eq!(
        row(&rows(&s, &laser), "atomstack-a5-pro")["line2"],
        "410 × 400 mm · GRBL"
    );
    assert_eq!(
        row(&rows(&s, &cnc), "sienci-altmill-2x4")["line2"],
        "1265 × 635 mm · grblHAL"
    );
}

#[test]
fn c17_an_unsupported_row_names_its_controller_key_as_the_entry_writes_it() {
    let s = Session::new(4_005);
    let cnc = family_of(&s, "curvyo.cnc");
    assert_eq!(
        row(&rows(&s, &cnc), "onefinity-elite-foreman")["line2"],
        "Not supported yet (redline)"
    );
    assert_eq!(
        row(&rows(&s, &cnc), "carbide3d-nomad-3")["line2"],
        "Not supported yet (carbide-motion)"
    );
}

#[test]
fn c17_the_order_is_pickable_then_not_supported_then_placeholders_each_a_to_z() {
    let s = Session::new(4_006);
    let cnc = family_of(&s, "curvyo.cnc");
    let rank = |st: &str| match st {
        "pickable" => 0,
        "unsupported" => 1,
        "placeholder" => 2,
        _ => 3,
    };
    let rs = rows(&s, &cnc);
    let mut last = (0, String::new());
    for r in &rs {
        let key = (
            rank(r["state"].as_str().unwrap()),
            r["name"].as_str().unwrap().to_lowercase(),
        );
        assert!(key >= last, "order broken at {:?}", r["name"]);
        last = key;
    }
}

// ---- Criterion 18: the Machines tab pick, one step, no page changes ----

#[test]
fn c18_a_pick_in_the_machines_tab_adds_a_machine_as_one_step_and_changes_no_page() {
    let mut s = Session::new(4_101);
    let pages = page_count(&s);
    let size = s.size_text();
    let steps = s.history_len();
    let id = s
        .add_machine_from_database("laser", "atomstack-a5-pro", "", RANDOM, NOW)
        .expect("a pickable entry is added");
    assert!(ids_in_machines(&s).contains(&id), "the machine is listed");
    assert_eq!(s.history_len(), steps + 1, "exactly one history step");
    assert!(
        history_text(&mut s).contains("Add machine"),
        "the step is Add machine"
    );
    assert_eq!(page_count(&s), pages, "no page added");
    assert_eq!(s.size_text(), size, "the active page is unchanged");
}

#[test]
fn c18_a_machines_tab_pick_is_undone_by_one_undo() {
    let mut s = Session::new(4_102);
    let id = s
        .add_machine_from_database("cnc", "sienci-altmill-2x4", "", RANDOM, NOW)
        .unwrap();
    let _ = s.undo();
    assert!(
        !ids_in_machines(&s).contains(&id),
        "one Undo removes the machine"
    );
}

#[test]
fn c18_a_pick_in_the_add_page_group_makes_machine_and_page_in_one_step_labelled_add_laser_page() {
    let mut s = Session::new(4_103);
    let pages = page_count(&s);
    let steps = s.history_len();
    let id = s
        .add_page_with_database_machine("curvyo.laser", "atomstack-a5-pro", "", RANDOM, NOW)
        .expect("the page is added with its machine");
    assert!(!id.is_empty(), "the page's id is returned");
    assert_eq!(page_count(&s), pages + 1, "one page added");
    assert_eq!(
        s.history_len(),
        steps + 1,
        "machine and page are one history step"
    );
    assert!(
        history_text(&mut s).contains("Add laser page"),
        "the step is the family's Add page"
    );
    assert!(
        s.size_text().contains("410"),
        "the page has the entry's work area"
    );
    let _ = s.undo();
    assert_eq!(page_count(&s), pages, "one Undo removes the page");
    assert!(
        ids_in_machines(&s).iter().all(|m| m != &id),
        "one Undo removes the machine too"
    );
}

#[test]
fn c18_a_cnc_pick_in_add_page_is_labelled_add_cnc_page_and_takes_the_work_area() {
    let mut s = Session::new(4_104);
    let pages = page_count(&s);
    let steps = s.history_len();
    s.add_page_with_database_machine("curvyo.cnc", "sienci-altmill-2x4", "", RANDOM, NOW)
        .expect("the CNC page is added");
    assert_eq!(page_count(&s), pages + 1);
    assert_eq!(s.history_len(), steps + 1);
    assert!(history_text(&mut s).contains("Add CNC page"));
    assert!(
        s.size_text().contains("1265"),
        "1265 mm work area on the page"
    );
}

#[test]
fn c18_nothing_is_sent_to_a_machine_by_a_pick() {
    // A pick does not connect; the session holds no connection after it. Checked as: the pick
    // leaves the machine list's connection state empty for the new machine.
    let mut s = Session::new(4_105);
    let id = s
        .add_machine_from_database("laser", "atomstack-a5-pro", "", RANDOM, NOW)
        .unwrap();
    let text = s.machines_view_json();
    assert!(text.contains(&id));
    assert!(
        !text.contains("\"connected\":true"),
        "no connection after a pick"
    );
}

// ---- Criterion 17 and 32 edges: refused picks change nothing ----

#[test]
fn c17_a_placeholder_cannot_be_picked_and_changes_nothing() {
    let mut s = Session::new(4_201);
    let steps = s.history_len();
    let machines = ids_in_machines(&s).len();
    assert!(
        s.add_machine_from_database("laser", "atomstack-a10-pro-v2", "", RANDOM, NOW)
            .is_err()
    );
    assert!(
        s.add_page_with_database_machine("curvyo.laser", "atomstack-a10-pro-v2", "", RANDOM, NOW)
            .is_err()
    );
    assert_eq!(s.history_len(), steps, "no step");
    assert_eq!(ids_in_machines(&s).len(), machines, "no machine");
}

#[test]
fn c17_an_unsupported_controller_entry_cannot_be_picked() {
    let mut s = Session::new(4_202);
    assert!(
        s.add_machine_from_database("cnc", "onefinity-elite-foreman", "", RANDOM, NOW)
            .is_err()
    );
    assert!(
        s.add_machine_from_database("cnc", "onefinity-woodworker", "", RANDOM, NOW)
            .is_err(),
        "buildbotics is not supported yet"
    );
}

#[test]
fn c17_an_unknown_entry_id_is_refused_and_changes_nothing() {
    let mut s = Session::new(4_203);
    let steps = s.history_len();
    assert!(
        s.add_machine_from_database("laser", "no-such-machine", "", RANDOM, NOW)
            .is_err()
    );
    assert_eq!(s.history_len(), steps);
}

#[test]
fn c17_a_pick_of_a_cnc_entry_in_the_laser_family_is_refused() {
    let mut s = Session::new(4_204);
    let steps = s.history_len();
    assert!(
        s.add_machine_from_database("laser", "sienci-altmill-2x4", "", RANDOM, NOW)
            .is_err()
    );
    assert_eq!(s.history_len(), steps);
}

// ---- Criterion 32: variants ----

#[test]
fn c32_a_variant_entry_is_picked_with_one_choice_per_axis() {
    let mut s = Session::new(4_301);
    let laser = family_of(&s, "curvyo.laser");
    let r = row(&rows(&s, &laser), "ortur-laser-master-3").clone();
    let axes = r["axes"].as_array().expect("the entry lists its axes");
    assert!(!axes.is_empty(), "variants are listed");
    let choice: Vec<String> = axes
        .iter()
        .map(|a| a["choices"][0]["id"].as_str().unwrap().to_owned())
        .collect();
    let id = s
        .add_machine_from_database(
            "laser",
            "ortur-laser-master-3",
            &choice.join(","),
            RANDOM,
            NOW,
        )
        .expect("the first choice of every axis picks");
    assert!(ids_in_machines(&s).contains(&id));
}

#[test]
fn c32_an_unknown_variant_choice_is_refused_and_changes_nothing() {
    let mut s = Session::new(4_302);
    let steps = s.history_len();
    assert!(
        s.add_machine_from_database(
            "laser",
            "ortur-laser-master-3",
            "no-such-choice",
            RANDOM,
            NOW
        )
        .is_err()
    );
    assert_eq!(s.history_len(), steps);
}

// ---- Criterion 20: a pick never changes a reported value ----

#[test]
fn c20_a_pick_leaves_the_reported_values_of_an_existing_machine_unchanged() {
    let mut s = Session::new(4_401);
    let existing = s
        .add_machine("generic-grbl-router", [7; 16], NOW)
        .expect("a built-in is added");
    s.set_machine_value(&existing, "width", "400", NOW).unwrap();
    s.set_machine_value(&existing, "height", "400", NOW)
        .unwrap();
    let before = s.machine_differences_json(&existing, REPORTED);
    let _ = s
        .add_machine_from_database("cnc", "sienci-altmill-2x4", "", RANDOM, NOW)
        .unwrap();
    let _ = s
        .add_page_with_database_machine("curvyo.cnc", "twotrees-ttc450", "", RANDOM, NOW)
        .unwrap();
    assert_eq!(
        s.machine_differences_json(&existing, REPORTED),
        before,
        "the reported values and their differences are the same after two picks"
    );
}

// ---- Criterion 34: the format stays; the golden listing holds every entry ----

#[test]
fn c34_the_project_format_version_is_unchanged_at_110() {
    assert_eq!(CURRENT_FORMAT_VERSION, 110, "format_version is frozen");
}

#[test]
fn c34_the_golden_listing_names_every_entry_and_its_states() {
    let golden =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/machine_db_listing.txt");
    let text = fs::read_to_string(&golden).expect("the golden listing exists");
    for id in stems() {
        assert!(text.contains(&id), "{id} is in the golden listing");
    }
    assert!(text.contains("Known, not yet described"));
    assert!(text.contains("Not supported yet"));
}

#[test]
fn c34_the_listing_of_the_copy_holds_no_secret_or_url_text() {
    let s = Session::new(4_501);
    let laser = family_of(&s, "curvyo.laser");
    let text = s.database_listing_json(&laser);
    assert!(!text.contains("https://"), "no URL in the listing");
}

// ---- Criterion 19: a picked machine, then connected: only the reported differences show ----

#[test]
fn c19_a_picked_machine_shows_only_what_the_controller_reports_differently() {
    let mut s = Session::new(4_601);
    let id = s
        .add_machine_from_database("cnc", "sienci-altmill-2x4", "", RANDOM, NOW)
        .unwrap();
    // The controller reports the entry's work area: no work-area row, the entry never overrides.
    let same = r#"{"travel":[1265.0,635.0]}"#.to_string();
    let rows_same = json(&s.machine_differences_json(&id, &same));
    assert_eq!(
        rows_same["rows"].as_array().map_or(0, Vec::len),
        0,
        "a controller that reports the entry's values shows no difference"
    );
    // The controller reports a smaller travel: one work-area row shows the controller's number.
    let other = r#"{"travel":[300.0,635.0]}"#.to_string();
    let rows_other = json(&s.machine_differences_json(&id, &other));
    assert_eq!(
        rows_other["rows"].as_array().map_or(0, Vec::len),
        1,
        "only the value the controller reports differently is a row"
    );
}
