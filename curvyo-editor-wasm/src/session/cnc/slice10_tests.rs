//! Session tests of `specs/0161-cnc-output` slice 10 (criteria 118, 119, 121, 122) with the 3D
//! preview panel as the camera's owner (`specs/aavx-cnc-3d-preview-panel` criterion 5): the
//! camera's gestures, keys and reset, and what a frame hands the GPU (the atlas once, then only
//! changed tiles).

use super::super::Session;
use curvyo_cnc_core::height_map::{FLAT_STRIDE, MAX_TRIANGLES, triangles};
use curvyo_document_core::{Point, RectBounds};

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

#[test]
fn c5_c117_gestures_and_keys_move_the_panel_camera_and_home_resets_it() {
    let mut s = page();
    assert!(
        !s.cnc_panel_drag(10.0, 0.0, false),
        "no camera while the panel is closed"
    );
    assert!(s.toggle_cnc_panel());
    s.set_cnc_panel_size(600.0, 400.0);
    let page = s.active_cnc().unwrap();
    let start = s.cnc_panel_camera_now(&page);
    assert!(s.cnc_panel_drag(40.0, 0.0, false));
    assert!(s.cnc_panel_key("ArrowUp"));
    assert!(s.cnc_panel_wheel(2.0, 300.0, 200.0));
    assert!(s.cnc_panel_drag(10.0, 5.0, true));
    let moved = s.cnc_panel_camera_now(&page);
    assert!((moved.azimuth_deg() - start.azimuth_deg()).abs() > 1.0);
    assert!(moved.elevation_deg() > start.elevation_deg());
    assert!(moved.distance() < start.distance());
    assert!(!s.cnc_panel_key("x"));
    assert!(s.cnc_panel_key("Home"));
    assert_eq!(s.cnc_panel_camera_now(&page), start);
    assert!(s.cnc_panel_drag(40.0, 0.0, false));
    assert!(s.cnc_panel_reset());
    assert_eq!(s.cnc_panel_camera_now(&page), start);
}

#[test]
fn c118_c119_the_atlas_uploads_once_then_play_uploads_only_changed_tiles() {
    let mut s = page();
    s.toggle_cnc_panel();
    let first = s.cnc_panel_frame(false).unwrap();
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
    // An unchanged panel draws nothing; asked to, it uploads nothing.
    assert!(s.cnc_panel_frame(false).is_none());
    let still = s.cnc_panel_frame(true).unwrap();
    assert!(!still.reset && still.uploads.is_empty());
    // Scrubbing to the start uploads the cut tiles again (uncut now), and shows the tool.
    s.set_cnc_panel_position(0.0);
    let start = s.cnc_panel_frame(false).unwrap();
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
    s.set_cnc_panel_position(0.5);
    let half = s.cnc_panel_frame(false).unwrap();
    assert!(!half.uploads.is_empty() && half.uploads.len() <= cut.len());
}

#[test]
fn c2_markers_follow_the_panel_camera() {
    use curvyo_cnc_core::WorkPoint;
    let mut s = page();
    s.toggle_cnc_panel();
    s.set_cnc_panel_size(600.0, 400.0);
    let page = s.active_cnc().unwrap();
    let at = WorkPoint::mm(45.0, 35.0, 0.0);
    let before = s.cnc_panel_project(&page, at).unwrap();
    s.cnc_panel_drag(60.0, 0.0, false);
    let after = s.cnc_panel_project(&page, at).unwrap();
    assert!((before.0 - after.0).abs() > 1.0 || (before.1 - after.1).abs() > 1.0);
}
