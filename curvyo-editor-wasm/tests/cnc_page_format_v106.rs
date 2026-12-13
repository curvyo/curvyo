//! Format 106 of `specs/hhhm-cnc-materials` (criteria 12, 20, `adrs.md` MR11, MR12):
//! `cnc_page_v106.curvyo` is the v100 golden and a fourth CNC page on a mill of 2,000 to 24,000
//! rpm, on the CNC material "Test MDF" at a page Safe range of 35 %, with a Profile whose own
//! position is 50 % on a Flat 6 mm of one flute with a Spiral downcut and no centre cut; its
//! registers `material_copy` and `safe_range`. The material is not in the library the golden opens
//! with, so the page runs on its stored copy. Its damaged variant holds a copy whose minimum is
//! above its maximum, an unknown flute form and a Safe range of 101: read as the defaults with a
//! notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two v106 goldens (the writer
//! of that build says its own version, the manifests are set to 106 by hand).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use crate::cnc_page_format_v100::but_stock;
use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
const COPY: &str = "x.curvyo.cnc.material_copy";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn read_manifest(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

/// The manufacturing of the page on the material (the fourth CNC page).
fn material_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .nth(3)
        .unwrap()
}

/// The v100 golden and a page on a mill of 2,000 to 24,000 rpm on "Test MDF" (250 to 500 m/min,
/// 0.05 to 0.6 mm) at a Safe range of 35 %, a Profile Outside of its own position 50 % on a Flat 6 mm
/// of one flute with Spiral downcut and no centre cut.
fn build_v106() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v100.curvyo")).unwrap();
    let mut s = Session::open(100, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let page = material_page(&unpack(101, &s.pack("0.1.0").unwrap()).unwrap())
        .page
        .unwrap();
    let o = page.origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 20.0, o.y + 20.0), false);
    s.pointer_up(Point::new(o.x + 70.0, o.y + 50.0), false, false);
    let op = s.press_cnc_profile("outside", false).unwrap();
    // The page's machine: a copy of the Generic GRBL router with a spindle of 2,000 to 24,000 rpm.
    let mill = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    assert_eq!(
        s.set_machine_value(&mill, "spindle_range_rpm", "2000:24000", 2),
        Ok(None)
    );
    assert!(s.pick_cnc_profile(&mill));
    let tool = s.add_cnc_tool("flat", [4; 16]).unwrap();
    for (field, text) in [
        ("diameter_mm", "6"),
        ("flutes", "1"),
        ("flute_form", "downcut"),
        ("centre_cutting", "false"),
    ] {
        assert_eq!(s.edit_cnc_tool(&tool, field, text), Ok(true), "{field}");
    }
    assert_eq!(s.edit_cnc_setting(op, "tool", &tool), Ok(true));
    assert_eq!(s.edit_cnc_setting(op, "safe_range_pct", "50"), Ok(true));
    let id = s.add_cnc_material([6; 16]).unwrap();
    assert_eq!(s.rename_cnc_material(&id, "Test MDF"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "cutting", "250:500"), Ok(true));
    assert_eq!(s.edit_cnc_material(&id, "fz", "0.05:0.6"), Ok(true));
    assert!(s.use_cnc_material("Test MDF", &id));
    assert!(s.set_cnc_safe_range(35));
    s.pack_for_save().unwrap()
}

/// The v106 golden with a copy whose minimum is above its maximum, an unknown flute form and a
/// Safe range of 101 (a spindle minimum above the maximum is `profile_copy`'s unit test).
fn build_v106_damaged() -> Vec<u8> {
    let d = unpack(102, &read_or_write("cnc_page_v106.curvyo", build_v106)).unwrap();
    let m = material_page(&d);
    let mut copy = m.process_values[COPY].clone();
    copy["cutting_m_min"] = json!([600, 500]);
    let write = |key: &str, value: Value| {
        assert!(
            d.set_process_register(m.id, key, Some(&value), "use_cnc_material")
                .unwrap()
        );
    };
    write("material_copy", copy);
    write("safe_range", json!(101));
    let mut tools = m.process_values["x.curvyo.cnc.tools"].clone();
    for tool in tools.as_array_mut().unwrap() {
        if tool.get("flute_form").is_some() {
            tool["flute_form"] = json!("helical");
        }
    }
    write("tools", tools);
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(103, bytes).unwrap();
    let page = material_page(&unpack(104, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

#[test]
fn c20_the_v106_golden_runs_on_its_stored_copy_and_reads_back_unchanged() {
    const { assert!(CURRENT_FORMAT_VERSION >= 106) };
    let bytes = read_or_write("cnc_page_v106.curvyo", build_v106);
    assert_eq!(read_manifest(&bytes)["format_version"], 106);
    let d = unpack(105, &bytes).unwrap();
    let page = material_page(&d);
    let stored = &page.process_values[COPY];
    assert_eq!(stored["name"], "Test MDF");
    assert_eq!(stored["cutting_m_min"], json!([250, 500]));
    assert_eq!(stored["fz_mm"], json!([0.05, 0.6]));
    assert_eq!(page.process_values["x.curvyo.cnc.safe_range"], 35);
    assert_eq!(page.profile.as_ref().unwrap()["spindle_min_rpm"], 2000);
    let (s, view) = opened(&bytes);
    assert_eq!(view["notice"], Value::Null);
    let n = &view["operations"][0]["numbers"];
    // Flat 6 mm, 1 flute at the operation's own 50 %: 375 m/min is 19,894 rpm on a 6 mm cutter.
    assert_eq!(
        (
            n["rpm"].clone(),
            n["feedLine"].clone(),
            n["safeRange"].clone(),
            n["safeRangeOwn"].clone()
        ),
        (json!(19_894), json!("Material"), json!(50), json!(true))
    );
    let tool = view["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["numbers"]["flute_form"] == "downcut")
        .unwrap();
    assert_eq!(tool["numbers"]["centre_cutting"], false);
    assert_eq!(
        tool["line2"],
        "1 flute, downcut, no centre cut · 800 mm/min · 12,000 rpm · 1 mm down"
    );
    let material = view["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Test MDF")
        .unwrap();
    assert_eq!(material["line2"], "Not in your library");
    let gcode = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(gcode.contains("S19894"), "{gcode}");
    let again = unpack(106, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(d.manufacturings())
    );
}

#[test]
fn c20_the_damaged_v106_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("cnc_page_damaged_v106.curvyo", build_v106_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    // The copy is ignored (the page runs on its Default numbers), the form reads Straight, the
    // position 25.
    let n = &view["operations"][0]["numbers"];
    assert_eq!(
        (n["feedLine"].clone(), n["safeRange"].clone()),
        (json!("Default"), json!(50))
    );
    let tool = view["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["numbers"]["centre_cutting"] == false)
        .unwrap();
    assert!(
        tool["numbers"].get("flute_form").is_none(),
        "an unknown form reads Straight"
    );
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(
        picker["cncSafeRange"],
        Value::Null,
        "no CNC material runs on the damaged copy"
    );
    let again = unpack(107, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(108, &bytes).unwrap().manufacturings()),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_105_refuses_the_v106_goldens() {
    for (name, build) in [
        ("cnc_page_v106.curvyo", build_v106 as fn() -> Vec<u8>),
        ("cnc_page_damaged_v106.curvyo", build_v106_damaged),
    ] {
        let bytes = read_or_write(name, build);
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 105, "{name}: {version}");
    }
}

/// Criterion 10: the earlier goldens open with the numbers they had, no CNC material attached, and
/// a first save adds no material register.
#[test]
fn c10_every_earlier_golden_opens_unchanged_and_a_save_adds_no_material_copy() {
    let mut pages = 0;
    for name in [
        "cnc_page_v74",
        "cnc_page_v87",
        "cnc_page_v88",
        "cnc_page_v92",
        "cnc_page_v100",
    ] {
        let bytes = std::fs::read(fixture_path(&format!("{name}.curvyo"))).unwrap();
        let mut s = Session::open(110, &bytes).unwrap();
        let ids: Vec<String> = unpack(109, &bytes)
            .unwrap()
            .manufacturings()
            .into_iter()
            .filter(|m| m.process == CNC)
            .map(|m| m.page.unwrap().id)
            .collect();
        for id in ids {
            assert!(s.activate_page(&id));
            let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
            assert_eq!(view["notice"], Value::Null, "{name}");
            pages += 1;
        }
        let saved = unpack(111, &s.pack_for_save().unwrap()).unwrap();
        assert!(
            saved
                .manufacturings()
                .iter()
                .all(|m| !m.process_values.contains_key(COPY)),
            "{name}"
        );
    }
    assert!(pages >= 5, "{pages} pages");
}

/// Criterion 22 (CM9): a page on a starter stores only the copy with its `builtin-*` id (the
/// starter is never a record) and, reopened, runs on the live starter's numbers (MDF, Flat 3.175:
/// 10,000 rpm x 2 flutes x 0.025 mm = 500 mm/min).
#[test]
fn c22_a_page_on_a_starter_is_saved_with_its_copy_and_reopens_on_the_live_starter() {
    let mut s = Session::new(103);
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let origin = material_page_origin(&s);
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(origin.0 + 20.0, origin.1 + 20.0), false);
    s.pointer_up(Point::new(origin.0 + 70.0, origin.1 + 50.0), false, false);
    s.press_cnc_profile("outside", false).unwrap();
    assert!(s.use_cnc_material("MDF", "builtin-mdf"));
    let bytes = s.pack_for_save().unwrap();
    let d = unpack(104, &bytes).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .unwrap();
    assert_eq!(page.process_values[COPY]["id"], "builtin-mdf");
    let mut reopened = Session::open(105, &bytes).unwrap();
    assert!(reopened.activate_page(&page.page.unwrap().id));
    let view: Value = serde_json::from_str(&reopened.cnc_view_json()).unwrap();
    assert_eq!(
        view["operations"][0]["numbers"]["feed_mm_min"], 500.0,
        "{view}"
    );
}

/// The origin of the first CNC page.
fn material_page_origin(s: &Session) -> (f64, f64) {
    let d = unpack(106, &s.pack("0.1.0").unwrap()).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .unwrap();
    let o = m.page.unwrap().origin;
    (o.x, o.y)
}
