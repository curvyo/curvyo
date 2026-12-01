//! Session tests of `specs/0160-embroidery` slice 8: the Fabrics tab's rows and commands with
//! their undo steps, the page's Fabric pick, overrides and Reset to fabric, the live edit, the
//! missing fabric and the laser library skipping fabric records.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point, RectBounds};
use serde_json::{Value, json};

use super::super::Session;

const OWN: &str =
    include_str!("../../../../curvyo-embroidery-core/tests/fixtures/fabrics/own_every_field.json");
const OWN_ID: &str = "3f2a9c1e-7b4d-4e8a-9c0b-5d6e7f8a9b0c";

fn embroidery() -> Session {
    let mut s = Session::new(160_801);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn tab(s: &Session) -> Value {
    serde_json::from_str(&s.fabrics_view_json()).unwrap()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn assign(s: &mut Session, kind: &str, item: NodeId) -> NodeId {
    s.selection.set(&[item]);
    let id = s.press_embroidery_kind(kind, true).unwrap();
    s.selection.set(&[]);
    id
}

fn square(s: &mut Session, dx: f64) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    s.document.create_rect(RectBounds::from_corners(
        Point::new(c.x + dx - 10.0, c.y - 10.0),
        Point::new(c.x + dx + 10.0, c.y + 10.0),
    ))
}

/// A Satin column on two 40 mm rails 3 mm apart.
fn column(s: &mut Session) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let line = |s: &mut Session, y: f64, k: u64| {
        let anchors: Vec<NewAnchor> = [(-20.0, y), (20.0, y)]
            .iter()
            .zip(1..)
            .map(|(&(x, y), n)| {
                NewAnchor::corner(AnchorId::new(k, n), Point::new(c.x + x, c.y + 40.0 + y))
            })
            .collect();
        s.document.create_path(&anchors, false)
    };
    let (a, b) = (line(s, -1.5, 81), line(s, 1.5, 82));
    s.selection.set(&[a, b]);
    let _ = s.apply_combine();
    let rails = s.selection.ids()[0];
    assign(s, "satin_column", rails)
}

fn numbers(s: &Session, op: NodeId) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == json!(op))
        .unwrap()["numbers"]
        .clone()
}

fn row(s: &Session, op: NodeId) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == json!(op))
        .unwrap()
        .clone()
}

#[test]
fn c94_c96_the_tab_lists_six_built_ins_then_own_fabrics() {
    let mut s = embroidery();
    let names = |s: &Session| -> Vec<String> {
        tab(s)["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(&s),
        [
            "Woven cotton",
            "Knit (T-shirt)",
            "Denim",
            "Towel (terry)",
            "Felt",
            "Fleece"
        ]
    );
    assert_eq!(
        tab(&s)["rows"][1]["line2"],
        "Cut-away · fill 0.40 mm · satin 0.40 mm"
    );
    let id = s.add_fabric("Silk", [1; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Add fabric");
    assert_eq!(
        tab(&s)["rows"][6]["values"]["fill_density_mm"],
        0.4,
        "Woven cotton's"
    );
    let copy = s.duplicate_fabric("knit", [2; 16]).unwrap();
    assert_eq!(undo_name(&mut s), "Duplicate fabric");
    assert_eq!(names(&s)[6..], ["Silk", "Knit (T-shirt) copy"]);
    assert_eq!(
        s.rename_fabric("knit", "Mine"),
        Err(String::new()),
        "built-ins are read-only"
    );
    assert_eq!(s.rename_fabric(&id, "Raw silk"), Ok(true));
    assert_eq!(undo_name(&mut s), "Rename fabric");
    assert!(s.delete_fabric(&copy));
    assert_eq!(undo_name(&mut s), "Delete fabric");
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let ops: Vec<&str> = writes
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["op"].as_str().unwrap())
        .collect();
    assert_eq!(ops, ["write", "write", "write", "remove"]);
    let _ = s.undo();
    assert_eq!(names(&s).len(), 8, "undo brings the copy back");
}

/// Criterion 95: each edit of an own fabric is one step "Edit fabric"; its undo writes the
/// record back; a value out of range gives the field message.
#[test]
fn c95_an_edit_is_one_step_and_its_undo_writes_the_record_back() {
    let mut s = embroidery();
    let id = s.add_fabric("Silk", [1; 16]).unwrap();
    assert_eq!(
        s.edit_fabric(&id, "fill_density_mm", "3"),
        Err("Fill density is 0.10 to 2.00 mm.".to_owned())
    );
    assert_eq!(s.edit_fabric(&id, "fill_density_mm", "0.3"), Ok(true));
    assert_eq!(s.edit_fabric(&id, "stabiliser", "wash_away"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit fabric");
    let _ = s.take_material_writes_json();
    let _ = s.undo();
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    assert!(
        writes[0]["text"]
            .as_str()
            .unwrap()
            .contains("\"stabiliser\": \"tear_away\"")
    );
    assert_eq!(tab(&s)["rows"][6]["values"]["fill_density_mm"], 0.3);
}

/// Criterion 97's test: Knit on a page with a Tatami and a Satin column sets their numbers in
/// one step; one undo restores every value; No fabric shows the own values again.
#[test]
fn c97_knit_sets_every_value_in_one_step_and_no_fabric_restores_them() {
    let mut s = embroidery();
    let sq = square(&mut s, 0.0);
    let tatami = assign(&mut s, "tatami", sq);
    let column = column(&mut s);
    let before = (numbers(&s, tatami), numbers(&s, column));
    assert_eq!(
        view(&s)["fabric"]["chosen"],
        Value::Null,
        "No fabric by default"
    );
    assert!(s.use_fabric("knit"));
    assert_eq!(undo_name(&mut s), "Use fabric");
    let t = numbers(&s, tatami);
    assert_eq!(
        (
            t["row_spacing_mm"].clone(),
            t["expand_mm"].clone(),
            t["underlay"].clone()
        ),
        (json!(0.4), json!(0.3), json!(true))
    );
    let c = numbers(&s, column);
    assert_eq!(c["zigzag_spacing_mm"], 0.4);
    assert_eq!(c["pull_comp_mm"], 0.3);
    assert_eq!(
        (c["centre_walk"].clone(), c["zigzag_underlay"].clone()),
        (json!(true), json!(true))
    );
    let _ = s.undo();
    assert_eq!((numbers(&s, tatami), numbers(&s, column)), before);
    assert!(s.use_fabric("knit"));
    assert!(s.use_fabric(""));
    assert_eq!(
        (numbers(&s, tatami), numbers(&s, column)),
        before,
        "No fabric"
    );
}

/// Criterion 98's test: a typed Row spacing is the Tatami's override, kept on Denim; the other
/// Tatami follows; Reset to fabric gives it the fabric's value in one step.
#[test]
fn c98_a_typed_value_is_an_override_and_reset_to_fabric_clears_it() {
    let mut s = embroidery();
    let a = square(&mut s, -30.0);
    let b = square(&mut s, 30.0);
    let first = assign(&mut s, "tatami", a);
    let second = assign(&mut s, "tatami", b);
    assert!(s.use_fabric("knit"));
    assert_eq!(
        s.edit_embroidery_setting(first, "row_spacing_mm", "0.3"),
        Ok(true)
    );
    assert_eq!(row(&s, first)["fabric"]["typed"], json!(["row_spacing_mm"]));
    assert_eq!(row(&s, first)["fabric"]["values"]["row_spacing_mm"], 0.4);
    assert_eq!(row(&s, first)["line3"], "0°, 0.3 mm typed, 3 mm, underlay");
    assert!(s.use_fabric("denim"));
    assert_eq!(numbers(&s, first)["row_spacing_mm"], 0.3);
    assert_eq!(numbers(&s, second)["row_spacing_mm"], 0.4);
    assert_eq!(numbers(&s, first)["expand_mm"], 0.2, "Denim's");
    assert_eq!(
        s.edit_embroidery_setting(first, "reset_to_fabric", ""),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Reset to fabric");
    assert_eq!(numbers(&s, first)["row_spacing_mm"], 0.4);
    assert_eq!(row(&s, first)["fabric"]["typed"], json!([]));
    assert_eq!(row(&s, first)["line3"], "0°, 0.4 mm, 3 mm, underlay");
}

/// Criterion 98: editing an own fabric changes the page in the same frame, regenerating the
/// stitches; criterion 99's line heads the output.
#[test]
fn c98_c99_an_edit_of_the_used_fabric_is_live_and_the_output_names_it() {
    let mut s = embroidery();
    let sq = square(&mut s, 0.0);
    let tatami = assign(&mut s, "tatami", sq);
    let id = s.duplicate_fabric("knit", [4; 16]).unwrap();
    assert!(s.use_fabric(&id));
    assert_eq!(
        view(&s)["fabric"]["chosen"]["line"],
        "Fabric: Knit (T-shirt) copy. Cut-away stabiliser."
    );
    let _ = s.embroidery_view_json();
    let _ = s.stitch_regenerations_for_tests();
    assert_eq!(s.edit_fabric(&id, "fill_density_mm", "0.5"), Ok(true));
    assert_eq!(numbers(&s, tatami)["row_spacing_mm"], 0.5);
    assert!(s.stitch_regenerations_for_tests() > 0, "regenerated");
    assert_eq!(s.edit_fabric(&id, "topping", "true"), Ok(true));
    assert_eq!(
        view(&s)["fabric"]["chosen"]["line"],
        "Fabric: Knit (T-shirt) copy. Cut-away stabiliser, topping."
    );
}

/// Criterion 100: a deleted fabric leaves the page on the values last seen with the stored
/// state; Save to library makes it an own fabric again in one step.
#[test]
fn c100_a_missing_fabric_keeps_its_values_and_saves_back() {
    let mut s = embroidery();
    let sq = square(&mut s, 0.0);
    let tatami = assign(&mut s, "tatami", sq);
    let id = s.duplicate_fabric("knit", [5; 16]).unwrap();
    assert_eq!(s.edit_fabric(&id, "fill_density_mm", "0.6"), Ok(true));
    assert!(s.use_fabric(&id));
    assert!(s.delete_fabric(&id));
    let chosen = view(&s)["fabric"]["chosen"].clone();
    assert_eq!(chosen["missing"], true);
    assert_eq!(chosen["name"], "Knit (T-shirt) copy");
    assert_eq!(numbers(&s, tatami)["row_spacing_mm"], 0.6, "nothing resewn");
    let options = view(&s)["fabric"]["options"].as_array().unwrap().len();
    assert_eq!(options, 6, "the deleted one is not offered");
    assert!(s.save_fabric_to_library());
    assert_eq!(undo_name(&mut s), "Save fabric to library");
    assert_eq!(view(&s)["fabric"]["chosen"]["missing"], false);
}

/// Criterion 101 and `0159` L1: a fabric record in `materials/` is never a laser material, a
/// damaged one is listed once and not offered.
#[test]
fn c101_records_load_beside_laser_materials_and_damage_is_listed() {
    let mut s = embroidery();
    let damaged_id = "4f2a9c1e-7b4d-4e8a-9c0b-5d6e7f8a9b0c";
    let damaged = OWN.replace(OWN_ID, damaged_id).replace("0.35", "0");
    s.load_materials(
        &[
            (format!("{OWN_ID}.json"), OWN.to_owned()),
            (format!("{damaged_id}.json"), damaged),
        ],
        None,
    );
    assert!(
        s.materials().listed().is_empty(),
        "the laser library skips them"
    );
    assert_eq!(s.materials().load_notices(), [] as [String; 0]);
    let rows = tab(&s)["rows"].clone();
    assert_eq!(rows[6]["name"], "Stretch velvet");
    assert_eq!(rows[7]["name"], "Damaged fabric");
    assert_eq!(rows[7]["line2"], "Fill density is 0.10 to 2.00 mm.");
    assert_eq!(view(&s)["fabric"]["options"].as_array().unwrap().len(), 7);
    let items = s.library_items();
    assert!(items.iter().any(|(_, id, _)| id == OWN_ID));
}

/// The save refresh: the page's values last seen follow the library without a step.
#[test]
fn em24_the_values_last_seen_follow_an_edit_without_a_step() {
    let mut s = embroidery();
    let id = s.duplicate_fabric("felt", [6; 16]).unwrap();
    assert!(s.use_fabric(&id));
    let steps = s.undo_len();
    assert_eq!(s.edit_fabric(&id, "satin_density_mm", "0.7"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1, "only the edit is a step");
    let m = s
        .document
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .unwrap();
    assert_eq!(
        m.process_values["x.curvyo.embroidery.fabric"]["values"]["satin_density_mm"],
        0.7
    );
}

/// UX 22.1 and `0159` L3: own fabrics move by Up, Down and drag in the shared
/// `material-order.json`; the laser materials keep their positions, and a later laser move keeps
/// the fabrics'.
#[test]
fn l3_own_fabrics_reorder_in_the_shared_order_file() {
    let mut s = embroidery();
    let laser_id = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";
    let laser_two = "6d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";
    let laser = |id: &str, name: &str| {
        curvyo_laser_core::library::write_record(&curvyo_laser_core::library::Material {
            id: id.to_owned(),
            modified: 1,
            name: name.to_owned(),
            thickness: curvyo_laser_core::settings::Thickness::from_mm(3.0).unwrap(),
            lasers: Vec::new(),
            tests: Vec::new(),
            history: Vec::new(),
        })
    };
    let second = "4f2a9c1e-7b4d-4e8a-9c0b-5d6e7f8a9b0c";
    let order = curvyo_laser_core::library::write_order(&[
        laser_id.to_owned(),
        OWN_ID.to_owned(),
        laser_two.to_owned(),
        second.to_owned(),
    ]);
    s.load_materials(
        &[
            (format!("{OWN_ID}.json"), OWN.to_owned()),
            (
                format!("{second}.json"),
                OWN.replace(OWN_ID, second)
                    .replace("Stretch velvet", "Jersey"),
            ),
            (format!("{laser_id}.json"), laser(laser_id, "Birch")),
            (format!("{laser_two}.json"), laser(laser_two, "Oak")),
        ],
        Some(&order),
    );
    let names = |s: &Session| -> Vec<String> {
        tab(s)["rows"].as_array().unwrap()[6..]
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&s), ["Stretch velvet", "Jersey"]);
    let _ = s.take_material_writes_json();
    assert!(s.move_fabric(second, 0), "Up");
    assert_eq!(names(&s), ["Jersey", "Stretch velvet"]);
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let text = writes[0]["text"].as_str().unwrap();
    assert_eq!(
        curvyo_laser_core::library::read_order(text),
        [laser_id, second, laser_two, OWN_ID],
        "the laser ids keep their positions"
    );
    assert!(!s.move_fabric(second, 0), "already first");
    assert!(s.move_material(laser_two, 0));
    let writes: Value = serde_json::from_str(&s.take_material_writes_json()).unwrap();
    let text = writes[0]["text"].as_str().unwrap();
    assert_eq!(
        curvyo_laser_core::library::read_order(text),
        [laser_two, second, laser_id, OWN_ID],
        "a laser move keeps the fabrics' positions"
    );
    assert_eq!(names(&s), ["Jersey", "Stretch velvet"]);
    let page = view(&s);
    let options: Vec<&str> = page["fabric"]["options"].as_array().unwrap()[6..]
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect();
    assert_eq!(options, ["Jersey", "Stretch velvet"], "the pick follows");
}
