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

/// S1b-C35 and C36 (Frage r4q1): a laser job that homes first is canonical 2 with `(curvyo home)`, one with
/// reference marks names them in its canonical lines; the connector's translation is the dialect
/// text Export writes, byte for byte, and its map is the dialect map.
#[test]
fn s1b_c35_a_laser_job_that_homes_or_has_marks_goes_canonical_and_reaches_the_export() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let max = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .values
        .max_power
        .get();

    assert!(s.set_start("home_then_origin"));
    let exported = s.export_job("/home/m/Coasters.curvyo").unwrap();
    let sent = s.send_job().unwrap();
    assert_eq!(
        sent.shape.dialect,
        Dialect::Rs274ngc,
        "homes first, still canonical"
    );
    let text = String::from_utf8(sent.bytes.clone()).unwrap();
    assert!(text.starts_with("(curvyo canonical 2 laser)\n"), "{text}");
    assert!(text.contains("\n(curvyo home)\nG21"), "{text}");
    let held = connector_takes(&sent, Some(config.clone()), Family::Grbl, u32::from(max));
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
    assert!(held.text.contains("$H\n"));
    s.send_job_failed(sent.token);

    // reference marks, on a page of its own: the same map as the dialect text gives
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    assert!(s.set_reference_marks(true));
    let dialect = s.send_job().unwrap();
    assert_eq!(dialect.shape.dialect, Dialect::Gcode, "not moved: as today");
    let dialect_marks = dialect.map.clone().and_then(|m| m.marks);
    assert!(dialect_marks.is_some());
    s.send_job_failed(dialect.token);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let exported = s.export_job("/home/m/Coasters.curvyo").unwrap();
    let sent = s.send_job().unwrap();
    assert_eq!(
        sent.shape.dialect,
        Dialect::Rs274ngc,
        "reference marks, canonical"
    );
    let held = connector_takes(&sent, Some(config), Family::Grbl, u32::from(max));
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
    assert_eq!(
        held.map.and_then(|m| m.marks),
        dialect_marks,
        "the same marks span"
    );
}

/// Architect 6: a marks job with air assist (`M8` before the first move) names the same marks
/// span in the connector's output as the dialect text does, so the span does not start a line
/// early or late when a block starts with an air line.
#[test]
fn s1b_c36_reference_marks_with_air_assist_name_the_same_span_as_the_dialect_text() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    assert!(s.set_machine_air_assist(true));
    assert!(s.set_reference_marks(true));
    let dialect = s.send_job().unwrap();
    let dialect_text = String::from_utf8(dialect.bytes.clone()).unwrap();
    assert!(dialect_text.contains("\nM8\n"), "{dialect_text}");
    let dialect_marks = dialect.map.clone().and_then(|m| m.marks).unwrap();
    s.send_job_failed(dialect.token);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let exported = s.export_job("/home/m/Coasters.curvyo").unwrap();
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    let max = config.laser.as_ref().map_or(1000, |_| {
        u32::from(
            s.manufacturing
                .machine
                .profiles
                .find(&id)
                .unwrap()
                .values
                .max_power
                .get(),
        )
    });
    let held = connector_takes(&sent, Some(config), Family::Grbl, max);
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
    assert_eq!(held.map.and_then(|m| m.marks), Some(dialect_marks));
}

/// S1b-C36: a connector that announced canonical versions without 2 greys Send for a job that needs it.
#[test]
fn s1b_c36_a_job_that_needs_canonical_2_greys_send_on_a_connector_that_lacks_it() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    assert!(s.set_start("home_then_origin"));
    s.set_send_canonical("1");
    assert_eq!(
        super::view(&s)["send"]["text"],
        "This machine needs a newer connector"
    );
    assert!(s.send_job().is_none());
    s.set_send_canonical("1,2");
    assert!(s.send_job().is_some());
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

/// Architect 6: a marks job on an analog air pump (`M67` before the first move, `M8` in its
/// first burn) names, through the connector, the span the dialect text names, flow lines included.
#[test]
fn s1b_c36_reference_marks_with_an_air_pump_name_the_same_span_as_the_dialect_text() {
    let (mut s, id) = super::addons_tests::pump_page_on(&["controller", "grblhal"]);
    assert!(s.set_machine_air_assist(true));
    assert!(s.set_reference_marks(true));
    let dialect = s.send_job().unwrap();
    let dialect_text = String::from_utf8(dialect.bytes.clone()).unwrap();
    assert!(dialect_text.contains("\nM67 "), "{dialect_text}");
    let dialect_marks = dialect.map.clone().and_then(|m| m.marks).unwrap();
    s.send_job_failed(dialect.token);
    let config = config_of(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let exported = s.export_job("/home/m/Coasters.curvyo").unwrap();
    let sent = s.send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    let max = u32::from(
        s.manufacturing
            .machine
            .profiles
            .find(&id)
            .unwrap()
            .values
            .max_power
            .get(),
    );
    let held = connector_takes(&sent, Some(config), Family::GrblHal, max);
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
    assert_eq!(held.map.and_then(|m| m.marks), Some(dialect_marks));
}
