//! Format 74 (`specs/0161-cnc-output` criterion 20, `adrs.md` CN2): the goldens
//! `cnc_page_v74.curvyo` and `cnc_page_damaged_v74.curvyo`, written by the stock build of the
//! branch. The first stores a CNC page's process, profile copy, its stock (a fixture this build
//! ignores since the customer revision of 2026-11-28), tool list and its Profile outside and
//! inside operations, and reads them back unchanged; the damaged one (tool diameter 0) reads as
//! the defaults with a notice and is not rewritten; a build of format 73 refuses both. Since
//! format 78 they are the "file of the format before opens unchanged" test and are not rewritten.
//!
//! Format 78 (slice 3, criterion 46): `cnc_page_v78.curvyo` adds a Pocket, a Drill and a drill
//! tool; its damaged variant holds Step-over 0 % and a Peck larger than the Depth, each read as
//! its default with a notice. Since format 79 the v78 goldens are a format before too and are no
//! longer rewritten.
//!
//! Format 81 (slice 4, criterion 59): `cnc_page_v81.curvyo` is the v78 design with a V-bit and a
//! ball end mill, Profile 1 with Count 2 and an own tab on its item, and a V-carve; its damaged
//! variant holds a tab Height above the Depth, a V-bit Angle 0 and an own tab at a fraction
//! outside 0 to 1, read as defaults or as the item running nothing, with a notice. The v78
//! goldens are then the format before. Since format 82 the v81 goldens are a format before too
//! and are no longer rewritten.
//!
//! Format 87 (slice 5, criterion 69): `cnc_page_v87.curvyo` is the v81 page on "MDF" with
//! Profile 1 on a renamed own tool "Upcut 6" whose Feeds table has an MDF row, stored as the
//! page's copy (the tool is not in the library the golden opens with); its damaged variant holds
//! a Feeds row with Feed 0 and an operation that names an unknown tool without a copy, read as
//! the row left out and the built-in Flat 3.175 mm with a notice. The v81 goldens are then the
//! format before. Since format 88 the v87 goldens are a format before too and are no longer
//! rewritten.
//!
//! Format 88 (slice 6, criterion 82): `cnc_page_v88.curvyo` is the v87 page (several tools) with
//! Group by tool on, the Drill's tool dragged first and Probe on in the page's profile copy; its
//! damaged variant holds a Tool order naming an unknown tool and Plate thickness -1 mm, read as
//! the tool dropped and the default plate with a notice. The v87 goldens are then the format
//! before. `CURVYO_WRITE_FIXTURES=1` rewrites the two v88 goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, unpack};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn cnc_page(d: &Document) -> curvyo_document_core::Page {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .and_then(|m| m.page)
        .unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(5, bytes).unwrap();
    let page = cnc_page(&unpack(6, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

#[test]
fn the_golden_reads_back_its_page_tools_and_operations() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = std::fs::read(fixture_path("cnc_page_v74.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["profile"]["name"], "Generic GRBL router");
    assert!(
        view.get("stock").is_none(),
        "the old stock fixture is not read"
    );
    assert_eq!(view["tools"][0]["name"], "Flat 3.175 mm");
    assert!(
        project(&view).is_empty(),
        "a slice 1 page without a tool list stores no copy"
    );
    let ops: Vec<(&str, &str, &str)> = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            (
                op["name"].as_str().unwrap(),
                op["numbers"]["side"].as_str().unwrap(),
                op["numbers"]["direction"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ops,
        [
            ("Profile 1", "outside", "climb"),
            ("Profile 2", "inside", "conventional")
        ]
    );
    assert_eq!(view["operations"][0]["numbers"]["depth_mm"], 6.0);
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(7, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(8, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn the_damaged_golden_reads_the_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("cnc_page_damaged_v74.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(
        project(&view)[0]["numbers"]["diameter_mm"],
        3.175,
        "the default diameter"
    );
    assert_eq!(
        view["operations"][0]["numbers"]["depth_mm"], 25.0,
        "a depth within the Z travel reads as stored"
    );
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(9, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(10, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_73_refuses_the_goldens() {
    for name in ["cnc_page_v74.curvyo", "cnc_page_damaged_v74.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let manifest = read_manifest(&bytes);
        assert_eq!(manifest["format_version"], 74, "{name}");
        assert!(manifest["format_version"].as_u64().unwrap() > 73);
    }
}

/// The `manifest.json` of a project file.
fn read_manifest(bytes: &[u8]) -> Value {
    let reader = std::io::Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(reader).unwrap();
    let file = zip.by_name("manifest.json").unwrap();
    serde_json::from_reader(file).unwrap()
}

fn rows(view: &Value) -> Vec<(String, String)> {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            (
                op["name"].as_str().unwrap().to_owned(),
                op["line3"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn the_v78_golden_reads_back_its_pocket_drill_and_drill_tool() {
    let bytes = std::fs::read(fixture_path("cnc_page_v78.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 78);
    let (s, view) = opened(&bytes);
    assert_eq!(
        rows(&view)[2..],
        [
            (
                "Pocket 1".to_owned(),
                // Since slice 6 (criterion 72): two tools, numbered on line 3.
                // "levels" since slice 13 (N59): "passes" means tool passes.
                "T1 · Flat 3.175 mm, 3 mm deep, 3 levels, 50 %".to_owned()
            ),
            (
                "Drill 1".to_owned(),
                "T2 · Drill 5 mm, 6 mm deep, peck 2 mm".to_owned()
            ),
        ]
    );
    assert_eq!(project(&view)[1]["name"], "Drill 5 mm");
    assert_eq!(project(&view)[1]["numbers"]["kind"], "drill");
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(14, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(15, &bytes).unwrap().manufacturings()
    );
    let m = again.manufacturings()[0].id;
    let kinds: Vec<Option<String>> = again
        .operations(m)
        .unwrap()
        .into_iter()
        .map(|op| op.kind)
        .collect();
    assert!(
        kinds.contains(&Some("pocket".to_owned())) && kinds.contains(&Some("drill".to_owned()))
    );
}

#[test]
fn the_damaged_v78_golden_reads_step_over_and_peck_as_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("cnc_page_damaged_v78.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["operations"][2]["numbers"]["step_over_pct"], 40.0);
    assert_eq!(view["operations"][3]["numbers"]["peck_mm"], 1.0);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(16, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(17, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
    let ops = |d: &Document| {
        d.operations(d.manufacturings()[0].id)
            .unwrap()
            .into_iter()
            .map(|op| op.options)
            .collect::<Vec<_>>()
    };
    assert_eq!(ops(&again), ops(&unpack(18, &bytes).unwrap()));
}

#[test]
fn a_build_of_format_77_refuses_the_v78_goldens() {
    for name in ["cnc_page_v78.curvyo", "cnc_page_damaged_v78.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 77, "{name}: {version}");
    }
}

#[test]
fn c59_the_v81_golden_reads_back_its_tabs_own_tab_v_carve_and_tools() {
    let bytes = std::fs::read(fixture_path("cnc_page_v81.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 81);
    let (s, view) = opened(&bytes);
    let profile = &view["operations"][0]["numbers"];
    assert_eq!(
        (&profile["tab_count"], &profile["tab_width_mm"]),
        (&json!(2), &json!(6.0))
    );
    let carve = &view["operations"][4];
    assert_eq!(carve["kind"], "vcarve");
    // Since slice 6 (criterion 72) a page of several tools numbers them on line 3.
    let line3 = carve["line3"].as_str().unwrap();
    assert!(
        line3.starts_with('T') && line3.ends_with(" · V 60° 12.7 mm, max 4 mm"),
        "{line3}"
    );
    assert_eq!(project(&view)[2]["name"], "V 60° 12.7 mm");
    assert_eq!(project(&view)[3]["name"], "Ball 3.175 mm");
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(32, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(33, &bytes).unwrap().manufacturings()
    );
    let m = again.manufacturings()[0].id;
    let tabs = again
        .operation_tabs(again.operations(m).unwrap()[0].id)
        .unwrap();
    assert_eq!(tabs.len(), 1, "the own tab is kept");
}

#[test]
fn c59_the_damaged_v81_golden_reads_defaults_and_runs_nothing_for_the_bad_own_tab() {
    let bytes = std::fs::read(fixture_path("cnc_page_damaged_v81.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["operations"][0]["numbers"]["tab_height_mm"], 1.5);
    assert_eq!(project(&view)[2]["numbers"]["angle_deg"], 90);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(34, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(35, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_80_refuses_the_v81_goldens() {
    for name in ["cnc_page_v81.curvyo", "cnc_page_damaged_v81.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 80, "{name}: {version}");
    }
}

/// The rows of the Tools tab's "In this project": a page's stored tools since slice 5
/// (criterion 65; a slice 4 page's tools read as stored tools).
fn project(view: &Value) -> Vec<Value> {
    view["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["section"] == "project")
        .cloned()
        .collect()
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

/// The id of "Upcut 6" in the v87 golden.
const UPCUT: &str = "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";

#[test]
fn c69_the_v87_golden_reads_back_its_material_and_stored_tool() {
    let bytes = std::fs::read(fixture_path("cnc_page_v87.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 87);
    let (s, view) = opened(&bytes);
    let copy = project(&view)
        .into_iter()
        .find(|t| t["id"] == UPCUT)
        .unwrap();
    assert_eq!(copy["name"], "Upcut 6");
    assert_eq!(
        copy["feeds"][0],
        json!({"material": "MDF", "feed_mm_min": 1200.0, "plunge_mm_min": 300.0, "rpm": 12000, "step_down_mm": 1.0})
    );
    assert_eq!(view["operations"][0]["numbers"]["tool"], UPCUT);
    assert_eq!(view["operations"][0]["numbers"]["feed_mm_min"], 1200.0);
    assert_eq!(view["notice"], Value::Null);
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    assert_eq!(picker["cncMaterial"]["value"], "MDF");
    let again = unpack(72, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(73, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c69_the_damaged_v87_golden_reads_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("cnc_page_damaged_v87.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    let copy = project(&view)
        .into_iter()
        .find(|t| t["id"] == UPCUT)
        .unwrap();
    assert_eq!(copy["feeds"], json!([]), "the bad row is left out");
    assert_eq!(
        view["operations"][1]["numbers"]["tool"],
        "builtin-flat-3-175"
    );
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(s.undo_len(), 0, "nothing is rewritten on read");
}

#[test]
fn a_build_of_format_86_refuses_the_v87_goldens() {
    for name in ["cnc_page_v87.curvyo", "cnc_page_damaged_v87.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 86, "{name}: {version}");
    }
}

/// The unknown tool of the damaged v88 golden's Tool order.
const UNKNOWN: &str = "7e2d3b5f-0c4e-4d2b-9f3a-1b2c3d4e5f6a";

/// The v87 page with Group by tool on, the drill dragged first and Probe on in the page's copy.
fn build_v88() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v87.curvyo")).unwrap();
    let (mut s, _) = opened(&bytes);
    assert!(s.set_cnc_group_by_tool(true));
    let tools = &serde_json::to_value(s.output_group_view().unwrap()).unwrap()["tools"];
    let drill = tools["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "drill")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(s.move_cnc_tool(&drill, 0));
    let d = unpack(80, &s.pack("0.1.0").unwrap()).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .unwrap();
    let mut copy = m.profile.clone().unwrap();
    copy.insert("probe".into(), json!(true));
    write_copy_map(&d, m.id, &copy);
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

/// Writes the page's profile copy map as stored, its size and anchor kept.
fn write_copy_map(
    d: &Document,
    m: curvyo_document_core::NodeId,
    copy: &serde_json::Map<String, Value>,
) {
    use curvyo_document_core::{PageAnchor, PageContents, PageCorner, ProfileChange};
    let size = cnc_page(d).size;
    let anchor = PageAnchor::Corner(PageCorner {
        right: false,
        bottom: true,
    });
    d.set_manufacturing_profile(
        m,
        copy,
        size,
        anchor,
        ProfileChange::Reset,
        &PageContents::default(),
    )
    .unwrap();
}

/// The v88 golden with an unknown tool in the Tool order and Plate thickness -1 mm.
fn build_v88_damaged() -> Vec<u8> {
    let d = unpack(81, &read_or_write("cnc_page_v88.curvyo", build_v88)).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .unwrap();
    let mut order = m.process_values["x.curvyo.cnc.tool_order"].clone();
    order.as_array_mut().unwrap().insert(0, json!(UNKNOWN));
    d.set_process_register(m.id, "tool_order", Some(&order), "t")
        .unwrap();
    let mut copy = m.profile.clone().unwrap();
    copy.insert("probe_plate_mm".into(), json!(-1.0));
    write_copy_map(&d, m.id, &copy);
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

/// The G-code of the active page.
fn gcode(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

#[test]
fn c82_the_v88_golden_reads_back_its_grouping_order_and_probe() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("cnc_page_v88.curvyo", build_v88);
    assert_eq!(read_manifest(&bytes)["format_version"], 88);
    let (s, view) = opened(&bytes);
    assert_eq!(view["notice"], Value::Null);
    let tools = &serde_json::to_value(s.output_group_view().unwrap()).unwrap()["tools"];
    assert_eq!(tools["group"], true);
    assert_eq!(tools["rows"][0]["kind"], "drill", "the drill runs first");
    assert_eq!(tools["stick_out"], Value::Null, "Probe on");
    let text = gcode(&s);
    assert!(
        text.contains("G91 G38.2 Z-25 F50"),
        "the probe runs at each change"
    );
    let again = unpack(82, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(83, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c82_the_damaged_v88_golden_drops_the_unknown_tool_and_reads_the_default_plate() {
    let bytes = read_or_write("cnc_page_damaged_v88.curvyo", build_v88_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let tools = &serde_json::to_value(s.output_group_view().unwrap()).unwrap()["tools"];
    assert!(
        tools["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["id"] != UNKNOWN)
    );
    assert_eq!(tools["rows"][0]["kind"], "drill", "the stored order holds");
    assert!(gcode(&s).contains("G10 L20 P0 Z10\n"), "the default plate");
    assert_eq!(s.undo_len(), 0, "nothing is rewritten on read");
}

#[test]
fn a_build_of_format_87_refuses_the_v88_goldens() {
    for name in ["cnc_page_v88.curvyo", "cnc_page_damaged_v88.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 87, "{name}: {version}");
    }
}
