//! `specs/3q0n` S1-C3: a read of the Ortur's table fills the Settings tab in under 2 s of thread
//! CPU time (`CLAUDE.md` §5), from the app's answer to the view the panel draws.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_editor_wasm::Session;

#[test]
fn s1_c03_the_table_fills_the_tab_in_under_two_seconds_of_cpu_time() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/machine_settings_grbl.txt"
    ))
    .unwrap();
    let table = curvyo_connector_core::read_text(&text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let answer = serde_json::json!({ "settings": settings, "table": table }).to_string();
    let mut session = Session::new(98_302);
    session.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = session
        .duplicate_machine("generic-laser", [3; 16], 1)
        .unwrap();
    let (rows, took) = cpu_time_of(|| {
        assert!(session.machine_settings_take_read(&id, &answer, 5));
        session.machine_settings_view_json(&id, r#"{"owner":true,"state":"Idle"}"#)
    });
    assert!(rows.contains("\"$110\""));
    assert!(took < Duration::from_secs(2), "{took:?}");
}
