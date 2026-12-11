//! Session tests of `specs/0161-cnc-output` slice 9 (criteria 106, 109 to 112, 114): the
//! Material toggle, the build in ticks, the map under the toolpath without bands, "Removed",
//! the depth readout, the warnings with their line, marker and slider move.

use curvyo_cnc_core::height_map::{Grid, MapJob, MapSegment, MapTool};
use curvyo_cnc_core::{Tool, WorkPoint};
use curvyo_document_core::{Point, RectBounds};
use curvyo_render_core::{DrawList, RgbaColor};
use serde_json::Value;

use super::super::Session;
use super::map_tiles::UNCUT;

const TOOL_BAND: RgbaColor = RgbaColor::opaque(0xE2, 0xBD, 0xC5);

/// A CNC page with a 50 x 30 mm rectangle cut outside 3 mm deep, its Toolpath view pressed.
fn page() -> Session {
    let mut s = Session::new(161_901);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let o = s.active_cnc().unwrap().page.origin;
    let a = s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + 20.0, o.y + 20.0),
        Point::new(o.x + 70.0, o.y + 50.0),
    ));
    s.selection.set(&[a]);
    let op = s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[]);
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "3"), Ok(true));
    let id = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&id));
    s
}

/// Ticks the host's job frames until nothing is pending; how many.
fn tick(s: &Session) -> usize {
    let mut n = 0;
    while s.job_pending() {
        s.advance_job();
        n += 1;
        assert!(n < 1_000);
    }
    n
}

fn has(list: &DrawList, color: RgbaColor) -> bool {
    list.triangles.iter().any(|v| v.color == color)
}

fn play(s: &Session) -> Value {
    serde_json::to_value(s.play_view()).unwrap()
}

#[test]
fn c106_c109_material_draws_the_map_without_bands_and_reads_the_removed_volume() {
    let mut s = page();
    let steps = s.undo_len();
    assert!(tick(&s) >= 1, "the map builds in ticks, Material off too");
    assert!(!s.job_pending());
    let off = s.cnc_toolpath(s.view()).unwrap();
    assert!(has(&off, TOOL_BAND) && !has(&off, UNCUT));
    assert_eq!(play(&s)["material"]["on"], false);
    assert_eq!(play(&s)["material"]["removed"], Value::Null);
    assert!(s.toggle_cnc_material());
    assert_eq!(s.undo_len(), steps, "session state, no step");
    let on = s.cnc_toolpath(s.view()).unwrap();
    assert!(has(&on, UNCUT) && !has(&on, TOOL_BAND), "N48: no bands");
    let end = play(&s)["material"]["removed"].as_str().unwrap().to_owned();
    assert!(
        end.starts_with("Removed: ") && end.ends_with(" cm³"),
        "{end}"
    );
    let cm3: f64 = end["Removed: ".len()..end.len() - " cm³".len()]
        .parse()
        .unwrap();
    // The outside groove: (50 + 30) * 2 mm of path, 3.175 mm wide, 3 mm deep, about 1.6 cm³.
    assert!((1.4..1.9).contains(&cm3), "{cm3}");
    s.set_play_position(0.0);
    assert_eq!(play(&s)["material"]["removed"], "Removed: 0.0 cm³");
    s.set_play_position(0.5);
    let half = play(&s)["material"]["removed"].as_str().unwrap().to_owned();
    assert!(half != end && half != "Removed: 0.0 cm³", "{half}");
    // Criterion 111: the Operations view has no map.
    let id = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&id));
    assert!(s.cnc_toolpath(s.view()).is_none());
    assert!(!s.toggle_cnc_material());
}

#[test]
fn c106_the_depth_under_the_pointer_reads_below_zero_over_a_cut() {
    let mut s = page();
    tick(&s);
    s.toggle_cnc_material();
    let page = s.active_cnc().unwrap().page;
    let o = page.origin;
    // The groove's centre runs 1.5875 mm outside the rectangle's left edge.
    s.pointer_hover(Point::new(o.x + 20.0 - 1.5875, o.y + 35.0), false, false);
    assert_eq!(s.live_readout().unwrap().text, "−3.00 mm");
    s.pointer_hover(Point::new(o.x + 45.0, o.y + 35.0), false, false);
    assert_eq!(s.live_readout().unwrap().text, "0.00 mm");
}

#[test]
fn c110_a_warning_names_its_line_and_moves_the_slider_to_its_move() {
    let mut s = page();
    tick(&s);
    let page = s.active_cnc().unwrap();
    let view = s.held_cnc_job(&page);
    // The job's own segments, with a rapid at Z -1 put in at the first cut's move.
    let cut = view
        .job
        .moves
        .iter()
        .position(|m| m.kind == curvyo_cnc_core::MoveKind::Cut)
        .unwrap();
    let segment = |from: (f64, f64, f64), to: (f64, f64, f64), rapid| MapSegment {
        from: WorkPoint::mm(from.0, from.1, from.2),
        to: WorkPoint::mm(to.0, to.1, to.2),
        rapid,
        tool: 0,
        move_index: cut,
        operation: 0,
        drilled: false,
    };
    let size = page.page.size;
    s.hold_cnc_map_for_tests(MapJob::new(
        Grid::for_area(size.width.as_mm(), size.height.as_mm()),
        vec![MapTool::of(&Tool::default_with_id("default"))],
        vec![segment((100.0, 100.0, -1.0), (140.0, 100.0, -1.0), true)],
    ));
    let text = String::from_utf8(s.export_job("W.curvyo").unwrap().bytes).unwrap();
    let checks = serde_json::to_value(s.output_group_view().unwrap()).unwrap()["checks"].clone();
    let check = checks
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["text"]
                .as_str()
                .unwrap()
                .starts_with("Rapid into material at line ")
        })
        .unwrap()
        .clone();
    assert_eq!(check["severity"], "warn");
    assert_eq!(check["target"]["kind"], "move");
    assert_eq!(check["target"]["index"], cut);
    let line: usize = check["button"].as_str().unwrap()["line ".len()..]
        .parse()
        .unwrap();
    assert!(
        text.lines().nth(line - 1).unwrap().starts_with("G1 X"),
        "{line}"
    );
    // The marker shows while Material is on.
    assert_eq!(s.cnc_material_markers(), Vec::new());
    let id = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&id), "the view off");
    // A press turns the view and Material on and moves the slider to the move's start.
    assert!(s.cnc_show_move(cut));
    assert!(s.toolpath_view_pressed(page.id));
    assert_eq!(s.cnc_material_markers().len(), 1);
    assert_eq!(s.cnc_material_markers()[0].move_index, cut);
    let start = view.move_end[cut - 1] / view.total.get();
    assert!((play(&s)["fraction"].as_f64().unwrap() - start).abs() < 1e-9);
    assert_eq!(play(&s)["playing"], false);
}
