//! The app's budget of `specs/0159-cutting-plotter` criterion 103 (a): a press of Send to machine
//! on an HPGL page of 1,000 Cut items of 20 nodes each hands the job to the host within 150 ms of
//! thread CPU time, its file build included (criterion 75). Asserted in release builds
//! (`--release`), printed in debug. The connector's half (b) is timed in `curvyo-connector-io`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::many_single_char_names,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_cutter_core::{GENERIC_HPGL_CUTTER, write_record};
use curvyo_document_core::{AnchorId, NewAnchor, NewOperation, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::Session;
use curvyo_library_core::record_file_name;

const TIMED: bool = !cfg!(debug_assertions);
const ID: &str = "00000000-0000-4000-8000-000000000103";

/// The maker's own HPGL cutter with a connector address, as the host lists it.
fn records() -> Vec<(String, String)> {
    let mut profile = GENERIC_HPGL_CUTTER.profile();
    ID.clone_into(&mut profile.id);
    "cutter.local".clone_into(&mut profile.values.connection.connector_address);
    vec![(record_file_name(ID), write_record(&profile))]
}

#[test]
fn p103_a_send_of_1000_cut_items_is_handed_out_within_150_ms() {
    let mut s = Session::new(103);
    s.load_machine_profiles(&records());
    s.add_page_of_kind("curvyo.cutter", None).unwrap();
    assert!(s.pick_plotter_profile(ID));
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.cutter")
        .and_then(|m| m.page)
        .unwrap();
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let items: Vec<NodeId> = (0..1_000_u64)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
                o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
            );
            let anchors: Vec<NewAnchor> = (0..20_u64)
                .map(|k| {
                    let a = k as f64 * std::f64::consts::TAU / 20.0;
                    let p = Point::new(c.x + 2.0 * libm::cos(a), c.y + 2.0 * libm::sin(a));
                    NewAnchor::corner(AnchorId::new(1, i * 20 + k + 10), p)
                })
                .collect();
            d.create_path(&anchors, true)
        })
        .collect();
    let members: Vec<Vec<NodeId>> = items.iter().map(|&id| vec![id]).collect();
    d.add_operation(
        page.kind.manufacturing().unwrap(),
        &NewOperation {
            kind: "cut",
            name: "Cut 1",
            settings: None,
        },
        0,
        &members,
    )
    .unwrap();
    let mut s = Session::open(3, &pack(&d, "budget").unwrap()).unwrap();
    s.load_machine_profiles(&records());
    // Send is greyed until the connector is paired (`0125` S3).
    s.set_send_link("paired");
    assert!(s.activate_page(&page.id));
    let (job, took) = cpu_time::cpu_time_of(|| s.send_job());
    let job = job.expect("an HPGL page with a connector sends");
    assert_eq!(job.address, "cutter.local");
    assert!(
        String::from_utf8(job.bytes).unwrap().matches("PD").count() >= 1_000,
        "every item cut"
    );
    eprintln!("0159 103 a: Send of 1,000 Cut items: {took:?} (thread CPU, budget 150 ms)");
    if TIMED {
        assert!(took <= Duration::from_millis(150), "{took:?} > 150 ms");
    }
}
