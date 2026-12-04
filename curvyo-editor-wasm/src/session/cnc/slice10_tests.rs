//! Session tests of `specs/0161-cnc-output` slice 10 (criteria 116 to 119, 121, 122): the 3D
//! toggle and when it shows, leaving 3D by a tool, the camera's gestures, keys and reset, and
//! what a frame hands the GPU (the atlas once, then only changed tiles).

use curvyo_cnc_core::height_map::{FLAT_STRIDE, MAX_TRIANGLES, triangles};
use curvyo_document_core::{Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use crate::Tool;

/// A CNC page with a 50 x 30 mm rectangle cut outside 3 mm deep, its Toolpath view pressed and
/// its map built.
fn page() -> Session {
    let mut s = Session::new(161_1001);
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
    let mut n = 0;
    while s.job_pending() {
        s.advance_job();
        n += 1;
        assert!(n < 1_000);
    }
    s
}

fn material(s: &Session) -> Value {
    serde_json::to_value(s.play_view()).unwrap()["material"].clone()
}

#[test]
fn c116_c122_three_d_needs_material_and_is_session_state() {
    let mut s = page();
    let steps = s.undo_len();
    assert!(!s.toggle_cnc_3d(), "no 3D without Material");
    assert!(!s.cnc_3d_on());
    assert!(s.toggle_cnc_material());
    assert_eq!(material(&s)["threeD"], false);
    assert!(s.toggle_cnc_3d());
    assert!(s.cnc_3d_on());
    assert_eq!(material(&s)["threeD"], true);
    assert_eq!(s.undo_len(), steps, "no history step");
    assert!(s.cnc_3d_frame(1.5).is_some());
    // Material off leaves 3D; on again, the 2D map returns.
    assert!(!s.toggle_cnc_material());
    assert!(!s.cnc_3d_on());
    assert!(s.cnc_3d_frame(1.5).is_none());
    assert!(s.toggle_cnc_material());
    assert!(!s.cnc_3d_on());
    // The Toolpath view off returns the 2D canvas.
    assert!(s.toggle_cnc_3d());
    let id = s.active_cnc().unwrap().page.id;
    s.toggle_toolpath_view(&id);
    assert!(!s.cnc_3d_on());
    // Nothing of it is in the file.
    let before = s.pack("3d").unwrap();
    s.toggle_toolpath_view(&id);
    assert!(s.cnc_3d_on());
    assert_eq!(s.pack("3d").unwrap(), before);
}

#[test]
fn c117_a_tool_press_leaves_3d_and_material_stays() {
    let mut s = page();
    s.toggle_cnc_material();
    s.toggle_cnc_3d();
    s.set_tool(Tool::Node);
    assert!(!s.cnc_3d_on());
    assert_eq!(material(&s)["on"], true);
    assert_eq!(s.tool(), Tool::Node);
}

#[test]
fn c117_gestures_and_keys_move_the_camera_and_home_resets_it() {
    let mut s = page();
    assert!(!s.cnc_3d_drag(10.0, 0.0, false), "no camera outside 3D");
    s.toggle_cnc_material();
    s.toggle_cnc_3d();
    let page = s.active_cnc().unwrap();
    let start = s.cnc_camera_now(&page);
    assert!(s.cnc_3d_drag(40.0, 0.0, false));
    assert!(s.cnc_3d_key("ArrowUp"));
    assert!(s.cnc_3d_wheel(2.0, 600.0, 400.0));
    assert!(s.cnc_3d_drag(10.0, 5.0, true));
    let moved = s.cnc_camera_now(&page);
    assert!((moved.azimuth_deg() - start.azimuth_deg()).abs() > 1.0);
    assert!(moved.elevation_deg() > start.elevation_deg());
    assert!(moved.distance() < start.distance());
    assert!(!s.cnc_3d_key("x"));
    assert!(s.cnc_3d_key("Home"));
    assert_eq!(s.cnc_camera_now(&page), start);
    assert!(s.cnc_3d_drag(40.0, 0.0, false));
    assert!(s.cnc_3d_reset());
    assert_eq!(s.cnc_camera_now(&page), start);
}

#[test]
fn c118_c119_the_atlas_uploads_once_then_play_uploads_only_changed_tiles() {
    let mut s = page();
    s.toggle_cnc_material();
    s.toggle_cnc_3d();
    let first = s.cnc_3d_frame(1.5).unwrap();
    assert!(first.reset);
    let cut: Vec<usize> = first.uploads.iter().map(|u| u.tile).collect();
    assert_ne!(cut, Vec::<usize>::new());
    assert!(first.uploads.iter().all(|u| u.cells.len() == 64 * 64));
    // The cut tiles are drawn at full grid, every other one as one quad.
    let total: usize = first
        .instances
        .iter()
        .map(|i| triangles(i[1] as usize))
        .sum();
    assert!(total <= MAX_TRIANGLES);
    assert!(first.instances.iter().any(|i| i[1] as usize == FLAT_STRIDE));
    assert!(first.instances.iter().any(|i| i[1] == 1));
    assert_eq!(first.instances.len(), first.grid.tile_count());
    assert!(first.lines.len() > 8, "the toolpath and the outline");
    assert!(first.tool.is_empty(), "no play position, no tool");
    // An unchanged map uploads nothing.
    let still = s.cnc_3d_frame(1.5).unwrap();
    assert!(!still.reset && still.uploads.is_empty());
    // Scrubbing to the start uploads the cut tiles again (uncut now), and shows the tool.
    s.set_play_position(0.0);
    let start = s.cnc_3d_frame(1.5).unwrap();
    assert!(!start.reset);
    let mut again: Vec<usize> = start.uploads.iter().map(|u| u.tile).collect();
    again.sort_unstable();
    let mut cut = cut;
    cut.sort_unstable();
    assert_eq!(again, cut);
    assert!(
        start
            .uploads
            .iter()
            .all(|u| u.cells.iter().all(|z| *z == 0.0))
    );
    assert_ne!(start.tool.len(), 0);
    // Half way, the same map as the 2D view reads.
    s.set_play_position(0.5);
    let half = s.cnc_3d_frame(1.5).unwrap();
    assert!(!half.uploads.is_empty() && half.uploads.len() <= cut.len());
}

#[test]
fn c116_markers_follow_the_camera_in_3d() {
    use curvyo_cnc_core::WorkPoint;
    let mut s = page();
    s.toggle_cnc_material();
    s.toggle_cnc_3d();
    let page = s.active_cnc().unwrap();
    let at = WorkPoint::mm(45.0, 35.0, 0.0);
    let before = s.cnc_3d_project(&page, at).unwrap();
    s.cnc_3d_drag(60.0, 0.0, false);
    let after = s.cnc_3d_project(&page, at).unwrap();
    assert!((before.0 - after.0).abs() > 1.0 || (before.1 - after.1).abs() > 1.0);
}
