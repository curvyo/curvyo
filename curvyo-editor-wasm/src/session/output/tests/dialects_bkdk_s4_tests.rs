//! `specs/bkdk-canonical-machine-interface` slice 4 in a laser page: Export and Send agree per
//! dialect (S4-C5, S4-C6, S4-C10), the key causes of `ux-notes.md` 9.4, the pick's lines of 9.2 and
//! Max power of 9.3. The tables are from documentation, not firmware.

use serde_json::{Value, json};

use super::send_tests::paired_page;
use crate::session::Session;

/// The profile `paired_page` makes.
const PROFILE: &str = "03030303-0303-4303-8303-030303030303";
const GRBL_KEYS: &str = "mill-grbl,laser-grbl,laser-fluidnc";
const GRBLHAL_KEYS: &str = "mill-grbl,mill-grblhal,laser-grbl,laser-grblhal";
const SMOOTHIE_KEYS: &str = "mill-smoothie,laser-smoothie";
const OLD_SMOOTHIE_KEYS: &str = "mill-smoothie";

fn page_on(format: &str) -> (Session, String) {
    let (mut s, _) = paired_page();
    let id = PROFILE.to_owned();
    assert_eq!(s.set_machine_value(&id, "output", format, 3), Ok(None));
    // GRBL is the page's own format: nothing to follow.
    assert_eq!(s.follow_machine(), format != "grbl");
    (s, id)
}

fn connect(s: &mut Session, name: &str, keys: &str) {
    s.set_send_controller_name(name);
    s.set_send_dialect_keys(keys);
    // The connector holds no laser section: the page is sent dialect text, as before slice 4.
    let id = PROFILE.to_owned();
    s.connector_config_take(&id, "unsupported", true, "workshop-pi", 10);
}

fn send(s: &Session) -> Value {
    super::view(s)["send"].clone()
}

fn cause(s: &Session) -> Option<String> {
    let send = send(s);
    send["text"].as_str().map(str::to_owned)
}

fn pick_row(s: &Session, id: &str, format: &str) -> Value {
    let view = serde_json::to_value(s.machines_view()).unwrap();
    let row = view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["rows"].as_array().unwrap().clone())
        .find(|row| row["id"] == id)
        .unwrap();
    let output = row["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "output")
        .unwrap()
        .clone();
    output["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == format)
        .unwrap()
        .clone()
}

fn field(s: &Session, id: &str, key: &str) -> Value {
    let view = serde_json::to_value(s.machines_view()).unwrap();
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["rows"].as_array().unwrap().clone())
        .find(|row| row["id"] == id)
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == key)
        .unwrap()
        .clone()
}

/// S4-C10: Send is enabled exactly for `FluidNC` on a GRBL connector and Smoothie on a Smoothie one;
/// Marlin has no Send at all, only Export.
#[test]
fn s4_c10_send_is_enabled_for_fluidnc_on_grbl_and_smoothie_on_smoothie_only() {
    let (mut s, _) = page_on("fluidnc");
    connect(&mut s, "GRBL", GRBL_KEYS);
    assert_eq!(send(&s)["enabled"], true, "{:?}", send(&s));
    assert!(s.send_job().is_some());
    let (mut s, _) = page_on("smoothie");
    connect(&mut s, "Smoothieware", SMOOTHIE_KEYS);
    assert_eq!(send(&s)["enabled"], true);
    assert!(s.send_job().is_some());
    let (mut s, _) = page_on("marlin");
    connect(&mut s, "GRBL", GRBL_KEYS);
    assert!(send(&s).is_null(), "no Send button for Marlin");
    assert!(s.send_job().is_none());
    assert_eq!(super::view(&s)["export"]["enabled"], true, "Export stays");
    assert!(s.export_job("/home/m/Coasters.curvyo").is_some());
}

/// The real Smoothieware connector reports `gcode` and mode `spindle` (`ControllerInfo.mode`): a laser-smoothie page still sends.
#[test]
fn s4_c10_a_smoothie_connector_reporting_spindle_still_takes_the_laser_page() {
    let (mut s, _) = page_on("smoothie");
    connect(&mut s, "Smoothieware", SMOOTHIE_KEYS);
    s.set_send_controller("gcode", "spindle");
    assert_eq!(send(&s)["enabled"], true, "{:?}", send(&s));
    assert!(s.send_job().is_some());
    // a GRBL connector that reports spindle is still refused for a laser page
    let (mut g, _) = page_on("fluidnc");
    connect(&mut g, "GRBL", GRBL_KEYS);
    g.set_send_controller("gcode", "spindle");
    assert_eq!(send(&g)["enabled"], false);
}

/// ux-notes 9.4: the key cause per page output and connector.
#[test]
fn s4_c9_the_key_cause_matrix() {
    let drives_smoothie = Some("This connector drives a Smoothieware machine".to_owned());
    let newer = Some("This machine needs a newer connector".to_owned());
    let spindle_only = Some("Smoothieware takes spindle jobs only for now".to_owned());
    let cases: [(&str, &str, &str, Option<String>); 12] = [
        (
            "grbl",
            "Smoothieware",
            SMOOTHIE_KEYS,
            drives_smoothie.clone(),
        ),
        (
            "grblhal",
            "Smoothieware",
            SMOOTHIE_KEYS,
            drives_smoothie.clone(),
        ),
        ("fluidnc", "Smoothieware", SMOOTHIE_KEYS, drives_smoothie),
        (
            "grbl",
            "Smoothieware",
            OLD_SMOOTHIE_KEYS,
            spindle_only.clone(),
        ),
        ("fluidnc", "Smoothieware", OLD_SMOOTHIE_KEYS, spindle_only),
        ("smoothie", "Smoothieware", OLD_SMOOTHIE_KEYS, newer.clone()),
        (
            "smoothie",
            "GRBL",
            GRBL_KEYS,
            Some("This connector drives a GRBL machine".to_owned()),
        ),
        ("fluidnc", "GRBL", "mill-grbl,laser-grbl", newer),
        (
            "fluidnc",
            "GRBL",
            GRBLHAL_KEYS,
            Some("This connector's controller does not take this dialect".to_owned()),
        ),
        (
            "smoothie",
            "LinuxCNC",
            "mill-linuxcnc",
            Some("LinuxCNC takes spindle jobs only for now".to_owned()),
        ),
        ("fluidnc", "GRBL", GRBL_KEYS, None),
        ("smoothie", "Smoothieware", SMOOTHIE_KEYS, None),
    ];
    for (format, name, keys, expected) in cases {
        let (mut s, _) = page_on(format);
        connect(&mut s, name, keys);
        assert_eq!(cause(&s), expected, "{format} on {name} {keys}");
        assert_eq!(
            send(&s)["enabled"],
            expected.is_none(),
            "{format} on {name}"
        );
        assert_eq!(s.send_job().is_some(), expected.is_none());
    }
}

/// S4-C5, S4-C6: what the dialect cannot write is refused by name; Export and Send give the same
/// words and neither writes or sends a byte; the same job on GRBL is unchanged.
#[test]
fn s4_c5_c6_export_and_send_agree_on_what_a_dialect_cannot_write() {
    // Smoothieware has no constant power mode: Laser mode off asks for it.
    let (mut s, id) = page_on("smoothie");
    connect(&mut s, "Smoothieware", SMOOTHIE_KEYS);
    assert_eq!(send(&s)["enabled"], true, "dynamic power is native");
    assert_eq!(s.set_machine_value(&id, "laser_mode", "off", 4), Ok(None));
    assert!(s.follow_machine());
    let words = "Smoothieware has no constant power mode (Laser mode off)";
    assert_eq!(cause(&s).as_deref(), Some(words));
    let group = super::view(&s);
    assert_eq!(group["export"]["enabled"], false);
    assert_eq!(group["export"]["tooltip"], words);
    assert!(
        group["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["text"] == words)
    );
    assert!(s.export_job("/home/m/Coasters.curvyo").is_none());
    assert!(s.send_job().is_none());
    // The same machine on GRBL is unchanged.
    assert_eq!(s.set_machine_value(&id, "output", "grbl", 5), Ok(None));
    assert!(s.follow_machine());
    connect(&mut s, "GRBL", GRBL_KEYS);
    assert_eq!(super::view(&s)["export"]["enabled"], true);
    assert!(s.export_job("/home/m/Coasters.curvyo").is_some());
}

/// S4-C5: an Air pump is refused by name on Marlin and Smoothieware (a hook), `FluidNC` takes the
/// hook and refuses the controller's analog output; the two qg91 lines do not show there.
#[test]
fn s4_c5_the_air_pump_is_refused_by_name_and_the_qg91_lines_stay_away() {
    let cases = [
        ("marlin", "hook", Some("Marlin takes no air pump yet")),
        (
            "smoothie",
            "hook",
            Some("Smoothieware takes no air pump yet"),
        ),
        ("fluidnc", "hook", None),
        (
            "fluidnc",
            "controller",
            Some("FluidNC takes no air pump yet"),
        ),
    ];
    for (format, drive, expected) in cases {
        let (mut s, _, id) = super::addons_tests::pump_page_with_id();
        assert_eq!(s.set_machine_value(&id, "addon.drive", drive, 3), Ok(None));
        assert_eq!(s.set_machine_value(&id, "output", format, 4), Ok(None));
        assert!(s.follow_machine());
        s.set_connector_addons("[]");
        let group = super::view(&s);
        let checks: Vec<&str> = group["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["text"].as_str())
            .collect();
        assert!(
            !checks.iter().any(|t| t.starts_with("Analog air flow")),
            "{format} {drive}"
        );
        match expected {
            Some(words) => {
                assert!(checks.contains(&words), "{format} {drive}: {checks:?}");
                assert_eq!(group["export"]["enabled"], false);
                assert!(s.export_job("/home/m/x.curvyo").is_none());
            }
            None => assert_eq!(group["export"]["enabled"], true, "{format} {drive}"),
        }
    }
}

/// ux-notes 9.2: a row stays pickable and names the first thing the dialect cannot write after the
/// status, its `status_full` all of them; the chosen row's lines go under the pick.
#[test]
fn s4_c10_the_pick_rows_name_their_conflicts_and_stay_pickable() {
    let (mut s, id) = page_on("grbl");
    assert_eq!(s.set_machine_value(&id, "laser_mode", "off", 4), Ok(None));
    assert_eq!(s.set_machine_value(&id, "air_assist", "on", 5), Ok(None));
    let grbl = pick_row(&s, &id, "grbl");
    assert_eq!(grbl["status"], Value::Null);
    assert!(grbl.get("conflicts").is_none());
    let smoothie = pick_row(&s, &id, "smoothie");
    assert_eq!(
        smoothie["status"],
        "Untested on hardware · no air assist yet"
    );
    assert_eq!(
        smoothie["status_full"],
        "Untested on hardware, Smoothieware has no air assist word yet, \
         Smoothieware has no constant power mode (Laser mode off)"
    );
    assert!(
        smoothie.get("conflicts").is_none(),
        "only the chosen row lists them"
    );
    assert_eq!(
        pick_row(&s, &id, "fluidnc")["status"],
        "Untested on hardware"
    );
    assert_eq!(s.set_machine_value(&id, "output", "smoothie", 6), Ok(None));
    assert_eq!(
        pick_row(&s, &id, "smoothie")["conflicts"],
        json!([
            "Smoothieware has no air assist word yet",
            "Smoothieware has no constant power mode (Laser mode off)"
        ])
    );
}

/// ux-notes 9.3: Max power shows the dialect's own maximum greyed on Smoothieware and Marlin, keeps
/// the stored number for the rows that scale to the controller.
#[test]
fn s4_c9_max_power_is_set_by_the_dialect() {
    let (mut s, id) = page_on("grbl");
    let stored = field(&s, &id, "max_power")["value"].clone();
    assert_eq!(field(&s, &id, "max_power").get("greyed"), None);
    for (format, max) in [("smoothie", "1"), ("marlin", "255")] {
        assert_eq!(s.set_machine_value(&id, "output", format, 4), Ok(None));
        let f = field(&s, &id, "max_power");
        assert_eq!(
            (f["value"].as_str(), f["unit"].as_str()),
            (Some(max), Some("S")),
            "{format}"
        );
        assert_eq!(f["greyed"], "Set by the dialect");
    }
    assert_eq!(s.set_machine_value(&id, "output", "fluidnc", 5), Ok(None));
    let f = field(&s, &id, "max_power");
    assert_eq!(f["value"], stored, "the stored number comes back");
    assert_eq!(f.get("greyed"), None);
}

/// S4-C10: a Marlin machine has no Connection group (values kept), the others have.
#[test]
fn s4_c10_marlin_has_no_connection_group() {
    let (mut s, id) = page_on("grbl");
    let has = |s: &Session| {
        let view = serde_json::to_value(s.machines_view()).unwrap();
        let row = view["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|section| section["rows"].as_array().unwrap().clone())
            .find(|row| row["id"] == id)
            .unwrap();
        !row["connection"].is_null()
    };
    assert!(has(&s));
    assert_eq!(s.set_machine_value(&id, "output", "marlin", 4), Ok(None));
    assert!(!has(&s));
    assert_eq!(s.set_machine_value(&id, "output", "fluidnc", 5), Ok(None));
    assert!(has(&s));
}
