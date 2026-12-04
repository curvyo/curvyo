//! Session tests of `specs/0159-cutting-plotter` slice 4: Deboss, Engrave, Wavy and Foil, the
//! blades, the Tools field and the tool changes (criteria 45 to 53).

use curvyo_cutter_core::{CRICUT_MAKER_3, GENERIC_HPGL_CUTTER};
use curvyo_document_core::{NodeId, Point, RectBounds};
use curvyo_render_core::ToolpathStroke;
use serde_json::Value;

use super::super::Session;

const PLOTTER: &str = "curvyo.cutter";

fn plotter(seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.plotter_view_json()).unwrap()
}

/// A rectangle `size` mm square at `(left, top)` mm of the page origin.
fn square(s: &mut Session, left: f64, top: f64, size: f64) -> NodeId {
    let at = s.active_plotter().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(at.x + left, at.y + top),
        Point::new(at.x + left + size, at.y + top + size),
    ))
}

fn press(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_plotter_kind(kind, false).unwrap();
    s.selection.set(&[]);
    id
}

fn row<'a>(view: &'a Value, name: &str) -> &'a Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|op| op["name"] == name)
        .unwrap()
}

fn bar(s: &mut Session, item: NodeId) -> Vec<String> {
    s.selection.set(&[item]);
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    s.selection.set(&[]);
    kinds
        .iter()
        .map(|k| {
            serde_json::to_value(k.kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

/// A maker's copy of the Maker 3 picked for the page.
fn own_maker(s: &mut Session) -> String {
    let copy = s.duplicate_machine(CRICUT_MAKER_3.id, [7; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&copy));
    copy
}

#[test]
fn criterion_45_the_maker_lists_seven_tools_a_copy_switches_them_hpgl_none() {
    let mut s = plotter(159_451);
    let rows = |s: &Session| {
        s.machines_view()
            .sections
            .into_iter()
            .flat_map(|section| section.rows)
            .collect::<Vec<_>>()
    };
    let all = rows(&s);
    let maker = all.iter().find(|r| r.id == CRICUT_MAKER_3.id).unwrap();
    let tools = maker.tools.as_ref().unwrap();
    assert_eq!(tools.len(), 7);
    assert!(tools.iter().all(|t| t.value == "On"), "plain lines, all On");
    assert_eq!(tools[0].label, "Scoring wheel");
    let hpgl = all.iter().find(|r| r.id == GENERIC_HPGL_CUTTER.id).unwrap();
    assert!(hpgl.tools.is_none(), "HPGL offers none");
    let copy = own_maker(&mut s);
    let steps = s.undo_len();
    assert_eq!(s.set_machine_value(&copy, "foil_tool", "off", 2), Ok(None));
    assert_eq!(s.undo_len(), steps + 1, "one undo step");
    let all = rows(&s);
    let row = all.iter().find(|r| r.id == copy).unwrap();
    let foil = row
        .tools
        .as_ref()
        .unwrap()
        .iter()
        .find(|t| t.key == "foil_tool")
        .unwrap();
    assert_eq!(foil.value, "off");
    // Switched to HPGL the copy keeps its list stored, offered again on Design Space.
    let record = s.plotter_profile(&copy).unwrap();
    assert_eq!(record.values.tools.len(), 6);
}

#[test]
fn criterion_46_the_bar_offers_the_kinds_of_the_machines_tools() {
    let mut s = plotter(159_461);
    let item = square(&mut s, 10.0, 10.0, 20.0);
    assert_eq!(
        bar(&mut s, item),
        [
            "cut",
            "wavy",
            "perforate",
            "score",
            "deboss",
            "engrave_line",
            "foil",
            "draw"
        ]
    );
    // Cut, Score and Draw in row 1, the rarer kinds in the bar's second row (UX review 2026-12).
    s.selection.set(&[item]);
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    s.selection.set(&[]);
    let row1: Vec<String> = kinds
        .iter()
        .filter(|k| !k.second_row)
        .map(|k| {
            serde_json::to_value(k.kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(row1, ["cut", "score", "draw"]);
    let copy = own_maker(&mut s);
    assert!(s.set_machine_value(&copy, "foil_tool", "off", 2).is_ok());
    assert!(s.follow_machine(), "the page follows its machine");
    assert_eq!(bar(&mut s, item).len(), 7, "Foil is absent");
    s.selection.set(&[item]);
    assert_eq!(s.press_plotter_kind("foil", false), None, "not offered");
    assert!(s.pick_plotter_profile(GENERIC_HPGL_CUTTER.id));
    assert_eq!(bar(&mut s, item), ["cut", "perforate", "score", "draw"]);
}

#[test]
fn criteria_47_48_the_rows_unfold_only_for_their_strips() {
    let mut s = plotter(159_471);
    let a = square(&mut s, 10.0, 10.0, 20.0);
    let cut = press(&mut s, "cut", &[a]);
    let foil = press(&mut s, "foil", &[a]);
    let deboss = press(&mut s, "deboss", &[a]);
    let engrave = press(&mut s, "engrave_line", &[a]);
    let wavy = press(&mut s, "wavy", &[a]);
    let v = view(&s);
    assert_eq!(
        row(&v, "Cut 1")["line3"],
        "Set in Design Space",
        "Fine-point"
    );
    assert_eq!(row(&v, "Cut 1")["unfolds"], true, "its Blade strip");
    let cells: Vec<&str> = row(&v, "Cut 1")["numbers"]["strip"]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(cells, ["Fine-point", "Deep-point", "Rotary", "Knife"]);
    assert_eq!(row(&v, "Foil 1")["line3"], "Foil medium");
    // Criterion 104: Wavy unfolds for its Weeding group.
    assert_eq!(row(&v, "Wavy 1")["unfolds"], true);
    for name in ["Deboss 1", "Engrave 1"] {
        assert_eq!(row(&v, name)["line3"], "Set in Design Space", "{name}");
        assert_eq!(row(&v, name)["unfolds"], false, "{name}");
    }
    assert_eq!(s.edit_plotter_setting(cut, "blade", "rotary"), Ok(true));
    assert_eq!(s.edit_plotter_setting(foil, "size", "bold"), Ok(true));
    let v = view(&s);
    assert_eq!(row(&v, "Cut 1")["line3"], "Rotary blade");
    assert_eq!(row(&v, "Foil 1")["line3"], "Foil bold");
    // Criteria 47, 49: each is its own labelled group of the Design Space SVG.
    let svg = s.plotter_export().unwrap().text;
    for label in [
        "Cut 1 - Rotary blade",
        "Foil 1 - Foil bold",
        "Deboss 1 - Debossing tip",
        "Engrave 1 - Engraving tip",
        "Wavy 1 - Wavy blade",
    ] {
        assert!(
            svg.contains(&format!("inkscape:label=\"{label}\"")),
            "{label}"
        );
    }
    let _ = (deboss, engrave, wavy);
}

#[test]
fn criterion_50_a_missing_tool_leaves_its_operation_out_without_blocking() {
    let mut s = plotter(159_501);
    let a = square(&mut s, 10.0, 10.0, 20.0);
    let b = square(&mut s, 50.0, 10.0, 20.0);
    press(&mut s, "cut", &[a]);
    let foil = press(&mut s, "foil", &[b]);
    let objects = s.render_objects();
    let (artwork, _) = s.family_looked_artwork(&objects, s.view()).unwrap();
    assert!(!artwork.iter().any(|o| o.id() == b), "drawn as its effect");
    assert!(s.pick_plotter_profile(GENERIC_HPGL_CUTTER.id));
    let v = view(&s);
    assert_eq!(row(&v, "Foil 1")["line3"], "Not on this machine");
    assert_eq!(row(&v, "Foil 1")["output"], true, "Output stays on");
    let warn: Vec<&str> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["severity"] == "warn")
        .map(|c| c["text"].as_str().unwrap())
        .collect();
    assert!(
        warn.contains(&"Foil 1: this machine has no foil tool; it is left out."),
        "{warn:?}"
    );
    assert_eq!(v["exportAllowed"], true, "not blocked");
    let plt = s.plotter_export().unwrap().text;
    let with_cut_only = plt.matches("PD").count();
    assert!(with_cut_only > 0);
    // The Operations view draws the Foil item in the Output-off look.
    s.forget_held_look();
    let objects = s.render_objects();
    let (artwork, _) = s.family_looked_artwork(&objects, s.view()).unwrap();
    assert!(
        artwork.iter().any(|o| o.id() == b),
        "muted, its own drawing"
    );
    // Switched back, everything returns.
    assert!(s.pick_plotter_profile(CRICUT_MAKER_3.id));
    // (The page's origin corner moves with the pick, so the items may leave it; the row returns.)
    let v = view(&s);
    assert_eq!(row(&v, "Foil 1")["line3"], "Foil medium");
    assert_eq!(row(&v, "Foil 1")["missing"], false);
    let ops = s.active_plotter().unwrap().operations;
    assert_eq!(
        ops.iter().find(|op| op.id == foil).unwrap().members.len(),
        1
    );
}

#[test]
fn criterion_51_play_stops_at_each_tool_change() {
    let mut s = plotter(159_511);
    s.show_default_view();
    let page = s.active_page().id;
    let items: Vec<NodeId> = (0..4)
        .map(|i| square(&mut s, 10.0 + 40.0 * f64::from(i), 10.0, 20.0))
        .collect();
    press(&mut s, "draw", &[items[0]]);
    press(&mut s, "cut", &[items[3]]);
    assert!(s.toggle_toolpath_view(&page));
    assert!(
        !view(&s)["total"]["lengths"]
            .as_str()
            .unwrap()
            .contains("tool change")
    );
    press(&mut s, "score", &[items[1]]);
    press(&mut s, "deboss", &[items[2]]);
    let names: Vec<String> = view(&s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| op["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["Draw 1", "Score 1", "Deboss 1", "Cut 1"]);
    let play = s.play_view().unwrap();
    assert_eq!(
        play.tool_line.as_deref(),
        Some("Load: pen in clamp A, Debossing tip in clamp B.")
    );
    assert!(
        view(&s)["total"]["lengths"]
            .as_str()
            .unwrap()
            .ends_with(" · 2 tool changes")
    );
    s.set_play_position(0.0);
    let mut stops = Vec::new();
    for clock in [0.0, 100_000.0, 200_000.0] {
        assert!(s.toggle_play(clock));
        assert!(!s.play_tick(clock + 50_000.0), "stops");
        stops.push(s.play_view().unwrap().tool_line.unwrap());
    }
    assert_eq!(
        stops,
        [
            "Tool change: put the Scoring stylus in clamp A.",
            "Tool change: put the Fine-point blade in clamp B.",
            "",
        ]
    );
    assert_eq!(
        s.play_view().unwrap().fraction,
        1.0,
        "the end after the second change"
    );
}

#[test]
fn criterion_52_the_toolpath_view_uses_each_kinds_look() {
    let mut s = plotter(159_521);
    let page = s.active_page().id;
    let a = square(&mut s, 10.0, 10.0, 20.0);
    for kind in ["wavy", "deboss", "engrave_line", "foil"] {
        press(&mut s, kind, &[a]);
    }
    assert!(s.toggle_toolpath_view(&page));
    let page = s.active_plotter().unwrap();
    let strokes: Vec<ToolpathStroke> = s
        .plotter_look(&page)
        .segments
        .iter()
        .map(|g| g.stroke)
        .collect();
    for stroke in [
        ToolpathStroke::Wavy,
        ToolpathStroke::Deboss,
        ToolpathStroke::EngraveLine,
        ToolpathStroke::Foil,
    ] {
        assert!(strokes.contains(&stroke), "{stroke:?}");
    }
    // Criterion 24 holds for Wavy's plain outline: the effect is the job's line.
    let checked = s.plotter_effects(&page, None).unwrap();
    let wavy = page
        .operations
        .iter()
        .position(|op| op.kind.as_deref() == Some("wavy"))
        .unwrap();
    assert_eq!(checked.ops[wavy][0].effect[0].points.len(), 4);
}
