//! Session tests of `specs/bkdk-canonical-machine-interface` S1b-C20 and S1b-C21 for a laser page:
//! a machine whose connector holds the laser section is sent canonical text, which the connector
//! translates to the bytes Export writes; a controller with no `S` maximum greys Send.

use curvyo_connector_core::Dialect;
use curvyo_connector_core::canonical::Family;
use serde_json::json;

use super::send_tests::paired_page;
use crate::session::Session;
use crate::session::connector_stand_in::connector_takes;

const CONNECTOR: &str = "workshop-pi";

fn profile_id(s: &Session) -> String {
    super::view(s)["send"]["profile_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn tell(s: &mut Session, id: &str, config: &serde_json::Value) {
    let message = json!({ "type": "MachineConfig", "config": config, "base": "b1" }).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 10);
}

fn config_of(s: &Session, id: &str) -> machine_formats_core::gcode::MachineConfig {
    let values = s
        .manufacturing
        .machine
        .profiles
        .find(id)
        .unwrap()
        .values
        .clone();
    curvyo_laser_core::config_from_profile(&values)
}

/// S1b-C20: the connector's translation of the canonical text a moved laser page sends is the
/// file Export writes, byte for byte (the profile's maximum power is the controller's `$30`).
#[test]
fn s1b_c20_a_moved_laser_page_sends_canonical_text_the_connector_translates_to_the_export() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let dialect = s.send_job().unwrap();
    assert_eq!(dialect.shape.dialect, Dialect::Gcode, "not moved: as today");
    s.send_job_failed(dialect.token);

    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let exported = s.export_job("/home/m/Coasters.curvyo").unwrap();
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    assert_eq!(sent.shape.mode_word(), Some("laser"));
    assert!(sent.bytes.starts_with(b"(curvyo canonical 1 laser)\n"));
    assert!(sent.tools.is_empty() && sent.plan.is_none());

    let max = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .values
        .max_power
        .get();
    let held = connector_takes(&sent, Some(config), Family::Grbl, u32::from(max));
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
}

/// S1b-C20: a connector that predates the config, or holds no laser section, is sent dialect text.
#[test]
fn s1b_c20_a_laser_machine_the_connector_holds_no_section_for_sends_dialect_text() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    s.connector_config_take(&id, "unsupported", true, CONNECTOR, 10);
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Gcode);
    s.send_job_failed(sent.token);
    let none = json!({ "type": "MachineConfig", "config": null, "base": null }).to_string();
    s.connector_config_take(&id, &none, true, CONNECTOR, 11);
    assert_eq!(s.send_job().unwrap().shape.dialect, Dialect::Gcode);
}

/// S1b-C21, task 4a: a controller that reported settings with no `S` maximum greys Send of a moved
/// laser machine in place, with the connector's words; a machine not moved needs no maximum.
#[test]
fn s1b_c21_a_controller_with_no_s_maximum_greys_send_of_a_moved_laser_machine() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    s.set_send_s_max("none");
    let plain = s
        .send_job()
        .expect("not moved: dialect text needs no maximum");
    s.send_job_failed(plain.token);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let send = super::view(&s)["send"].clone();
    assert_eq!(send["enabled"], false);
    assert_eq!(send["cause"], "format_not_spoken");
    assert_eq!(send["text"], "The controller reports no S maximum");
    assert!(s.send_job().is_none());
    s.set_send_s_max("");
    assert_eq!(super::view(&s)["send"]["enabled"], true);
    assert_eq!(s.send_job().unwrap().shape.dialect, Dialect::Rs274ngc);
}

/// S1b-C20 (Proposal), architect should 8: a laser job that homes first, or that has reference
/// marks, carries what the text cannot say, so it goes as the copy's dialect text.
#[test]
fn s1b_c20_a_laser_job_that_homes_or_has_marks_goes_as_dialect_text() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let sent = s.send_job().unwrap();
    assert_eq!(
        sent.shape.dialect,
        Dialect::Rs274ngc,
        "canonical to begin with"
    );
    s.send_job_failed(sent.token);

    assert!(s.set_start("home_then_origin"));
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Gcode, "homes first");
    s.send_job_failed(sent.token);

    // reference marks, on a page of its own
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    assert!(s.set_reference_marks(true));
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Gcode, "reference marks");
    assert!(sent.map.is_some_and(|m| m.marks.is_some()));
}

/// Architect must 1 and 2, the architect's question on a differing copy, default A: a laser page is not sent the copy's text while the
/// connector's config has not been read, nor while the copy differs from the connector's setup.
#[test]
fn s1b_c20_a_laser_page_waits_for_the_config_and_for_a_copy_that_equals_it() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    s.set_send_dialect_keys("laser-grbl");
    let send = super::view(&s)["send"].clone();
    assert_eq!(send["enabled"], false);
    assert_eq!(send["text"], "Reading the connector's setup");
    assert!(s.send_job().is_none());

    let config = config_of(&s, &id);
    let mut other = serde_json::to_value(&config).unwrap();
    other["laser"]["header"] = json!(["(another setup)"]);
    tell(&mut s, &id, &other);
    let send = super::view(&s)["send"].clone();
    assert_eq!(send["enabled"], false);
    assert_eq!(send["text"], "Keep the connector's setup first");
    assert!(s.send_job().is_none());

    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    assert_eq!(super::view(&s)["send"]["enabled"], true);
    assert_eq!(s.send_job().unwrap().shape.dialect, Dialect::Rs274ngc);
}

/// Closing round 4 (h), ux-notes 2.1: the same order as a CNC page: waiting for the connector, the
/// S maximum, the key the controller lacks, then the page's copy.
#[test]
fn s1b_c21_the_send_causes_of_a_laser_page_come_in_one_order() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let config = config_of(&s, &id);
    let mut other = serde_json::to_value(&config).unwrap();
    other["laser"]["header"] = json!(["(another setup)"]);
    tell(&mut s, &id, &other);
    let text = |s: &Session| super::view(s)["send"]["text"].clone();
    assert_eq!(text(&s), "Keep the connector's setup first");
    s.set_send_dialect_keys("mill-grbl");
    let key = text(&s);
    assert_ne!(key, "Keep the connector's setup first", "the key first");
    s.set_send_s_max("none");
    assert_eq!(text(&s), "The controller reports no S maximum");
    // a write on its way comes before all of them: the copy equals the section here
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let _ = s.set_machine_value(&id, "program_header", "G21", 21);
    assert_eq!(text(&s), "Saving the connector's setup");
}

/// `specs/bkdk` ux-notes 2.1 "after the causes of 1.3": the connector's kind is said before
/// "Reading the connector's setup" on a laser page too.
#[test]
fn s1b_the_slice_1_causes_come_before_the_setup_causes_on_a_laser_page() {
    let (mut s, _) = paired_page();
    s.set_send_dialect_keys("laser-grbl");
    assert_eq!(
        super::view(&s)["send"]["text"],
        "Reading the connector's setup"
    );
    s.set_send_dialect_keys("mill-linuxcnc");
    assert_eq!(
        super::view(&s)["send"]["text"],
        "LinuxCNC takes spindle jobs only for now"
    );
}
