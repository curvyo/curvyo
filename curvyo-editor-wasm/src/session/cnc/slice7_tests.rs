//! Session tests of `specs/0161-cnc-output` slice 7 (criteria 84, 89, 90 and 92, `ux-notes.md`
//! 22): the Output pick with the fields each dialect uses, the export's name and type, Send only
//! on GRBL and grblHAL, and the Toolpath view's arcs.

use curvyo_cnc_core::{MoveKind, WorkPoint};
use curvyo_document_core::{EllipseFrame, Length, Point};
use serde_json::Value;

use super::super::Session;
use super::arcs::{ARC_TOLERANCE_MM, chords};

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_701);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

/// The Machines tab's row of the CNC machine `id`.
pub(super) fn machine_row(s: &Session, id: &str) -> Value {
    let v = serde_json::to_value(s.machines_view()).unwrap();
    v["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["family"] == "cnc")
        .unwrap()["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap()
        .clone()
}

/// The keys of the Machines tab's fields of the CNC machine `id`, and its Output field.
fn fields(s: &Session, id: &str) -> (Vec<String>, Value) {
    let row = machine_row(s, id);
    let all = row["fields"].as_array().unwrap();
    let keys = all
        .iter()
        .map(|f| f["key"].as_str().unwrap().to_owned())
        .collect();
    let output = all.iter().find(|f| f["key"] == "output").unwrap().clone();
    (keys, output)
}

/// A page with a 20 mm circle in a Profile Inside on an own machine with a connector address.
pub(super) fn own_page() -> (Session, String) {
    let mut s = cnc();
    let o = s.active_cnc().unwrap().page.origin;
    let circle = s.document.create_ellipse(EllipseFrame {
        center: Point::new(o.x + 50.0, o.y + 50.0),
        rx: Length::from_mm(10.0),
        ry: Length::from_mm(10.0),
    });
    s.selection.set(&[circle]);
    s.press_cnc_profile("inside", false).unwrap();
    let id = s.save_cnc_profile([71; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    (s, id)
}

#[test]
fn c84_the_output_pick_offers_twelve_dialects_with_a_status_after_the_work_area() {
    let (s, id) = own_page();
    let (keys, output) = fields(&s, &id);
    assert_eq!(&keys[..3], ["width", "height", "output"]);
    let rows: Vec<(String, String)> = output["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().to_owned(),
                r["detail"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let want = [
        ("GRBL", ".nc"),
        ("GRBL M3", ".nc"),
        ("grblHAL", ".nc"),
        ("GRBL-STM", ".nc"),
        ("Mach3", ".tap"),
        ("Mach4", ".tap"),
        ("LinuxCNC", ".ngc"),
        ("UCCNC", ".nc"),
        ("Masso", ".nc"),
        ("Smoothie", ".gcode"),
        ("Duet / RRF", ".g"),
        ("Generic", ".nc"),
    ];
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    assert_eq!(rows, want);
    // Criterion 30: every row says it is untested; the chosen row (GRBL) is marked, no other.
    for row in output["rows"].as_array().unwrap() {
        assert_eq!(row["status"], "Untested on hardware");
        assert_eq!(row["selected"] == true, row["id"] == "grbl", "{row}");
    }
    let (_, builtin) = fields(&s, curvyo_cnc_core::GENERIC_GRBL_ROUTER.id);
    assert_eq!(builtin["kind"], "text");
    assert_eq!(builtin["value"], "GRBL");
}

#[test]
fn c84_c92_a_mach3_page_exports_tap_and_offers_no_send_and_grbl_comes_back() {
    let (mut s, id) = own_page();
    assert!(view(&s)["send"].is_object(), "GRBL sends");
    s.set_machine_value(&id, "output", "mach3", 3).unwrap();
    assert!(s.follow_machine(), "the page takes the dialect");
    let (keys, _) = fields(&s, &id);
    for absent in ["change_height_mm", "probe"] {
        assert!(!keys.iter().any(|k| k == absent), "{absent}: {keys:?}");
    }
    // The Connection group (criterion 100) is absent on a dialect that does not send.
    assert_eq!(machine_row(&s, &id)["connection"], Value::Null);
    assert!(keys.iter().any(|k| k == "spin_up_s"));
    let v = view(&s);
    assert_eq!(v["fileType"], "Mach3 G-code");
    assert_eq!(v["send"], Value::Null);
    assert!(s.cnc_send_job().is_none());
    let job = s.export_job("Parts.curvyo").unwrap();
    assert_eq!(job.name, "Parts - CNC 1.tap");
    let text = String::from_utf8(job.bytes).unwrap();
    assert!(text.contains("\nG91.1\nG64\nT1 M6\nG43 H1\n"), "{text}");
    s.set_machine_value(&id, "output", "grblhal", 4).unwrap();
    assert!(s.follow_machine(), "the page takes the dialect");
    assert!(
        machine_row(&s, &id)["connection"].is_object(),
        "grblHAL sends"
    );
    assert!(view(&s)["send"].is_object());
    s.set_machine_value(&id, "output", "grbl", 5).unwrap();
    assert!(s.follow_machine(), "the page takes the dialect");
    let (keys, _) = fields(&s, &id);
    assert!(
        keys.iter().any(|k| k == "change_height_mm"),
        "kept: {keys:?}"
    );
    assert_eq!(
        s.cnc_record().unwrap().values.connection.connector_address,
        "127.0.0.1:7447",
        "the absent field kept its value"
    );
}

#[test]
fn c89_c90_the_view_draws_and_times_the_arcs_as_the_machine_runs_them() {
    let (s, _) = own_page();
    let page = s.active_cnc().unwrap();
    let job = s.cnc_job(&page, super::job::CncBuild::Cached);
    let arcs = job.job.moves.iter().filter(|m| m.arc.is_some()).count();
    assert!(arcs >= 2, "the circle's passes are arcs");
    // Every drawn chord end lies on the job's arc within 0.01 mm (criterion 90).
    let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in &job.job.moves {
        if let Some(arc) = m.arc {
            let r = libm::hypot(from.x() - arc.centre.x(), from.y() - arc.centre.y());
            for p in chords(from, m, ARC_TOLERANCE_MM) {
                let d = libm::hypot(p.x() - arc.centre.x(), p.y() - arc.centre.y());
                assert!((d - r).abs() <= 0.01, "{d} {r}");
            }
        }
        assert!(m.arc.is_none() || m.kind == MoveKind::Cut);
        from = m.to;
    }
    // The view's time within 1 % of the file's on the virtual GRBL's planner (criterion 89).
    let text = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    let values = page.copy.values;
    let planned =
        curvyo_connector_core::virtual_grbl::plan_time(&text, &super::job::grbl_settings(&values))
            .total
            .get();
    let shown = view(&s)["play"]["length"].as_f64().unwrap();
    assert!(
        shown >= planned - 1e-9 && shown <= planned * 1.01,
        "{shown} {planned}"
    );
}
