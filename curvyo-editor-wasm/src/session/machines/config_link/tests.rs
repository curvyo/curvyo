//! Tests of the config link (`specs/bkdk-canonical-machine-interface` S1b-C13 to S1b-C19, S1b-C23,
//! S1b-C27).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::super::Session;

pub(super) const CONNECTOR: &str = "workshop-pi";

pub(super) fn cnc() -> (Session, String) {
    let mut s = Session::new(98_101);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    assert!(s.pick_cnc_profile(&id));
    (s, id)
}

pub(super) fn laser() -> (Session, String) {
    let mut s = Session::new(98_102);
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    (s, id)
}

fn header_of(s: &Session, id: &str) -> Vec<String> {
    s.manufacturing
        .cnc
        .find(id)
        .unwrap()
        .values
        .program
        .header
        .clone()
}

fn laser_header_of(s: &Session, id: &str) -> Vec<String> {
    s.manufacturing
        .machine
        .profiles
        .find(id)
        .unwrap()
        .values
        .program
        .header
        .clone()
}

/// The config of the machine's copy with its `spindle` header set to `header`.
pub(super) fn spindle_config(s: &Session, id: &str, header: &[&str]) -> Value {
    let subject = s.config_subject(id).unwrap();
    let mut config = serde_json::to_value(subject.values.config()).unwrap();
    config["spindle"]["header"] = json!(header);
    config
}

pub(super) fn message(config: Option<&Value>, base: Option<&str>) -> String {
    json!({ "type": "MachineConfig", "config": config, "base": base }).to_string()
}

pub(super) fn take(s: &mut Session, id: &str, config: Option<&Value>, owner: bool) -> bool {
    s.connector_config_take(id, &message(config, Some("b1")), owner, CONNECTOR, 10)
}

pub(super) fn take_header(s: &mut Session, id: &str, header: &[&str], owner: bool) -> bool {
    let config = spindle_config(s, id, header);
    take(s, id, Some(&config), owner)
}

pub(super) fn view(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_config_view_json(id)).unwrap()
}

/// The connector stores `config` as `base`: the answer ends the write, the watcher's push says
/// what the connector holds.
pub(super) fn store(s: &mut Session, id: &str, config: &Value, base: &str, now: i64) {
    let held = message(Some(config), Some(base));
    let answer = rec(
        "stored",
        &json!({ "config": serde_json::from_str::<Value>(&held).unwrap() }),
    );
    s.machine_config_answer(id, &answer, now);
    s.connector_config_take(id, &held, true, CONNECTOR, now);
}

pub(super) fn rec(kind: &str, extra: &Value) -> String {
    let mut v = json!({ "kind": kind });
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    v.to_string()
}

/// S1b-C13: a connected owner whose copy equals the connector's section sees nothing happen: no
/// write, no offer, no block.
#[test]
fn s1b_c13_an_equal_copy_at_connect_changes_nothing() {
    let (mut s, id) = cnc();
    let config = spindle_config(&s, &id, &[]);
    assert!(!take(&mut s, &id, Some(&config), true));
    let v = view(&s, &id);
    assert_eq!(v["standing"], "moved");
    assert_eq!(v["setup"]["value"], "On workshop-pi");
    assert!(v.get("block").is_none() && v.get("locked").is_none());
    assert!(s.machines_view().follow.is_none());
}

/// S1b-C13: a push replaces the record's copy without asking; the page keeps its copy and the
/// offer "Update n pages" stands (Frage vg4t B); the same push again writes nothing more.
#[test]
fn s1b_c13_a_push_replaces_the_copy_and_the_pages_are_offered_the_update() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let pushed = spindle_config(&s, &id, &["G21", "G90"]);
    assert!(take(&mut s, &id, Some(&pushed), true));
    assert_eq!(header_of(&s, &id), ["G21", "G90"]);
    let follow = s.machines_view().follow.unwrap();
    assert_eq!(follow.pages, 1);
    let page = s.active_cnc().unwrap().id;
    assert!(s.page_differs(crate::session::machines::Family::Cnc, page, &id));
    // The same answer again, as the watcher's push after the command's own answer: no write, the
    // offer stays as it was.
    let writes = s.manufacturing.machine.pending_writes();
    assert!(!take(&mut s, &id, Some(&pushed), true));
    assert_eq!(s.manufacturing.machine.pending_writes(), writes);
    assert_eq!(s.machines_view().follow.unwrap().pages, 1);
    // Update brings the page in line, as R4's offer does.
    assert!(s.follow_machine());
    assert!(!s.page_differs(crate::session::machines::Family::Cnc, page, &id));
}

/// S1b-C19 (Frage 9xh5 C): a copy that differs at connect is left untouched and the owner sees
/// the differing rows; later pushes do not touch the copy while the block stands; Keep takes the
/// connector's rows.
#[test]
fn s1b_c19_a_differing_copy_at_connect_waits_for_keep() {
    let (mut s, id) = cnc();
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21\nG90", 2),
        Ok(None)
    );
    let theirs = spindle_config(&s, &id, &["G20"]);
    assert!(
        !take(&mut s, &id, Some(&theirs), true),
        "the copy is untouched"
    );
    assert_eq!(header_of(&s, &id), ["G21", "G90"]);
    let v = view(&s, &id);
    assert_eq!(v["locked"], "block");
    assert_eq!(
        v["block"]["sentence"],
        "workshop-pi holds another setup for Generic GRBL router copy."
    );
    let rows = v["block"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Header lines");
    assert_eq!(rows[0]["this"], "2 lines");
    assert_eq!(rows[0]["connector"], "1 line");
    // A later push changes the rows of the block and nothing else.
    let later = spindle_config(&s, &id, &["G20", "G21", "G22"]);
    assert!(!take(&mut s, &id, Some(&later), true));
    assert_eq!(header_of(&s, &id), ["G21", "G90"]);
    assert_eq!(view(&s, &id)["block"]["rows"][0]["connector"], "3 lines");
    // The rows are read-only while it stands.
    assert_eq!(
        s.set_machine_value(&id, "program_header", "X", 3),
        Err("workshop-pi holds another setup".to_owned())
    );
    assert_eq!(s.machine_config_outgoing_json(), "");
    assert!(s.machine_config_keep(&id, 4));
    assert_eq!(header_of(&s, &id), ["G20", "G21", "G22"]);
    let v = view(&s, &id);
    assert!(v.get("block").is_none() && v.get("locked").is_none());
}

/// S1b-C19: a member takes the connector's config silently.
#[test]
fn s1b_c19_a_member_takes_the_connectors_config_silently() {
    let (mut s, id) = cnc();
    let theirs = spindle_config(&s, &id, &["G20"]);
    assert!(take(&mut s, &id, Some(&theirs), false));
    assert_eq!(header_of(&s, &id), ["G20"]);
    assert!(view(&s, &id).get("block").is_none());
}

/// S1b-C14 and S1b-C27: an edit of a row on a moved machine writes no record and no History step;
/// it waits as a `SetMachineConfig` on the current `base`, the answer replaces the copy.
#[test]
fn s1b_c14_an_edit_goes_to_the_connector_and_is_no_history_step() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let steps = s.undo_len();
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 2),
        Ok(None)
    );
    assert_eq!(s.undo_len(), steps, "no History step");
    assert!(
        header_of(&s, &id).is_empty(),
        "the copy waits for the answer"
    );
    let out: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(out["profileId"], id);
    assert_eq!(out["base"], "b1");
    assert_eq!(out["config"]["spindle"]["header"], json!(["G21"]));
    assert!(s.machine_config_outgoing_json().is_empty(), "taken once");
    assert_eq!(view(&s, &id)["write"]["state"], "writing");
    store(&mut s, &id, &out["config"], "b2", 5);
    assert_eq!(header_of(&s, &id), ["G21"]);
    assert!(view(&s, &id).get("write").is_none());
    assert_eq!(s.undo_len(), steps);
}

/// S1b-C14: a refusal shows its cause and changes no copy; a stale `base` takes the current
/// values and says who was first.
#[test]
fn s1b_c14_a_refusal_and_a_changed_base_are_told() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let _ = s.machine_config_outgoing_json();
    let refusal = rec(
        "invalid",
        &json!({ "message": "spindle.change.safe_z_mm: 5 is above the Z travel (-60 to 0)" }),
    );
    s.machine_config_answer(&id, &refusal, 3);
    let v = view(&s, &id);
    assert_eq!(v["write"]["state"], "invalid");
    assert_eq!(
        v["write"]["text"],
        "spindle.change.safe_z_mm: 5 is above the Z travel (-60 to 0)"
    );
    assert_eq!(header_of(&s, &id), Vec::<String>::new());
    // Another owner stored a footer meanwhile: the answer is ConfigChanged and the current config.
    let _ = s.set_machine_value(&id, "program_header", "G21", 4);
    let _ = s.machine_config_outgoing_json();
    let mut current = spindle_config(&s, &id, &[]);
    current["spindle"]["footer"] = json!(["M30"]);
    let changed = rec(
        "changed",
        &json!({ "config": serde_json::from_str::<Value>(&message(Some(&current), Some("b9"))).unwrap() }),
    );
    s.machine_config_answer(&id, &changed, 6);
    assert!(s.connector_config_take(
        &id,
        &message(Some(&current), Some("b9")),
        true,
        CONNECTOR,
        6
    ));
    assert_eq!(view(&s, &id)["write"]["state"], "changed");
    assert_eq!(
        s.manufacturing.cnc.find(&id).unwrap().values.program.footer,
        ["M30"],
        "every other row takes the current values"
    );
    // A second commit goes on the new base.
    let _ = s.set_machine_value(&id, "program_header", "G21", 7);
    let out: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(out["base"], "b9");
    assert_eq!(out["config"]["spindle"]["footer"], json!(["M30"]));
}

/// S1b-C14: a connection lost before the answer.
#[test]
fn s1b_c14_a_lost_connection_leaves_the_copy_and_says_so() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let _ = s.machine_config_outgoing_json();
    s.machine_config_answer(&id, &rec("failed", &json!({})), 3);
    assert_eq!(view(&s, &id)["write"]["state"], "lost");
    assert_eq!(header_of(&s, &id), Vec::<String>::new());
}

/// S1b-C15: a member's rows are read-only and it has no Move.
#[test]
fn s1b_c15_a_member_has_no_write_and_no_move() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], false));
    assert_eq!(view(&s, &id)["locked"], "member");
    assert_eq!(
        s.set_machine_value(&id, "program_header", "X", 2),
        Err("This app is a member".to_owned())
    );
    assert_eq!(s.machine_config_outgoing_json(), "");
    let (mut s, id) = cnc();
    take(&mut s, &id, None, false);
    assert!(view(&s, &id)["setup"].get("move").is_none());
    assert!(s.machine_config_move(&id).is_err());
}

/// S1b-C16 and S1b-C17: out of reach, or never connected, the copy is edited as today and the
/// Setup row is absent; an edit is a History step.
#[test]
fn s1b_c16_out_of_reach_the_copy_edits_as_today() {
    let (mut s, id) = cnc();
    assert_eq!(s.machine_config_view_json(&id), "null");
    let steps = s.undo_len();
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 2),
        Ok(None)
    );
    assert_eq!(header_of(&s, &id), ["G21"]);
    assert_eq!(s.undo_len(), steps + 1);
    assert!(!take_header(&mut s, &id, &["G20"], true));
    s.connector_config_lost(&id, 0);
    assert_eq!(s.machine_config_view_json(&id), "null");
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G22", 3),
        Ok(None)
    );
    assert_eq!(header_of(&s, &id), ["G22"]);
}

/// S1b-C18: the connector holds no config: the row offers Move; Move adds the profile's section on
/// the current base and the values stay; an older connector greys it; a config of the other mode
/// counts as none.
#[test]
fn s1b_c18_move_adds_the_mode_section_and_keeps_the_other() {
    let (mut s, id) = cnc();
    assert!(!s.connector_config_take(&id, &message(None, None), true, CONNECTOR, 10));
    let v = view(&s, &id);
    assert_eq!(v["standing"], "offer");
    assert_eq!(v["setup"]["value"], "In this Curvyo");
    assert!(v["setup"]["move"]["greyed"].is_null());
    let plan: Value = serde_json::from_str(&s.machine_config_move(&id).unwrap()).unwrap();
    assert!(plan["base"].is_null(), "no file at all: base is null");
    assert_eq!(plan["config"]["format"], 1);
    assert_eq!(plan["config"]["spindle"]["dialect"], "mill-grbl");
    // The connector holds only a laser section: a mill is offered Move on the file's base and
    // the laser section stays.
    let (mut s, id) = cnc();
    let held = json!({ "format": 1, "laser": { "dialect": "laser-grbl", "header": ["L"] } });
    assert!(!s.connector_config_take(&id, &message(Some(&held), Some("b7")), true, CONNECTOR, 1));
    let plan: Value = serde_json::from_str(&s.machine_config_move(&id).unwrap()).unwrap();
    assert_eq!(plan["base"], "b7");
    assert_eq!(plan["config"]["laser"]["header"], json!(["L"]));
    assert_eq!(plan["config"]["spindle"]["dialect"], "mill-grbl");
    // The answer makes it moved; the values are the profile's.
    store(&mut s, &id, &plan["config"], "b8", 2);
    assert_eq!(view(&s, &id)["setup"]["value"], "On workshop-pi");
    assert!(
        s.machine_config_move(&id).is_err(),
        "no Move once the section is there"
    );
    // An older connector: Move is greyed.
    let (mut s, id) = cnc();
    s.connector_config_take(&id, "unsupported", true, CONNECTOR, 1);
    assert_eq!(
        view(&s, &id)["setup"]["move"]["greyed"],
        "Needs a newer connector"
    );
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 2),
        Ok(None)
    );
    assert_eq!(
        header_of(&s, &id),
        ["G21"],
        "an older connector holds none: the copy edits"
    );
}

/// S1b-C18: a laser is moved per mode too, and its rows go to the connector.
#[test]
fn s1b_c18_a_laser_moves_its_own_section() {
    let (mut s, id) = laser();
    take(&mut s, &id, None, true);
    let plan: Value = serde_json::from_str(&s.machine_config_move(&id).unwrap()).unwrap();
    assert_eq!(plan["config"]["laser"]["dialect"], "laser-grbl");
    assert!(plan["config"].get("spindle").is_none());
    store(&mut s, &id, &plan["config"], "b2", 2);
    assert_eq!(
        s.set_machine_value(&id, "program_footer", "M30", 3),
        Ok(None)
    );
    let out: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(out["config"]["laser"]["footer"], json!(["M30"]));
    assert_eq!(laser_header_of(&s, &id), Vec::<String>::new());
}

/// S1b-C23: a config this Curvyo cannot read (a newer format, a key it does not know) leaves the
/// copy and the rows read-only and greys Export; sending is the connector's.
#[test]
fn s1b_c23_a_config_this_curvyo_cannot_read_is_read_only_and_greys_export() {
    let (mut s, id) = cnc();
    let newer = json!({ "format": 3, "spindle": { "dialect": "mill-grbl" } });
    assert!(!take(&mut s, &id, Some(&newer), true));
    let v = view(&s, &id);
    assert_eq!(v["locked"], "newer");
    assert_eq!(v["state_line"], "Needs a newer Curvyo to edit");
    assert_eq!(v["export_cause"], "This machine needs a newer Curvyo");
    assert_eq!(
        v["setup"]["value"],
        "On workshop-pi · needs a newer Curvyo to edit"
    );
    assert_eq!(
        s.set_machine_value(&id, "program_header", "X", 2),
        Err("Needs a newer Curvyo to edit".to_owned())
    );
    assert_eq!(
        s.config_export_cause(&id),
        Some("This machine needs a newer Curvyo")
    );
    let (mut s, id) = cnc();
    let unknown = json!({ "format": 1, "spindle": { "dialect": "mill-future" } });
    assert!(!take(&mut s, &id, Some(&unknown), true));
    assert_eq!(
        view(&s, &id)["export_cause"],
        "This machine needs a newer Curvyo"
    );
    assert_eq!(
        header_of(&s, &id),
        Vec::<String>::new(),
        "the copy is untouched"
    );
}

/// S1b-C27: an edit made while the connector was out of reach is a History step; once the machine
/// is connected and moved, Ctrl+Z passes over it and undoes the step before it, and the row keeps
/// the connector's value.
#[test]
fn s1b_c27_an_undo_passes_over_the_rows_of_a_moved_machine() {
    let (mut s, id) = cnc();
    let z_before = s
        .manufacturing
        .cnc
        .find(&id)
        .unwrap()
        .values
        .z_travel
        .as_mm();
    let steps_before = s.undo_len();
    assert_eq!(s.set_machine_value(&id, "z_travel_mm", "80", 2), Ok(None));
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 3),
        Ok(None)
    );
    assert_eq!(
        s.undo_len(),
        steps_before + 2,
        "two edits, two History steps"
    );
    // Connected, and the connector holds the copy: moved.
    let config = spindle_config(&s, &id, &["G21"]);
    assert!(!take(&mut s, &id, Some(&config), true));
    assert!(s.config_links.links.contains_key(&id));
    let r = s.undo();
    assert!(r.notice.starts_with("Undid"), "{}", r.notice);
    assert_eq!(
        header_of(&s, &id),
        ["G21"],
        "the row keeps the connector's value"
    );
    assert_eq!(
        s.manufacturing
            .cnc
            .find(&id)
            .unwrap()
            .values
            .z_travel
            .as_mm(),
        z_before,
        "the step before it was undone"
    );
}

/// S1b-C27: a connected machine whose connector holds no section for its mode is not moved: an
/// undo of a row edit acts as today.
#[test]
fn s1b_c27_a_connected_machine_that_is_not_moved_undoes_its_rows() {
    let (mut s, id) = cnc();
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 2),
        Ok(None)
    );
    assert!(!take(&mut s, &id, None, true));
    assert!(!s.config_moved(&id));
    let r = s.undo();
    assert!(r.notice.starts_with("Undid"), "{}", r.notice);
    assert_eq!(header_of(&s, &id), Vec::<String>::new());
}

/// S1b-C14: a second edit while a write is in flight is built on the copy and `base` the stored
/// one leaves, not on the old ones.
#[test]
fn s1b_c14_a_second_edit_waits_for_the_first_write() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    assert_eq!(
        s.set_machine_value(&id, "program_header", "G21", 2),
        Ok(None)
    );
    let first: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(
        s.set_machine_value(&id, "program_footer", "M30", 3),
        Ok(None)
    );
    assert_eq!(
        s.machine_config_outgoing_json(),
        "",
        "waits behind the first"
    );
    // The answer alone changes nothing yet: the copy and the base come with the push.
    let held = message(Some(&first["config"]), Some("b2"));
    let answer = rec(
        "stored",
        &json!({ "config": serde_json::from_str::<Value>(&held).unwrap() }),
    );
    s.machine_config_answer(&id, &answer, 4);
    assert_eq!(s.machine_config_outgoing_json(), "");
    assert!(s.connector_config_take(&id, &held, true, CONNECTOR, 5));
    let second: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(second["base"], "b2");
    assert_eq!(second["config"]["spindle"]["header"], json!(["G21"]));
    assert_eq!(second["config"]["spindle"]["footer"], json!(["M30"]));
}

/// A refused first write drops the edit that waited behind it.
#[test]
fn s1b_c14_a_refused_write_drops_the_waiting_edit() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let _ = s.machine_config_outgoing_json();
    let _ = s.set_machine_value(&id, "program_footer", "M30", 3);
    s.machine_config_answer(&id, &rec("invalid", &json!({ "message": "no" })), 4);
    assert_eq!(s.machine_config_outgoing_json(), "");
    assert_eq!(view(&s, &id)["write"]["state"], "invalid");
}

/// S1b-C14: a connection that drops while a write is on its way keeps the failure, and a late
/// answer changes nothing (the write is lost, not forgotten).
#[test]
fn s1b_c14_a_connection_that_drops_during_a_write_keeps_its_failure() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let _ = s.machine_config_outgoing_json();
    s.connector_config_lost(&id, 0);
    assert_eq!(s.machine_config_view_json(&id), "null");
    let write: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(write["state"], "lost");
    assert_eq!(write["key"], "program_header");
    s.machine_config_answer(&id, &rec("stored", &json!({})), 3);
    let write: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(write["state"], "lost", "a late answer is ignored");
}

/// UX 2.1: the rows of a machine whose edit the session would refuse say why, as a text field with
/// a description, and the Program group is not editable.
#[test]
fn s1b_c13_locked_rows_carry_the_cause_as_their_description() {
    let (mut s, id) = cnc();
    assert_eq!(s.config_lock(&id), None);
    let config = spindle_config(&s, &id, &["(theirs)"]);
    assert!(!take(&mut s, &id, Some(&config), true));
    let lock = s.config_lock(&id).unwrap();
    assert_eq!(lock, "workshop-pi holds another setup");
    let rows = s.machines_view_json();
    let rows: Value = serde_json::from_str(&rows).unwrap();
    let text = rows.to_string();
    assert!(text.contains(&lock), "{text}");
    // a member
    let (mut s, id) = cnc();
    let theirs = spindle_config(&s, &id, &["(theirs)"]);
    take(&mut s, &id, Some(&theirs), false);
    assert_eq!(s.config_lock(&id).as_deref(), Some("This app is a member"));
    // the connector's config is of a newer format
    let (mut s, id) = cnc();
    take(&mut s, &id, Some(&json!({ "format": 9 })), true);
    assert_eq!(
        s.config_lock(&id).as_deref(),
        Some("Needs a newer Curvyo to edit")
    );
}

/// Architect should 7: a push that adds the mode's section to a connection that saw none is held
/// as a first answer: the owner picks, the copy is not replaced silently.
#[test]
fn s1b_c19_a_push_that_adds_the_section_mid_connection_shows_the_block() {
    let (mut s, id) = cnc();
    assert!(!s.connector_config_take(&id, &message(None, None), true, CONNECTOR, 10));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let mine = header_of(&s, &id);
    let config = spindle_config(&s, &id, &["(another install moved)"]);
    assert!(!take(&mut s, &id, Some(&config), true));
    assert!(view(&s, &id)["block"].is_object(), "{}", view(&s, &id));
    assert_eq!(header_of(&s, &id), mine, "the copy is untouched");
}

/// Architect should 6: Send waits while a write of the config is in flight.
#[test]
fn s1b_c14_send_waits_while_a_write_is_in_flight() {
    let (mut s, id) = cnc();
    s.set_send_link("paired");
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2);
    assert_eq!(s.cnc_send_cause(), None);
    let _ = s.set_machine_value(&id, "program_header", "G21", 3);
    assert_eq!(s.cnc_send_cause(), Some("Saving the connector's setup"));
}
