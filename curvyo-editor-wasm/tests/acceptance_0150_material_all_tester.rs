//! Tester acceptance cases for `specs/0150-operation-always-has-numbers`, criteria 30 to 34
//! (amendment 2026-12-07, "Material for all operations"), through the public session. Written from
//! the specification and ADR notes 9 to 14 and UX notes section 12 before the implementation was
//! read: one pick sets the material on every operation of the page in one undo step (31, 32),
//! the value shows Mixed, the one name or "Own numbers" (33), and the choice is the page's default
//! for later operations (34). Criterion 35 offers alternatives B and C of Frage 566, which were not
//! chosen, so it has no test here. Black box.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::float_cmp,
    missing_docs
)]

use curvyo_document_core::{
    Direction, Document, DocumentSize, NewOperation, NewOutputPage, NodeId, Point, RectBounds, pack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const LASER: &str = "curvyo.laser";
const BIRCH: &str = "22222222-2222-4222-8222-222222222222";
const CARD: &str = "11111111-1111-4111-8111-111111111111";

/// A material record of format 2 for Generic laser; `sets` maps a kind to its numbers.
#[allow(clippy::needless_pass_by_value)]
fn record_text(id: &str, name: &str, sets: Value) -> String {
    let mut with_sources = serde_json::Map::new();
    for (kind, set) in sets.as_object().unwrap() {
        let mut s = set.as_object().unwrap().clone();
        if kind == "engrave" {
            s.insert("interval_mm".into(), json!(0.1));
        }
        s.insert("source".into(), json!("typed"));
        with_sources.insert(kind.clone(), Value::Object(s));
    }
    serde_json::to_string_pretty(&json!({
        "format_version": 2, "id": id, "kind": "laser", "modified": 1_762_948_800_000_u64,
        "name": name, "thickness_mm": 3.0,
        "lasers": [{"machine": {"id": "generic-laser", "name": "Generic laser"},
            "sets": with_sources}],
        "tests": [], "history": []
    }))
    .unwrap()
}

/// Birch has a Cut and an Engrave set; Card has a Cut set only, so Card cannot take an Engrave.
fn materials() -> Vec<(String, String)> {
    vec![
        (
            format!("{BIRCH}.json"),
            record_text(
                BIRCH,
                "Birch",
                json!({
                    "cut": {"power_pct": 60.0, "speed_mm_min": 300, "passes": 2},
                    "engrave": {"power_pct": 25.0, "speed_mm_min": 2000, "passes": 1}
                }),
            ),
        ),
        (
            format!("{CARD}.json"),
            record_text(
                CARD,
                "Card",
                json!({"cut": {"power_pct": 40.0, "speed_mm_min": 900, "passes": 1}}),
            ),
        ),
    ]
}

/// A laser page of Generic laser with one rectangle and one operation per kind in `kinds`.
fn fresh(kinds: &[&str]) -> (Session, NodeId, Vec<NodeId>) {
    let d = Document::new(1);
    let made = d
        .add_output_page(NewOutputPage {
            process: LASER,
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let page = d.pages().into_iter().find(|p| p.id == made.id).unwrap();
    let r = d.create_rect(RectBounds::from_corners(
        Point::new(page.origin.x + 10.0, page.origin.y + 10.0),
        Point::new(page.origin.x + 30.0, page.origin.y + 20.0),
    ));
    let m = made.kind.manufacturing().unwrap();
    let ids = kinds
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            let name = format!("{kind} {}", i + 1);
            d.add_operation(
                m,
                &NewOperation {
                    kind,
                    name: &name,
                    settings: None,
                },
                i,
                &[vec![r]],
            )
            .unwrap()
        })
        .collect();
    let mut s = Session::open(3, &pack(&d, "0150-material-all-tester").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.load_materials(&materials(), None);
    assert!(s.activate_page(&made.id));
    let at = Point::new(page.origin.x + 20.0, page.origin.y + 10.0);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    s.wipe_history();
    (s, m, ids)
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.operations_view_json()).unwrap()
}

fn row(s: &Session, id: NodeId) -> Value {
    let want = serde_json::to_value(id).unwrap();
    view(s)["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == want)
        .cloned()
        .unwrap()
}

/// The main numbers of `id` as (power percent, speed mm/min, passes) from its row.
fn main_numbers(s: &Session, id: NodeId) -> (f64, u64, u64) {
    let run = &row(s, id)["settings"]["sets"][0]["run"];
    (
        run["power_pct"].as_f64().unwrap(),
        run["speed_mm_min"].as_u64().unwrap(),
        run["passes"].as_u64().unwrap(),
    )
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

const BIRCH_CUT: (f64, u64, u64) = (60.0, 300, 2);
const BIRCH_ENGRAVE: (f64, u64, u64) = (25.0, 2000, 1);
const OWN_CUT: (f64, u64, u64) = (10.0, 1_000, 1);
const OWN_ENGRAVE: (f64, u64, u64) = (10.0, 1_000, 1);

// ---- criterion 30: the pick is in the Operations tab ------------------------------------------

#[test]
fn c30_the_operations_tab_of_a_laser_page_has_the_material_for_all_pick() {
    let (s, _, _) = fresh(&["cut"]);
    let pick = &view(&s)["all_material"];
    assert!(
        pick.is_object(),
        "the pick is part of the Operations tab view: {pick}"
    );
    assert!(pick["disabled"].is_array());
}

// ---- criterion 31: one step, every operation that can take the material -----------------------

#[test]
fn c31_use_material_for_all_sets_every_operation_in_one_undo_step_and_undo_restores_all() {
    let (mut s, _, ops) = fresh(&["cut", "engrave", "cut"]);
    let before = s.undo_len();
    assert!(s.use_material_on_all(Some(BIRCH)));
    assert_eq!(s.undo_len(), before + 1, "exactly one undo step");
    assert_eq!(undo_name(&mut s), "Use material for all operations");
    assert_eq!(
        main_numbers(&s, ops[0]),
        BIRCH_CUT,
        "cut takes Birch's cut set"
    );
    assert_eq!(
        main_numbers(&s, ops[1]),
        BIRCH_ENGRAVE,
        "engrave takes Birch's engrave set"
    );
    assert_eq!(main_numbers(&s, ops[2]), BIRCH_CUT);
    assert_ne!(
        row(&s, ops[0])["settings"]["state"],
        "own",
        "linked to Birch"
    );

    s.undo();
    assert_eq!(
        main_numbers(&s, ops[0]),
        OWN_CUT,
        "Ctrl+Z restores the first operation"
    );
    assert_eq!(main_numbers(&s, ops[1]), OWN_ENGRAVE, "and the second");
    assert_eq!(main_numbers(&s, ops[2]), OWN_CUT, "and the third");
    assert_eq!(row(&s, ops[0])["settings"]["state"], "own");
    assert_eq!(
        s.undo_len(),
        before,
        "the undo consumed exactly the one step"
    );
}

#[test]
fn c31_picking_the_same_material_again_clears_typed_overrides_on_linked_operations() {
    let (mut s, _, ops) = fresh(&["cut", "engrave"]);
    assert!(s.use_material_on_all(Some(BIRCH)));
    assert_eq!(main_numbers(&s, ops[0]), BIRCH_CUT);
    assert_eq!(main_numbers(&s, ops[1]), BIRCH_ENGRAVE);
}

// ---- criterion 32: an operation without a set of its kind is left as it is --------------------

#[test]
fn c32_an_operation_whose_kind_the_material_lacks_keeps_its_numbers_and_the_others_take_it() {
    let (mut s, _, ops) = fresh(&["cut", "engrave"]);
    let engrave_before = main_numbers(&s, ops[1]);
    let before = s.undo_len();
    assert!(
        s.use_material_on_all(Some(CARD)),
        "the material is set on the cut"
    );
    assert_eq!(s.undo_len(), before + 1, "one step, not one per operation");
    assert_eq!(main_numbers(&s, ops[0]), (40.0, 900, 1), "Card's cut set");
    assert_eq!(
        main_numbers(&s, ops[1]),
        engrave_before,
        "Card has no engrave set: the operation keeps its numbers"
    );
    assert_eq!(row(&s, ops[1])["settings"]["state"], "own");
}

// ---- criterion 33: the value reads Mixed, the one name, or Own numbers ------------------------

#[test]
fn c33_the_pick_is_mixed_for_operations_with_different_materials() {
    let (mut s, _, ops) = fresh(&["cut", "engrave"]);
    assert!(s.use_material_on(&[ops[0]], BIRCH));
    let pick = &view(&s)["all_material"];
    assert_eq!(pick["mixed"], json!(true), "one linked, one own: Mixed");
    assert!(pick["id"].is_null(), "no single material is shown: {pick}");
}

#[test]
fn c33_the_pick_shows_the_one_material_when_all_operations_share_it() {
    let (mut s, _, _) = fresh(&["cut", "engrave"]);
    assert!(s.use_material_on_all(Some(BIRCH)));
    let pick = &view(&s)["all_material"];
    assert_eq!(pick["mixed"], json!(false), "all Birch: not Mixed");
    assert_eq!(pick["id"], json!(BIRCH), "the one material");
    assert_eq!(pick["name"], json!("Birch"), "and its name");
}

#[test]
fn c33_the_pick_shows_no_material_when_no_operation_is_linked() {
    let (s, _, _) = fresh(&["cut", "engrave"]);
    let pick = &view(&s)["all_material"];
    assert_eq!(pick["mixed"], json!(false));
    assert!(
        pick["id"].is_null(),
        "none linked: Own numbers, no id: {pick}"
    );
}

// ---- criterion 34: the choice is the page's default for later operations ---------------------

#[test]
fn c34_a_material_for_all_becomes_the_default_for_a_later_operation() {
    let (mut s, _, _) = fresh(&[]);
    s.use_material_on_all(Some(BIRCH));
    assert_eq!(
        view(&s)["all_material"]["id"],
        json!(BIRCH),
        "the pick shows the default with no operation"
    );
    let id = s
        .press_operation_kind("cut", false)
        .expect("a Cut is added");
    assert_eq!(
        main_numbers(&s, id),
        BIRCH_CUT,
        "the later Cut takes Birch, not the machine default"
    );
    assert_ne!(row(&s, id)["settings"]["state"], "own", "linked to Birch");
}

#[test]
fn c34_own_numbers_for_all_clears_the_default_for_later_operations() {
    let (mut s, _, _) = fresh(&[]);
    s.use_material_on_all(Some(BIRCH));
    s.use_material_on_all(None);
    let id = s
        .press_operation_kind("cut", false)
        .expect("a Cut is added");
    assert_eq!(main_numbers(&s, id), OWN_CUT, "the machine defaults again");
    assert_eq!(row(&s, id)["settings"]["state"], "own");
}

#[test]
fn c34_undo_of_the_default_pick_gives_back_no_default() {
    let (mut s, _, _) = fresh(&[]);
    s.use_material_on_all(Some(BIRCH));
    s.undo();
    let id = s
        .press_operation_kind("cut", false)
        .expect("a Cut is added");
    assert_eq!(
        main_numbers(&s, id),
        OWN_CUT,
        "the undo removed the default register too"
    );
}
