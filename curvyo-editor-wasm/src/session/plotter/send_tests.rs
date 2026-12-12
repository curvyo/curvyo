//! Session tests of `specs/0159-cutting-plotter` slice 9: the Connection group, Send to machine
//! with the page's dialect and mode, and Send greyed by the connector's kind (criteria 92, 95, 96).

use curvyo_connector_core::Dialect;
use curvyo_cutter_core::{
    Builtin, CRICUT_MAKER_3, CRICUT_MAKER_CUTCUTGO, GENERIC_HPGL_CUTTER, SILHOUETTE_CAMEO_4,
};
use curvyo_document_core::{Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use super::super::output::SendShape;

const PLOTTER: &str = "curvyo.cutter";

/// A page on an own copy of `builtin` with one Cut square; the copy's id.
fn own_page(seed: u64, builtin: &Builtin, address: &str) -> (Session, String) {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    let id = s.duplicate_machine(builtin.id, [7; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&id));
    s.set_machine_connection_of(&id, address, "/dev/ttyUSB0", 9_600.0, 2);
    let at = s.active_plotter().unwrap().page.origin;
    let item = s.document.create_rect(RectBounds::from_corners(
        Point::new(at.x + 20.0, at.y + 20.0),
        Point::new(at.x + 50.0, at.y + 50.0),
    ));
    s.selection.set(&[item]);
    s.press_plotter_kind("cut", false).unwrap();
    s.selection.set(&[]);
    // Paired, as the frontend tells the session (Send is greyed for the pairing since `0161`
    // slice 8).
    s.set_send_link("paired");
    (s, id)
}

fn send_view(s: &Session) -> Value {
    serde_json::to_value(s.output_group_view().and_then(|v| v.send)).unwrap()
}

fn connection(s: &Session, id: &str) -> Option<String> {
    let view = s.machines_view();
    let section = view.sections.iter().find(|x| x.family == "plotter")?;
    let row = section.rows.iter().find(|r| r.id == id)?;
    row.connection.as_ref().map(|c| c.connector_address.clone())
}

#[test]
fn c92_own_hpgl_gpgl_and_cutcutgo_machines_show_the_connection_group_others_none() {
    for builtin in [
        &GENERIC_HPGL_CUTTER,
        &SILHOUETTE_CAMEO_4,
        &CRICUT_MAKER_CUTCUTGO,
    ] {
        let (s, id) = own_page(159_901, builtin, "cutter.local");
        assert_eq!(
            connection(&s, &id).as_deref(),
            Some("cutter.local"),
            "{}",
            builtin.id
        );
        assert_eq!(connection(&s, builtin.id), None, "a built-in has none");
    }
    let (s, id) = own_page(159_902, &CRICUT_MAKER_3, "cutter.local");
    assert_eq!(connection(&s, &id), None, "Design Space sends nothing");
    assert_eq!(send_view(&s), Value::Null);
}

#[test]
fn c96_send_carries_the_export_bytes_with_the_page_dialect_and_mode() {
    let hpgl = SendShape {
        dialect: Dialect::Hpgl,
        mode: None,
    };
    let gpgl = SendShape {
        dialect: Dialect::Gpgl,
        mode: None,
    };
    for (builtin, shape) in [
        (&GENERIC_HPGL_CUTTER, hpgl),
        (&SILHOUETTE_CAMEO_4, gpgl),
        (&CRICUT_MAKER_CUTCUTGO, SendShape::SPINDLE),
    ] {
        let (mut s, id) = own_page(159_903, builtin, "cutter.local");
        assert_eq!(send_view(&s)["enabled"], true, "{}", builtin.id);
        let export = s.plotter_export().unwrap();
        let job = s.send_job().unwrap();
        assert_eq!(job.bytes, export.text.into_bytes(), "{}", builtin.id);
        assert_eq!(job.shape, shape);
        assert_eq!(job.profile_id, id);
        assert_eq!(job.address, "cutter.local");
        // A family send commits nothing.
        let steps = s.undo_len();
        assert_eq!(s.send_job_done(job.token, 5), None);
        assert_eq!(s.undo_len(), steps);
    }
}

#[test]
fn c95_send_is_greyed_with_the_connector_kind_and_sends_nothing() {
    let (mut s, _) = own_page(159_904, &GENERIC_HPGL_CUTTER, "cutter.local");
    s.set_send_controller("gcode", "laser");
    let send = send_view(&s);
    assert_eq!(send["enabled"], false);
    assert_eq!(send["cause"], "format_not_spoken");
    assert_eq!(send["text"], "This connector drives a GRBL machine");
    assert!(s.send_job().is_none());
    s.set_send_controller("hpgl", "");
    assert_eq!(send_view(&s)["enabled"], true);
    assert!(s.send_job().is_some());

    let (mut s, _) = own_page(159_905, &CRICUT_MAKER_CUTCUTGO, "cutter.local");
    s.set_send_controller("gcode", "laser");
    assert_eq!(send_view(&s)["text"], "This connector runs a laser");
    assert!(s.send_job().is_none());
    s.set_send_controller("gcode", "spindle");
    assert!(s.send_job().is_some());
}

#[test]
fn c92_no_address_means_no_send() {
    let (s, _) = own_page(159_906, &GENERIC_HPGL_CUTTER, "");
    assert_eq!(send_view(&s), Value::Null);
}

/// `specs/zxzg-machine-maintenance` MM14: the connector cannot read the plotter step from the
/// text, so the send names it: HPGL's 25 µm, the machine's GP-GL step, none for `CutcutGo`.
#[test]
fn zxzg_34_the_send_carries_the_plotter_step_for_the_cut_meter() {
    for (builtin, step) in [
        (&GENERIC_HPGL_CUTTER, Some(25)),
        (
            &SILHOUETTE_CAMEO_4,
            Some(u32::from(
                SILHOUETTE_CAMEO_4.profile().values.gpgl.step_um(),
            )),
        ),
        (&CRICUT_MAKER_CUTCUTGO, None),
    ] {
        let (mut s, _) = own_page(159_905, builtin, "cutter.local");
        assert_eq!(s.send_job().unwrap().step_um, step, "{}", builtin.id);
    }
}
