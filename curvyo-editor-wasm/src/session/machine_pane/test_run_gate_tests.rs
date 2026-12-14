//! `specs/3q0n` slice 4b at the session: an event takes the machine's state from its own context
//! whatever was synced before (S4b-C4, C5), a restore never trusts a read older than a lost link
//! and says "restored" only on the connector's answer, and the settings are read again after a
//! lost link before a run is built from them (S4b-C10).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::WriteOutcome;
use serde_json::{Value, json};

use super::test_run_tests::{
    LOST, OWNER, actions, answer, confirm_all, event, gentle, mill, mill_with, rows_of, view,
    written,
};

const BUSY: &str = r#"{"owner":true,"state":"Running","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const HOLD: &str =
    r#"{"owner":true,"state":"Idle","hold":true,"homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const ALARM: &str = r#"{"owner":true,"state":"Alarm","homed":true,"at":[-100.0,-100.0,-30.0]}"#;

fn run_in(s: &mut super::super::Session, id: &str, ctx: &str) -> Vec<Value> {
    actions(&event(s, id, &json!({"event": "run"}), ctx))
}

#[test]
fn s4b_c04_an_event_takes_the_machine_state_from_its_own_context_without_a_sync() {
    for ctx in [BUSY, HOLD, ALARM, LOST] {
        // Never synced, every line confirmed as the owner of an idle machine: the run press in a
        // busy, held, alarmed or lost context writes nothing.
        let (mut s, id) = mill();
        confirm_all(&mut s, &id);
        let out = run_in(&mut s, &id, ctx);
        assert!(out.iter().all(|a| a["do"] != "write"), "{ctx}: {out:?}");
        // The same press with the idle context afterwards runs.
        let (mut s, id) = mill();
        confirm_all(&mut s, &id);
        let _ = s.machine_test_run_sync(&id, OWNER);
        let out = run_in(&mut s, &id, ctx);
        assert!(
            out.iter().all(|a| a["do"] != "write"),
            "{ctx} after a sync: {out:?}"
        );
    }
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    assert_eq!(run_in(&mut s, &id, OWNER)[0]["do"], "write");
}

#[test]
fn s4b_c10_a_restore_writes_every_earlier_value_without_a_base_and_waits_for_the_answer() {
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    let go = run_in(&mut s, &id, OWNER);
    let lost: Value = serde_json::from_str(&s.machine_test_run_sync(&id, LOST)).unwrap();
    assert_eq!(actions(&lost), [json!({"do": "end", "ending": "lost"})]);
    let _ = s.machine_test_run_sync(&id, OWNER);
    let restore = actions(&event(&mut s, &id, &json!({"event": "restore"}), OWNER));
    assert_eq!(restore.len(), 1, "{restore:?}");
    let keys: Vec<String> = rows_of(&restore[0]).into_iter().map(|r| r.0).collect();
    let level: Vec<String> = rows_of(&go[0]).into_iter().map(|r| r.0).collect();
    assert_eq!(keys, level, "every row of the level goes back");
    assert!(
        restore[0]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.get("base").is_none()),
        "{restore:?}"
    );
    // A lost answer is no restore: Restore stays offered.
    let failed = json!({"event": "written", "answer": {"kind": "failed"}});
    let end = actions(&event(&mut s, &id, &failed, OWNER));
    assert_eq!(end, [json!({"do": "end", "ending": "restore_failed"})]);
    // The connector's answer (the controller already held them: Unchanged) confirms it.
    let restore = actions(&event(&mut s, &id, &json!({"event": "restore"}), OWNER));
    let a = written(&s, &id, &restore[0], &WriteOutcome::Unchanged);
    let end = actions(&event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": a}),
        OWNER,
    ));
    assert_eq!(end, [json!({"do": "end", "ending": "restored"})]);
}

#[test]
fn s4b_c10_a_restore_whose_every_row_is_locked_is_not_restored() {
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    let go = run_in(&mut s, &id, OWNER);
    let a = written(&s, &id, &go[0], &WriteOutcome::Written);
    let _ = event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": a}),
        OWNER,
    );
    // Every pattern row is locked at the connector now.
    let locks: Vec<&str> = vec!["$110", "$111", "$120", "$121"];
    assert!(s.machine_settings_take_read(&id, &answer(&gentle(), &locks), 30));
    let stop = actions(&event(&mut s, &id, &json!({"event": "stop"}), OWNER));
    assert!(stop.iter().all(|a| a["do"] != "write"), "{stop:?}");
    assert!(
        stop.contains(&json!({"do": "end", "ending": "restore_failed"})),
        "{stop:?}"
    );
}

#[test]
fn s4b_c10_after_a_lost_link_a_run_waits_for_a_fresh_read() {
    let (mut s, id) = mill_with(&[]);
    confirm_all(&mut s, &id);
    let _ = s.machine_test_run_sync(&id, OWNER);
    let _ = s.machine_test_run_sync(&id, LOST);
    let back: Value = serde_json::from_str(&s.machine_test_run_sync(&id, OWNER)).unwrap();
    assert_eq!(actions(&back), [json!({"do": "read"})]);
    assert!(
        run_in(&mut s, &id, OWNER).is_empty(),
        "a run from the old read"
    );
    assert_eq!(view(&s, &id)["run"]["enabled"], false);
    assert!(s.machine_settings_take_read(&id, &answer(&gentle(), &[]), 40));
    confirm_all(&mut s, &id);
    assert_eq!(run_in(&mut s, &id, OWNER)[0]["do"], "write");
}
