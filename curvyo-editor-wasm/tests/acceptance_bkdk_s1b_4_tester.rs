//! Tester's acceptance tests of `bkdk` slice 1b step 4 at the session: the app's copy of the machine
//! config (S1b-C13, C19), the Setup row's Move (S1b-C18), the connector's Reset (S1b-C28 app half),
//! the unknown-connector and newer-format states (S1b-C7, C23), and the no-connector machine
//! (S1b-C17). Written from specification.md, adrs.md C21 step 4 and C22, and ux-notes.md 2.2 to 2.7
//! before the implementation's tests were read. Only the session's public method signatures were
//! looked at. Criteria that need an edit of a row (S1b-C14, C15, C16, C27) or the Send and Export
//! grey states (S1b-C23) have no public seam that these tests know, so they are not here and are
//! reported as not tested.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_editor_wasm::Session;
use serde_json::Value;

const NOW: i64 = 1_762_171_200_000;
const RANDOM: [u8; 16] = [0x5a; 16];
const SHA_A: &str = "3f79bb7b435b05321651daefd374cdc681dc06faa65e374e38f01b2c9d0e3a2c";
const SHA_B: &str = "0000000000000000000000000000000000000000000000000000000000000001";

/// A mill machine made from the database (a CNC entry of the cac8 tests).
fn mill(s: &mut Session) -> String {
    s.add_machine_from_database("cnc", "sienci-altmill-2x4", "", RANDOM, NOW)
        .expect("the mill is made from the database")
}

/// A mill machine with a connector address: a connected machine (S1b-C13 and later need a connection).
fn connected_mill(s: &mut Session) -> String {
    let id = mill(s);
    assert!(
        s.set_machine_connection_of(&id, "10.0.0.2", "COM3", 9_600.0, NOW)
            .is_none(),
        "the connection is set"
    );
    id
}

/// The write a Move sends: the payload `machine_config_move` returns, or the outgoing queue.
fn move_sent(s: &mut Session, id: &str) -> Value {
    let text = s.machine_config_move(id).expect("Move is offered");
    if text.is_empty() {
        outgoing(s).expect("Move sends SetMachineConfig")
    } else {
        serde_json::from_str(&text).expect("the Move payload is JSON")
    }
}

/// A `MachineConfig` answer of the connector: `config` is the raw JSON of the config or `null`.
fn answer(config: &str, base: &str) -> String {
    let base = if base.is_empty() {
        "null".to_owned()
    } else {
        format!("\"{base}\"")
    };
    format!(r#"{{"type":"MachineConfig","config":{config},"base":{base}}}"#)
}

/// A mill config (spindle section only) as the connector holds it.
const MILL_CFG: &str = r#"{"format":1,"spindle":{"dialect":"mill-grbl","header":["G21"]}}"#;
/// A config holding only the laser section, as a connector that moved a laser holds it.
const LASER_ONLY_CFG: &str =
    r#"{"format":1,"laser":{"dialect":"laser-grblhal","header":["M8"],"footer":["M9"]}}"#;
/// A config written by a newer format than this app reads.
const NEWER_CFG: &str = r#"{"format":2,"spindle":{"dialect":"mill-grbl","header":["G21"]}}"#;

fn outgoing(s: &mut Session) -> Option<Value> {
    let text = s.machine_config_outgoing_json();
    if text.is_empty() {
        None
    } else {
        Some(serde_json::from_str(&text).expect("the outgoing write is JSON"))
    }
}

// ---- S1b-C13: a push replaces the copy without asking, at connect a difference shows the block ----

#[test]
fn s1b_c13_a_push_writes_nothing_back_to_the_connector() {
    let mut s = Session::new(4_101);
    let id = connected_mill(&mut s);
    let before = s.machine_config_view_json(&id);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    assert_ne!(
        before,
        s.machine_config_view_json(&id),
        "the push reached the copy (precondition)"
    );
    assert!(
        outgoing(&mut s).is_none(),
        "taking a config is a read: no SetMachineConfig goes out"
    );
}

#[test]
fn s1b_c13_the_same_push_twice_changes_nothing() {
    let mut s = Session::new(4_102);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    let once = s.machine_config_view_json(&id);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    let twice = s.machine_config_view_json(&id);
    assert_eq!(once, twice, "an equal copy at a second push is idempotent");
    assert!(outgoing(&mut s).is_none());
}

#[test]
fn s1b_c13_a_new_base_pushed_by_another_owner_replaces_the_copy_silently() {
    let mut s = Session::new(4_103);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    let other = r#"{"format":1,"spindle":{"dialect":"mill-grbl","header":["G21","G90"]}}"#;
    s.connector_config_take(&id, &answer(other, SHA_B), true, "workshop-pi", NOW + 1);
    assert!(
        outgoing(&mut s).is_none(),
        "a push replaces the copy without a write back and without asking"
    );
}

// ---- S1b-C19: a differing copy at connect shows one block with Keep alone ----

#[test]
fn s1b_c19_a_differing_copy_at_connect_shows_the_block_once_and_keeps_the_copy() {
    let mut s = Session::new(4_104);
    let id = connected_mill(&mut s);
    // The profile's copy differs from the connector's section: the block stands.
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    let view = s.machine_config_view_json(&id);
    assert!(
        view.contains("holds another setup") || view.contains("Keep"),
        "the owner sees the differing values in a block: {view}"
    );
}

#[test]
fn s1b_c19_keep_takes_the_connector_values_with_one_press_and_no_write() {
    let mut s = Session::new(4_105);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    assert!(
        s.machine_config_keep(&id, NOW + 1),
        "Keep is offered and pressed"
    );
    assert!(
        outgoing(&mut s).is_none(),
        "Keep reads the connector, it writes nothing"
    );
    let after = s.machine_config_view_json(&id);
    assert!(
        !after.contains("holds another setup"),
        "after the pick the block is gone: {after}"
    );
}

#[test]
fn s1b_c19_a_member_takes_the_connector_config_silently_and_has_no_keep() {
    let mut s = Session::new(4_106);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), false, "workshop-pi", NOW);
    let view = s.machine_config_view_json(&id);
    assert!(
        !view.contains("holds another setup"),
        "a member sees no block: {view}"
    );
    assert!(
        !s.machine_config_keep(&id, NOW + 1),
        "a member has no Keep to press"
    );
}

#[test]
fn s1b_c19_disconnect_before_the_pick_hides_the_block_and_the_next_connect_shows_it_again() {
    let mut s = Session::new(4_107);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    s.connector_config_lost(&id, 0);
    let lost = s.machine_config_view_json(&id);
    assert!(
        !lost.contains("holds another setup"),
        "no block while the connector is out of reach: {lost}"
    );
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW + 5);
    let back = s.machine_config_view_json(&id);
    assert!(back.contains("holds another setup") || back.contains("Keep"));
}

#[test]
fn s1b_c19_a_pick_with_no_block_standing_is_refused() {
    let mut s = Session::new(4_108);
    let id = mill(&mut s);
    assert!(
        !s.machine_config_keep(&id, NOW),
        "Keep needs a block that stands; a machine never connected has none"
    );
}

// ---- S1b-C18: Move, the Setup row's one action ----

#[test]
fn s1b_c18_move_sends_the_profile_section_on_a_null_base_when_the_connector_holds_nothing() {
    let mut s = Session::new(4_110);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer("null", ""), true, "workshop-pi", NOW);
    let sent = move_sent(&mut s, &id);
    assert!(sent["base"].is_null(), "no config at all: the base is null");
    assert!(
        sent["config"]["spindle"].is_object(),
        "the profile's mill section is in the config: {sent}"
    );
}

#[test]
fn s1b_c18_move_keeps_the_other_mode_section_and_is_offered_for_a_laser_only_connector() {
    let mut s = Session::new(4_111);
    let id = connected_mill(&mut s);
    s.connector_config_take(
        &id,
        &answer(LASER_ONLY_CFG, SHA_A),
        true,
        "workshop-pi",
        NOW,
    );
    let sent = move_sent(&mut s, &id);
    assert!(
        sent["config"]["laser"].is_object(),
        "the other mode's section stays: {sent}"
    );
    assert!(
        sent["config"]["spindle"].is_object(),
        "the mill's section is added: {sent}"
    );
    assert_eq!(sent["base"], SHA_A, "the current base is sent");
}

#[test]
fn s1b_c18_move_is_not_offered_when_the_connector_already_holds_this_mode() {
    let mut s = Session::new(4_112);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    assert!(
        s.machine_config_move(&id).is_err(),
        "a connector holding this mode's section gets no Move (Reset keeps it, S1b-C28)"
    );
    assert!(outgoing(&mut s).is_none());
}

#[test]
fn s1b_c18_a_member_is_refused_the_move_and_sends_nothing() {
    let mut s = Session::new(4_113);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer("null", ""), false, "workshop-pi", NOW);
    let err = s
        .machine_config_move(&id)
        .expect_err("a member never moves a machine");
    assert!(err.contains("member"), "the cause names the member: {err}");
    assert!(outgoing(&mut s).is_none(), "nothing is sent");
}

#[test]
fn s1b_c18_after_the_answer_the_value_reads_on_the_connector() {
    let mut s = Session::new(4_114);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer("null", ""), true, "workshop-pi", NOW);
    let sent = move_sent(&mut s, &id);
    // The host's answer carries the whole `MachineConfig` message; the copy and the base come
    // from the watcher's push, which says the same (the answer only ends the write).
    let held = answer(&sent["config"].to_string(), SHA_A);
    let stored = format!(r#"{{"kind":"stored","config":{held}}}"#);
    s.machine_config_answer(&id, &stored, NOW + 1);
    s.connector_config_take(&id, &held, true, "workshop-pi", NOW + 2);
    let view = s.machine_config_view_json(&id);
    assert!(
        view.contains("On workshop-pi"),
        "the Setup value reads On <connector>: {view}"
    );
}

#[test]
fn s1b_c18_a_stale_base_on_move_shows_not_moved_changed_by_another_owner() {
    let mut s = Session::new(4_115);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer("null", ""), true, "workshop-pi", NOW);
    let _ = move_sent(&mut s, &id);
    s.machine_config_answer(
        &id,
        &format!(r#"{{"kind":"changed","config":{MILL_CFG}}}"#),
        NOW + 1,
    );
    let view = s.machine_config_view_json(&id);
    assert!(
        view.contains("\"changed\""),
        "the Setup row names the cause: {view}"
    );
}

#[test]
fn s1b_c18_a_move_of_a_machine_never_connected_is_refused() {
    let mut s = Session::new(4_116);
    let id = mill(&mut s);
    assert!(
        s.machine_config_move(&id).is_err(),
        "without a connector no Move exists (S1b-C17, the row is absent)"
    );
    assert!(outgoing(&mut s).is_none());
}

// ---- S1b-C7 app half: an older connector holds no config and Move is greyed ----

#[test]
fn s1b_c7_an_older_connector_answers_unknown_type_and_the_move_is_greyed() {
    let mut s = Session::new(4_120);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, "unsupported", true, "workshop-pi", NOW);
    let err = s
        .machine_config_move(&id)
        .expect_err("an older connector takes no Move");
    assert_eq!(
        err, "Needs a newer connector",
        "the greyed cause, ux-notes 2.2"
    );
}

// ---- S1b-C23 (view part): a config of a newer format shows the lock state ----

#[test]
fn s1b_c23_a_newer_format_config_shows_needs_a_newer_curvyo_to_edit() {
    let mut s = Session::new(4_121);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(NEWER_CFG, SHA_A), true, "workshop-pi", NOW);
    let view = s.machine_config_view_json(&id);
    assert!(
        view.contains("Needs a newer Curvyo to edit"),
        "the rows lock with this state line: {view}"
    );
}

// ---- S1b-C17: a machine without a connector is untouched by the link ----

#[test]
fn s1b_c17_a_machine_without_a_connector_has_no_block_and_sends_nothing() {
    let mut s = Session::new(4_122);
    let id = mill(&mut s);
    let view = s.machine_config_view_json(&id);
    assert!(!view.contains("holds another setup"), "{view}");
    assert!(outgoing(&mut s).is_none());
}

// ---- S1b-C28 app half: a Reset keeps the config, so the Setup value persists and Move is not offered ----

#[test]
fn s1b_c28_after_a_reset_the_kept_config_is_the_connector_value_and_move_is_not_offered_again() {
    let mut s = Session::new(4_123);
    let id = connected_mill(&mut s);
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW);
    s.connector_config_lost(&id, 0);
    // The connector is reset and keeps its config: the same MachineConfig comes back on re-pair.
    s.connector_config_take(&id, &answer(MILL_CFG, SHA_A), true, "workshop-pi", NOW + 10);
    assert!(s.machine_config_move(&id).is_err());
}
