//! Session tests of `specs/bkdk-canonical-machine-interface` S1b-C20, S1b-C23 and S1b-C25: a CNC
//! page whose machine the connector holds a spindle section for sends canonical text with its
//! tools, which the connector translates to the bytes Export writes.

use std::collections::BTreeMap;

use curvyo_cnc_core::MachineZ;
use curvyo_connector_core::Dialect;
use curvyo_connector_core::canonical::Family;
use machine_formats_core::gcode::MachineConfig;
use serde_json::{Value, json};

use super::super::Session;
use super::super::connector_stand_in::connector_takes;
use super::changer_tests::{changer, describe};
use super::slice7_tests::own_page;
use super::tool_change_tests::{rewrite_copy, two_tool_page};

const CONNECTOR: &str = "workshop-pi";

fn moved_config(s: &Session, id: &str) -> MachineConfig {
    let values = s.manufacturing.cnc.find(id).unwrap().values.clone();
    curvyo_cnc_core::config_from_profile(&values)
}

fn tell(s: &mut Session, id: &str, config: &Value) {
    let message = json!({ "type": "MachineConfig", "config": config, "base": "b1" }).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 10);
}

fn paired() -> (Session, String) {
    let (mut s, id) = own_page();
    s.set_send_link("paired");
    (s, id)
}

/// S1b-C20: the page's job as the app sends it to a connector that holds the machine's config is
/// canonical text with the job's tools and no change plan, and the connector's translation of it is
/// the dialect text Export writes, byte for byte, with the map naming the same passes.
#[test]
fn s1b_c20_a_moved_cnc_page_sends_canonical_text_the_connector_translates_to_the_export() {
    let (mut s, id) = paired();
    let dialect = s.cnc_send_job().unwrap();
    assert_eq!(dialect.shape.dialect, Dialect::Gcode, "not moved: as today");
    assert_eq!(dialect.tools.len(), 0);
    let exported = s.cnc_export().unwrap();
    assert_eq!(dialect.bytes, exported.bytes);

    let config = moved_config(&s, &id);
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    assert_eq!(sent.shape.mode_word(), Some("spindle"));
    let text = String::from_utf8(sent.bytes.clone()).unwrap();
    assert!(text.starts_with("(curvyo canonical 1 spindle)\n"), "{text}");
    assert!(sent.plan.is_none(), "the connector plans the change");
    assert_eq!(sent.tools.len(), 1);
    assert_eq!(sent.tools[0].number, 1);

    let held = connector_takes(&sent, Some(config), Family::Grbl, 1000);
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text, String::from_utf8(exported.bytes).unwrap());
    assert!(dialect.map.is_some());
    assert_eq!(held.map, dialect.map, "the same passes on the same lines");
}

/// S1b-C20: only a connector that holds the section of the job's mode gets canonical text; one that
/// predates the config, holds no file, or holds only the other mode's section gets dialect text.
#[test]
fn s1b_c20_a_machine_the_connector_holds_no_spindle_section_for_sends_dialect_text() {
    let (mut s, id) = paired();
    s.connector_config_take(&id, "unsupported", true, CONNECTOR, 10);
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Gcode);
    s.connector_config_lost(&id, 0);

    let none = json!({ "type": "MachineConfig", "config": null, "base": null }).to_string();
    s.connector_config_take(&id, &none, true, CONNECTOR, 11);
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Gcode);

    // a config that holds the laser section only
    let laser = serde_json::to_value(curvyo_laser_core::config_from_profile(
        &curvyo_laser_core::MachineProfile::generic_laser().values,
    ))
    .unwrap();
    assert!(laser.get("spindle").is_none_or(Value::is_null), "{laser}");
    tell(&mut s, &id, &laser);
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Gcode);
}

/// S1b-C32 (Frage r4q1): a change raised over a fixture is job data (`(curvyo change_safe_z)`), so the
/// job goes canonical and the connector's translation is the dialect text of Export, byte for byte.
#[test]
fn s1b_c32_a_job_with_a_raised_change_goes_canonical_and_reaches_the_export() {
    let (mut s, id) = own_two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    let c = config_of_copy(&s);
    tell(&mut s, &id, &c);
    let page = s.active_cnc().unwrap().id;
    s.manufacturing
        .cnc
        .raised
        .insert(page, BTreeMap::from([(0, MachineZ::new(-3.0).unwrap())]));
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    let text = String::from_utf8(sent.bytes.clone()).unwrap();
    assert!(text.starts_with("(curvyo canonical 2 spindle)\n"), "{text}");
    assert!(
        text.contains("(curvyo change_safe_z -3)\nT2 M6\n"),
        "{text}"
    );
    let exported = s.cnc_export().unwrap();
    let held = connector_takes(
        &sent,
        Some(serde_json::from_value(c).unwrap()),
        Family::Grbl,
        1000,
    );
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text, String::from_utf8(exported.bytes).unwrap());
}

/// S1b-C23, task 4b: a stored key the controller does not list is greyed before the press, with the
/// connector's words for a key this app does not know either; a known one with the usual cause.
#[test]
fn s1b_c23_a_stored_key_the_controller_lacks_greys_send() {
    let (mut s, id) = paired();
    let config = moved_config(&s, &id);
    let mut future = serde_json::to_value(&config).unwrap();
    future["spindle"]["dialect"] = json!("mill-future");
    tell(&mut s, &id, &future);
    s.set_send_dialect_keys("mill-grbl,mill-grblm3,mill-grblstm,laser-grbl");
    assert_eq!(
        s.cnc_send_cause(),
        Some("This machine needs a newer connector")
    );
    assert!(s.cnc_send_job().is_none());
    // a connector that does list it takes the job (the connector translates, Export is greyed)
    s.set_send_dialect_keys("mill-future");
    assert_eq!(s.cnc_send_cause(), None);
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Rs274ngc);
    // a key this app knows, which the controller does not take
    tell(&mut s, &id, &serde_json::to_value(&config).unwrap());
    s.set_send_dialect_keys("mill-linuxcnc");
    assert_eq!(
        s.cnc_send_cause(),
        Some("This connector drives a LinuxCNC machine")
    );
}

/// S1b-C24: a job with a raised change goes canonical too, so the section's key is the only key.
#[test]
fn s1b_c24_a_raised_job_is_checked_with_the_sections_key() {
    let (mut s, id) = paired();
    let config = moved_config(&s, &id);
    let mut hal = serde_json::to_value(&config).unwrap();
    hal["spindle"]["dialect"] = json!("mill-grblhal");
    tell(&mut s, &id, &hal);
    // the page takes the connector's setup first: a copy that differs from it is greyed
    assert!(s.machine_config_keep(&id, 20));
    assert!(s.follow_machine());
    s.set_send_dialect_keys("mill-grbl");
    assert_eq!(
        s.cnc_send_cause(),
        Some("This connector's controller does not take this dialect"),
        "the section's key, which the controller lacks"
    );
    s.set_send_dialect_keys("mill-grblhal");
    assert_eq!(s.cnc_send_cause(), None, "canonical: the key is taken");
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Rs274ngc);
}

/// S1b-C22 B, the architect's question on a differing copy, default A: a page whose copy differs from the connector's section (the block
/// stands, or Keep was pressed and the page not updated) is greyed "Update this page to the
/// connector's setup", because the checks and the text would be the copy's and the machine's would
/// not; once the page is updated its lines are the ones the connector streams.
#[test]
fn s1b_c22_a_copy_that_differs_from_the_connector_greys_send_until_updated() {
    let (mut s, id) = paired();
    let config = moved_config(&s, &id);
    let mut other = serde_json::to_value(&config).unwrap();
    other["spindle"]["dialect"] = json!("mill-grblhal");
    tell(&mut s, &id, &other);
    // The block stands: the step the owner can take is Keep, not Update pages (closing round 4, g).
    assert_eq!(
        s.cnc_send_cause(),
        Some("Keep the connector's setup first"),
        "the block stands"
    );
    let cause = Some("Update this page to the connector's setup");
    assert!(s.cnc_send_job().is_none());
    // the record takes the connector's, the page keeps its copy until "Update pages" (UX 2.10)
    assert!(s.machine_config_keep(&id, 20));
    assert_eq!(s.cnc_send_cause(), cause, "the page copy still differs");
    assert!(s.cnc_send_job().is_none());
    assert!(s.follow_machine(), "the page takes the record's copy");
    assert_eq!(s.cnc_send_cause(), None);
    s.cnc_send_job().unwrap();
    assert!(
        s.manufacturing.cnc.sent.is_some(),
        "the page copy is the connector's: its lines"
    );
}

/// Architect must 2: a connector that announced canonical keys and whose config answer has not
/// been taken is not sent the copy's dialect text; a connector that predates the config is.
#[test]
fn s1b_c20_send_waits_for_the_connectors_config_when_it_announced_keys() {
    let (mut s, id) = paired();
    s.set_send_dialect_keys("mill-grbl");
    assert_eq!(s.cnc_send_cause(), Some("Reading the connector's setup"));
    assert!(s.cnc_send_job().is_none());
    s.connector_config_take(&id, "unsupported", true, CONNECTOR, 10);
    assert_eq!(s.cnc_send_cause(), None);
    assert_eq!(s.cnc_send_job().unwrap().shape.dialect, Dialect::Gcode);
}

/// A page of two tools on an own machine with a connector address.
fn own_two_tool_page() -> (Session, String) {
    let mut s = two_tool_page();
    let id = s.save_cnc_profile([72; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    s.set_send_link("paired");
    (s, id)
}

/// The config the page's own copy makes, so the copy equals what the connector holds.
fn config_of_copy(s: &Session) -> Value {
    let copy = s.active_cnc().unwrap().copy;
    serde_json::to_value(curvyo_cnc_core::config_from_profile(&copy.values)).unwrap()
}

/// S1b-C33 (Frage r4q1): a change height and a spin-up are fields of the section, so a job with a
/// non-default one goes canonical and the connector writes them as Export does.
#[test]
fn s1b_c33_a_multi_tool_job_with_a_non_default_change_height_or_spin_up_goes_canonical() {
    let (mut s, id) = own_two_tool_page();
    let exported = |s: &Session| String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    for (height, spin_up) in [(30.0, 3.0), (45.0, 3.0), (30.0, 7.0), (45.0, 7.0)] {
        if (height, spin_up) != (30.0, 3.0) {
            rewrite_copy(&mut s, |c| {
                c.values.change.change_height = curvyo_document_core::Length::from_mm(height);
                c.values.change.spin_up = curvyo_cnc_core::SpinUpS::new(spin_up).unwrap();
            });
        }
        let c = config_of_copy(&s);
        tell(&mut s, &id, &c);
        let sent = s.cnc_send_job().unwrap();
        assert_eq!(
            sent.shape.dialect,
            Dialect::Rs274ngc,
            "{height} mm, {spin_up} s"
        );
        assert_eq!(sent.tools.len(), 2);
        let held = connector_takes(
            &sent,
            Some(serde_json::from_value(c).unwrap()),
            Family::Grbl,
            1000,
        );
        assert!(held.refusals.is_empty(), "{:?}", held.refusals);
        assert_eq!(held.text, exported(&s), "{height} mm, {spin_up} s");
    }
}

/// S1b-C34 (Frage r4q1): a plate on the workpiece at the stock's centre is job data (E7), so a job
/// with a change goes canonical with `(curvyo stock_centre)` and reaches Export's bytes; a touch point
/// stored in the description wins.
#[test]
fn s1b_c34_scenario_d_without_a_touch_point_goes_canonical_with_the_stock_centre() {
    use curvyo_cnc_core::{ChangeSetup, MachineZ, Measure, PlateMm, ProbeFeedMmMin, SpinDownS};
    let safe_z = MachineZ::new(-5.0).unwrap();
    let on_stock = |at| ChangeSetup {
        safe_z,
        change_at: Some(curvyo_cnc_core::MachineXy::new(-10.0, -10.0).unwrap()),
        spin_down: SpinDownS::new(3.0).unwrap(),
        measure: Measure::OnStock {
            at,
            thickness: PlateMm::new(10.0).unwrap(),
        },
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: curvyo_cnc_core::default_travel(safe_z, -60.0, 10.0),
        route: Vec::new(),
    };
    let (mut s, id) = own_two_tool_page();
    // scenario D needs a stock on the page
    let o = s.active_cnc().unwrap().page.origin;
    let stock = s
        .document
        .create_rect(curvyo_document_core::RectBounds::from_corners(
            curvyo_document_core::Point::new(o.x + 5.0, o.y + 5.0),
            curvyo_document_core::Point::new(o.x + 200.0, o.y + 100.0),
        ));
    s.selection.set(&[stock]);
    assert!(s.toggle_stock());
    rewrite_copy(&mut s, |c| c.values.change_setup = Some(on_stock(None)));
    let c = config_of_copy(&s);
    tell(&mut s, &id, &c);
    assert_eq!(s.cnc_send_cause(), None, "{c}");
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    let text = String::from_utf8(sent.bytes.clone()).unwrap();
    assert!(text.contains("(curvyo stock_centre "), "{text}");
    let held = connector_takes(
        &sent,
        Some(serde_json::from_value(c).unwrap()),
        Family::Grbl,
        1000,
    );
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(
        held.text,
        String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
    );

    // inside the stock, in work coordinates (the stock lies at the top of the page)
    let at = curvyo_cnc_core::WorkXy::new(100.0, 250.0).unwrap();
    rewrite_copy(&mut s, |c| c.values.change_setup = Some(on_stock(Some(at))));
    let c = config_of_copy(&s);
    tell(&mut s, &id, &c);
    let sent = s.cnc_send_job().unwrap();
    assert_eq!(sent.shape.dialect, Dialect::Rs274ngc);
    let text = String::from_utf8(sent.bytes.clone()).unwrap();
    assert!(
        !text.contains("stock_centre"),
        "a stored point wins: {text}"
    );
}

/// Closing round 4 (h), ux-notes 2.1: the Send causes come in one order for CNC and laser: waiting
/// for the connector, then the key the controller lacks, then the page's copy (Keep first, then
/// Update this page).
#[test]
fn s1b_c20_the_send_causes_of_a_cnc_page_come_in_one_order() {
    let (mut s, id) = paired();
    let config = moved_config(&s, &id);
    let mut other = serde_json::to_value(&config).unwrap();
    other["spindle"]["dialect"] = json!("mill-grblhal");
    tell(&mut s, &id, &other);
    // the block stands and the controller lacks the key: the key comes first
    s.set_send_dialect_keys("mill-grbl");
    assert_eq!(
        s.cnc_send_cause(),
        Some("This connector's controller does not take this dialect")
    );
    s.set_send_dialect_keys("mill-grblhal");
    assert_eq!(s.cnc_send_cause(), Some("Keep the connector's setup first"));
    // a write on its way comes before both
    assert!(s.machine_config_keep(&id, 20));
    assert!(s.follow_machine());
    tell(&mut s, &id, &other);
    let _ = s.set_machine_value(&id, "program_header", "G21", 21);
    s.set_send_dialect_keys("mill-grbl");
    assert_eq!(s.cnc_send_cause(), Some("Saving the connector's setup"));
}
