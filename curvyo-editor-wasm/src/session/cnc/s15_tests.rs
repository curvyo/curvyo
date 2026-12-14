//! Session tests of `specs/3q0n` slice 15 (S15-C1 to C3, C5 to C7, C9 to C11, ADR eaet): a
//! fixture's Height and its default, the toolpath check and its lines, Raise over fixtures in the
//! written file, the work offset, and the route check with a height. Names are `s15_cNN_...`.

use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const CNC: &str = "curvyo.cnc";
const LASER: &str = "curvyo.laser";

/// A CNC page with two outside profiles side by side (the page is 300 mm high; the rapid between
/// them runs along work Y 248.4 at Z 5).
fn page() -> Session {
    let mut s = Session::new(3_715_001);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let o = s.active_cnc().unwrap().page.origin;
    let rect = |s: &mut Session, x: f64| {
        s.document.create_rect(RectBounds::from_corners(
            Point::new(o.x + x, o.y + 20.0),
            Point::new(o.x + x + 40.0, o.y + 50.0),
        ))
    };
    let (a, b) = (rect(&mut s, 20.0), rect(&mut s, 100.0));
    s.selection.set(&[a]);
    s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[b]);
    s.press_cnc_profile("outside", true).unwrap();
    s.selection.set(&[]);
    s
}

/// A job fixture of `kind` placed at page-local (`x`, `y`); its id.
fn place(s: &mut Session, kind: &str, x: f64, y: f64) -> NodeId {
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture(kind));
    s.pointer_down(Point::new(o.x + x, o.y + y), false);
    s.pointer_up(Point::new(o.x + x, o.y + y), false, false);
    s.end_fixture_placement();
    let view: Value = serde_json::from_str(&s.fixtures_view_json()).unwrap();
    let id = view["job_fixtures"].as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    s.fixture_part_named(&id).unwrap()
}

fn row(s: &Session, id: NodeId) -> Value {
    let view: Value = serde_json::from_str(&s.fixtures_view_json()).unwrap();
    view["job_fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id.full_id())
        .cloned()
        .unwrap()
}

fn export(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn check_texts(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The work offset of a machine whose Z travel top is 10 mm above work zero.
fn known_offset(s: &mut Session) {
    s.set_cnc_work_offset(Some(vec![-100.0, -100.0, -10.0]));
}

#[test]
fn s15_c01_c02_a_height_starts_as_the_default_and_counts_as_unknown_until_typed_or_used() {
    let mut s = page();
    let clamp = place(&mut s, "clamp", 80.0, 51.6);
    let r = row(&s, clamp);
    assert_eq!(r["height"]["mm"], 20.0);
    assert_eq!(r["height"]["origin"], "default");
    // Nothing is stored for a default: the file lists no feature.
    assert!(!curvyo_document_core::used_features(&s.document).contains_key("cnc.fixture_height"));
    // "Use" makes the default the maker's own.
    assert!(s.use_fixture_height(clamp));
    let r = row(&s, clamp);
    assert_eq!(
        (r["height"]["mm"].clone(), r["height"]["origin"].clone()),
        (20.0.into(), "typed".into())
    );
    assert!(
        !s.use_fixture_height(clamp),
        "a typed height has nothing to use"
    );
    assert!(curvyo_document_core::used_features(&s.document).contains_key("cnc.fixture_height"));
    // Typing replaces it; outside 0 to 500 mm it is refused with the words.
    assert!(s.set_fixture_height(clamp, 12.34));
    assert_eq!(row(&s, clamp)["height"]["mm"], 12.3);
    assert!(!s.set_fixture_height(clamp, 501.0));
    assert_eq!(
        s.take_fixture_notice().as_deref(),
        Some("Between 0 and 500 mm")
    );
    assert!(!s.set_fixture_height(clamp, -1.0));
    // A holder has no default: "Not set".
    let holder = place(&mut s, "holder", 200.0, 200.0);
    assert_eq!(row(&s, holder)["height"]["origin"], "none");
    assert!(row(&s, holder)["height"]["mm"].is_null());
}

#[test]
fn s15_c03_a_laser_page_has_no_height() {
    let mut s = Session::new(3_715_002);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(LASER, None).unwrap();
    let o = s.active_page().origin;
    assert!(s.arm_job_fixture("clamp"));
    s.pointer_down(Point::new(o.x + 50.0, o.y + 50.0), false);
    s.pointer_up(Point::new(o.x + 50.0, o.y + 50.0), false, false);
    s.end_fixture_placement();
    let v: Value = serde_json::from_str(&s.fixtures_view_json()).unwrap();
    let r = &v["job_fixtures"][0];
    assert!(r["height"].is_null());
    let id = s.fixture_part_named(r["id"].as_str().unwrap()).unwrap();
    assert!(!s.set_fixture_height(id, 10.0));
    assert!(s.cnc_raise_over_fixtures().is_none());
}

#[test]
fn s15_c05_c10_a_rapid_across_a_fixture_is_listed_and_without_an_offset_nothing_is_called_clear() {
    let mut s = page();
    let pin = place(&mut s, "pin", 80.0, 51.6);
    assert!(s.set_fixture_height(pin, 15.0));
    assert!(s.set_cnc_raise_over_fixtures(false));
    // No work offset: not checked, and nothing says it is clear.
    let texts = check_texts(&s);
    assert!(
        texts
            .iter()
            .any(|t| t == "Fixtures not checked: no work offset known."),
        "{texts:?}"
    );
    assert!(!texts.iter().any(|t| t.contains("keep-out")));
    assert_eq!(view(&s)["workholding"]["line"], "Fixtures not checked");
    // With one: the rapid at Z 5 crosses a pin of 15 mm.
    known_offset(&mut s);
    let texts = check_texts(&s);
    assert!(
        texts
            .iter()
            .any(|t| t.ends_with(" enter a keep-out: Pin 1.")
                || t == "1 move enters a keep-out: Pin 1."),
        "{texts:?}"
    );
    assert!(
        view(&s)["workholding"]["line"]
            .as_str()
            .unwrap()
            .contains("keep-out")
    );
    // The job is still written (permit over refuse).
    assert!(s.cnc_export().is_some());
}

#[test]
fn s15_c06_a_cut_through_a_fixture_is_a_start_row_and_is_never_moved() {
    let mut s = page();
    let plain = export(&s);
    // A clamp over the first part's left edge, X 18.4 to 20 and Y 250 to 280 in work.
    let clamp = place(&mut s, "clamp", 20.0, 35.0);
    known_offset(&mut s);
    assert!(s.set_fixture_height(clamp, 30.0));
    let rows = view(&s)["workholding"]["rows"].clone();
    assert!(
        rows.as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().unwrap().starts_with("The toolpath enters Clamp")),
        "{rows}"
    );
    let written = export(&s);
    // Every cutting line is the one the page wrote before.
    let cuts = |t: &str| {
        t.lines()
            .filter(|l| l.starts_with("G1") || l.starts_with("G2") || l.starts_with("G3"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(cuts(&plain), cuts(&written));
}

#[test]
fn s15_c07_c09_raise_over_fixtures_lifts_only_the_rapid_and_a_page_without_one_is_unchanged() {
    let mut s = page();
    let plain = export(&s);
    assert_eq!(
        s.cnc_raise_over_fixtures(),
        None,
        "absent without a fixture"
    );
    let pin = place(&mut s, "pin", 80.0, 51.6);
    assert!(s.set_fixture_height(pin, 15.0));
    assert_eq!(
        s.cnc_raise_over_fixtures(),
        Some(true),
        "on by default for a page with a fixture"
    );
    let lifted = export(&s);
    assert_ne!(lifted, plain);
    // Top 15 plus the 5 mm above: Z 20; the cuts are the file's own.
    assert!(lifted.contains("G0 Z20"), "{lifted}");
    let cuts = |t: &str| {
        t.lines()
            .filter(|l| l.starts_with("G1") || l.starts_with("G2") || l.starts_with("G3"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(cuts(&plain), cuts(&lifted));
    // Off: today's file. Stored only because the maker changed it.
    assert!(s.set_cnc_raise_over_fixtures(false));
    assert_eq!(export(&s), plain);
    assert!(!s.set_cnc_raise_over_fixtures(false), "no change, no step");
    assert!(s.set_cnc_raise_over_fixtures(true));
    assert_eq!(export(&s), lifted);
    // A fixture no rapid crosses leaves the file as it was.
    assert!(s.document.delete_fixture(pin).is_ok());
    place(&mut s, "pin", 250.0, 150.0);
    assert_eq!(export(&s), plain);
}

#[test]
fn s15_c02_c07_a_default_height_lifts_to_the_top_of_the_z_travel_when_it_is_known() {
    let mut s = page();
    let plain = export(&s);
    place(&mut s, "pin", 80.0, 51.6);
    // Unknown height, no work offset: the top of the Z travel is not known, so nothing is guessed.
    assert_eq!(export(&s), plain);
    // With the offset the rapid goes to the top of the Z travel: 10 mm above work zero.
    known_offset(&mut s);
    assert!(export(&s).contains("G0 Z10"));
}

#[test]
fn s15_c11_the_route_uses_a_typed_height_and_never_trusts_a_default() {
    use super::changer_tests::{changer, describe, two_tool_page};
    let mut s = two_tool_page();
    describe(&mut s, Some(changer(2)), None);
    assert!(s.press_panel_tab("fixtures"));
    let pin = place(&mut s, "pin", 150.0, 150.0);
    let h = s.active_cnc().unwrap().page.size.height.as_mm();
    // The pin sits at work (150, h - 150); this offset puts it on the leg from pocket 1 to 2.
    let offset = vec![-260.0, -20.0 - (h - 150.0), -20.0];
    let flags = |s: &Session| -> (Vec<String>, Value) {
        let v: Value =
            serde_json::from_str(&s.cnc_tool_change_view_json(0, Some(offset.clone()))).unwrap();
        let checks = v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_owned())
            .collect();
        (checks, v["raise_to"].clone())
    };
    let (checks, raise) = flags(&s);
    assert!(
        checks
            .iter()
            .any(|c| c.ends_with("; its height is not known.")),
        "{checks:?}"
    );
    assert!(raise.is_null());
    // A typed 12 mm: top at machine Z -8, the safe Z -5 is less than 5 mm above it.
    assert!(s.set_fixture_height(pin, 12.0));
    let (checks, raise) = flags(&s);
    assert!(
        checks.iter().any(|c| c.ends_with(" below the safe Z.")),
        "{checks:?}"
    );
    assert_eq!(raise, serde_json::json!(-3.0));
    // 2 mm: top at -18, the safe Z clears it.
    assert!(s.set_fixture_height(pin, 2.0));
    let (checks, _) = flags(&s);
    assert!(checks.is_empty(), "{checks:?}");
}

/// How many vertices of the Toolpath view are in the red of a move that enters a keep-out.
fn red(s: &Session) -> usize {
    let list = s.cnc_toolpath(s.view()).unwrap();
    list.triangles
        .iter()
        .filter(|v| v.color == curvyo_render_core::RgbaColor::opaque(0xC6, 0x28, 0x28))
        .count()
}

#[test]
fn s15_c05_the_toolpath_view_draws_a_move_that_enters_a_keep_out_red_only_with_a_work_offset() {
    let mut s = page();
    let pin = place(&mut s, "pin", 80.0, 51.6);
    assert!(s.set_fixture_height(pin, 15.0));
    assert!(s.set_cnc_raise_over_fixtures(false));
    let page_id = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&page_id));
    assert_eq!(red(&s), 0, "without an offset nothing is drawn as checked");
    known_offset(&mut s);
    assert!(red(&s) > 0);
    // Raise over fixtures lifts the rapid to 20 mm, which a Z travel reaching 10 mm above work
    // zero cannot: the move stays flagged, a raise never goes past the top of the travel.
    assert!(s.set_cnc_raise_over_fixtures(true));
    assert!(red(&s) > 0);
    // A travel reaching 30 mm above work zero has the room: nothing is left to flag.
    s.set_cnc_work_offset(Some(vec![-100.0, -100.0, -30.0]));
    assert_eq!(red(&s), 0);
}

#[test]
fn s15_c01_a_typed_height_survives_the_other_edits_of_its_fixture_and_a_copy_to_another_page() {
    let mut s = page();
    let pin = place(&mut s, "pin", 150.0, 150.0);
    let clamp = place(&mut s, "clamp", 220.0, 100.0);
    assert!(s.set_fixture_height(pin, 7.5));
    assert!(s.set_fixture_height(clamp, 18.0));
    // A pin's grid field, a clamp's move and its turn, a rename: the height stays.
    assert!(s.set_fixture_grid_value(pin, "columns", 2.0));
    let height = |s: &Session, id| row(s, id)["height"].clone();
    assert_eq!(height(&s, pin)["mm"], 7.5);
    assert!(s.rename_fixture(clamp, "Left clamp"));
    assert_eq!(height(&s, clamp)["mm"], 18.0);
    assert_eq!(height(&s, clamp)["origin"], "typed");
    // Apply fixtures from this page to a second CNC page: the copies hold the heights too.
    let source = s.active_cnc().unwrap().id;
    s.add_page_of_kind(CNC, None).unwrap();
    assert_eq!(s.apply_fixtures_from_page(source), Some(2));
    let v: Value = serde_json::from_str(&s.fixtures_view_json()).unwrap();
    let mms: Vec<f64> = v["job_fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["height"]["mm"].as_f64().unwrap())
        .collect();
    assert_eq!(mms, [7.5, 18.0]);
}
