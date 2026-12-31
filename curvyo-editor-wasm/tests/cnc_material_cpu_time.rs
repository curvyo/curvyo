//! Budgets of `specs/hhhm-cnc-materials` criterion 23 (`adrs.md` MR13), in thread CPU time:
//! switching the page's Material on a page of 1,000 Profile items rebuilds the job's numbers
//! within 50 ms, and the Materials group with 200 materials opens within 50 ms. Asserted in
//! release builds (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_cnc_core::{CncMaterial, write_cnc_material_record};
use curvyo_document_core::{
    AnchorId, Document, NewAnchor, NewOperation, NodeId, Page, Point, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const TIMED: bool = !cfg!(debug_assertions);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn cnc_document() -> (Document, Page) {
    let mut s = Session::new(1);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.cnc")
        .and_then(|m| m.page)
        .unwrap();
    (d, page)
}

fn gon(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a))
        })
        .collect()
}

/// A material "MDF" with the numbers of the MDF / HDF starter, as a record text.
fn record(id: &str, name: &str) -> String {
    let material = CncMaterial::new(id, name, 1)
        .edit("cutting", "250:500")
        .unwrap()
        .edit("fz", "0.05:0.6")
        .unwrap();
    write_cnc_material_record(&material)
}

fn files(count: u32) -> String {
    let list: Vec<Value> = (0..count)
        .map(|n| {
            let id = format!("{n:08x}-0000-4000-8000-000000000000");
            json!({"name": format!("{id}.json"), "text": record(&id, &format!("Material {n}"))})
        })
        .collect();
    Value::Array(list).to_string()
}

/// A CNC page of 1,000 Profile items in one operation, 200 materials in the library.
fn page_of_a_thousand() -> Session {
    let (d, page) = cnc_document();
    let o = page.origin;
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + (i % 40) as f64 * 7.0,
                o.y + 10.0 + (i / 40) as f64 * 7.0,
            );
            let anchors: Vec<NewAnchor> = gon(c, 2.0, 12)
                .iter()
                .zip(i as u64 * 20 + 10..)
                .map(|(&p, k)| NewAnchor::corner(AnchorId::new(1, k), p))
                .collect();
            d.create_path(&anchors, true)
        })
        .collect();
    let members: Vec<Vec<NodeId>> = items.iter().map(|&id| vec![id]).collect();
    d.add_operation(
        page.kind.manufacturing().unwrap(),
        &NewOperation {
            kind: "profile",
            name: "profile 1",
            settings: None,
        },
        0,
        &members,
    )
    .unwrap();
    let mut s = Session::open(3, &pack(&d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    s.load_materials_json(&files(200), None);
    let _ = s.frame_draw_list();
    let _ = s.cnc_view_json();
    s
}

/// Criterion 25 (a): the page's Material switched to a CNC material.
#[test]
fn c25_a_a_material_switch_on_a_thousand_profile_items() {
    let mut s = page_of_a_thousand();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert!(s.use_cnc_material("Material 7", "00000007-0000-4000-8000-000000000000"));
        let _ = s.cnc_view_json();
    });
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    // The built-in router limits the feed to its 500 mm/min.
    assert_eq!(view["operations"][0]["numbers"]["feed_mm_min"], 500.0);
    check(
        "hhhm 25 (a): a Material switch on 1,000 Profile items",
        took,
        Duration::from_millis(50),
    );
}

/// Criterion 25 (b): the Materials group with 200 materials.
#[test]
fn c25_b_the_materials_group_with_200_materials() {
    let s = page_of_a_thousand();
    let (text, took) = cpu_time::cpu_time_of(|| s.cnc_view_json());
    let view: Value = serde_json::from_str(&text).unwrap();
    // The nine read-only starters come first (`specs/hhhm-cnc-materials` criterion 3).
    assert_eq!(view["materials"].as_array().unwrap().len(), 9 + 200);
    check(
        "hhhm 25 (b): the Materials group with 200 materials",
        took,
        Duration::from_millis(50),
    );
}

/// Criterion 23 (c): the page's Safe range moved on a page of 1,000 Profile items takes the held
/// moves' feeds and plans the time again, never the paths.
#[test]
fn c23_c_a_slider_move_on_a_thousand_profile_items() {
    let mut s = page_of_a_thousand();
    assert!(s.use_cnc_material("Material 7", "00000007-0000-4000-8000-000000000000"));
    let _ = s.cnc_view_json();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert!(s.set_cnc_safe_range(60));
        let _ = s.cnc_view_json();
    });
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    assert_eq!(view["operations"][0]["numbers"]["safeRange"], 60);
    check(
        "hhhm 23 (c): the Safe range moved on 1,000 Profile items",
        took,
        Duration::from_millis(50),
    );
}
