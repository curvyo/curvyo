#![allow(clippy::assert_is_empty, clippy::many_single_char_names)]

//! Session-level tests of `specs/0111-laser-operation-tools` criteria 19 to 24: the edits of an
//! unfolded row's body.

use super::settings_view::SettingsStateView;
use super::tools_tests::{empty_op, fixture, op_named, row, undo_label};

// ---- criteria 19 to 24: the body's edits --------------------------------------------------

#[test]
fn criterion_20_and_24_an_option_is_one_step_and_out_of_range_is_refused() {
    let mut f = fixture(false);
    let engrave = empty_op(&mut f.s, "engrave", "Engrave 1");
    let view = row(&f.s, "Engrave 1").settings.unwrap();
    let options = view.options.unwrap();
    let hatch = options.hatch.unwrap();
    assert!(hatch.crosshatch == Some(false) && hatch.bidirectional);
    assert_eq!((hatch.scan_angle_deg, hatch.overscan_pct), (0.0, 2));
    assert!(!view.z_offset_shown);
    // Frage 438 A: the Speed field's bar ends at the machine's maximum feed.
    assert_eq!(
        view.max_speed_mm_min,
        u64::from(f.s.active_max_feed().get())
    );
    let steps = f.s.undo_len();
    assert_eq!(
        f.s.edit_operation_option(engrave, "scan_angle", 90.1),
        Err("Scan angle is -90.0 to 90.0°.".to_owned())
    );
    assert_eq!(
        f.s.edit_operation_option(engrave, "overscan", 51.0),
        Err("Overscanning is 0 to 50 %.".to_owned())
    );
    assert_eq!(f.s.undo_len(), steps, "nothing written");
    assert_eq!(
        f.s.edit_operation_option(engrave, "scan_angle", 15.0),
        Ok(true)
    );
    assert_eq!(undo_label(&mut f.s), "Edit settings");
    assert_eq!(
        f.s.edit_operation_option(engrave, "crosshatch", 1.0),
        Ok(true)
    );
    assert_eq!(f.s.undo_len(), steps + 2);
    let hatch = row(&f.s, "Engrave 1")
        .settings
        .unwrap()
        .options
        .unwrap()
        .hatch
        .unwrap();
    assert_eq!(hatch.crosshatch, Some(true));
    assert_eq!(hatch.scan_angle_deg, 15.0);
    assert_eq!(
        f.s.edit_operation_option(engrave, "scan_angle", 15.0),
        Ok(false)
    );
}

#[test]
fn criterion_20_a_cut_takes_no_hatch_option() {
    let mut f = fixture(false);
    let cut = empty_op(&mut f.s, "cut", "Cut 1");
    let options = row(&f.s, "Cut 1").settings.unwrap().options.unwrap();
    assert!(options.hatch.is_none());
    assert_eq!(f.s.edit_operation_option(cut, "crosshatch", 1.0), Ok(false));
}

#[test]
fn criterion_21_and_22_z_offset_needs_the_motorised_z_axis_and_is_kept_without_it() {
    let mut f = fixture(false);
    let cut = empty_op(&mut f.s, "cut", "Cut 1");
    assert_eq!(f.s.edit_operation_option(cut, "z_offset", 1.5), Ok(false));
    assert!(f.s.set_machine_motorised_z(true));
    assert_eq!(undo_label(&mut f.s), "Motorised Z axis on");
    assert!(!f.s.set_machine_motorised_z(true), "no change, no step");
    assert!(row(&f.s, "Cut 1").settings.unwrap().z_offset_shown);
    assert_eq!(
        f.s.edit_operation_option(cut, "z_offset", 20.1),
        Err("Z offset is -20.0 to 20.0 mm.".to_owned())
    );
    assert_eq!(f.s.edit_operation_option(cut, "z_offset", 1.5), Ok(true));
    assert!(f.s.set_machine_motorised_z(false));
    let settings = row(&f.s, "Cut 1").settings.unwrap();
    assert!(!settings.z_offset_shown);
    assert_eq!(settings.options.unwrap().z_offset_mm, 1.5, "kept");
    assert!(f.s.set_machine_motorised_z(true));
    assert_eq!(
        row(&f.s, "Cut 1")
            .settings
            .unwrap()
            .options
            .unwrap()
            .z_offset_mm,
        1.5
    );
}

/// ADR 0098 decision 6 (Frage 435): the Air assist toggle shows only while the machine has air
/// assist, is one step "Edit settings", and a stored value is kept without the capability.
#[test]
fn air_assist_per_operation_needs_the_capability_and_is_kept_without_it() {
    let air = |s: &crate::session::Session| row(s, "Cut 1").settings.unwrap().options.unwrap().air;
    let mut f = fixture(false);
    let cut = empty_op(&mut f.s, "cut", "Cut 1");
    assert_eq!(air(&f.s), None, "hidden without air assist");
    assert_eq!(f.s.edit_operation_option(cut, "air", 0.0), Ok(false));
    assert!(f.s.set_machine_air_assist(true));
    assert_eq!(air(&f.s), Some(true), "on by default");
    assert_eq!(f.s.edit_operation_option(cut, "air", 0.0), Ok(true));
    assert_eq!(undo_label(&mut f.s), "Edit settings");
    assert_eq!(air(&f.s), Some(false));
    assert!(f.s.set_machine_air_assist(false));
    assert!(f.s.set_machine_air_assist(true));
    assert_eq!(air(&f.s), Some(false), "kept");
}

#[test]
fn criterion_19_an_interval_typed_without_settings_stores_it_with_the_derived_numbers() {
    // `specs/0150` criterion 5: no draft any more; the derived numbers are written with it.
    let mut f = fixture(false);
    let engrave = empty_op(&mut f.s, "engrave", "Engrave 1");
    let steps = f.s.undo_len();
    assert_eq!(
        f.s.edit_operation_option(engrave, "interval", 0.004),
        Err("Interval is 0.01 to 2.00 mm.".to_owned())
    );
    let view = row(&f.s, "Engrave 1").settings.unwrap();
    assert_eq!(view.state, SettingsStateView::Own);
    assert_eq!(view.interval_mm, Some(0.1), "the kind's default interval");
    assert_eq!(
        f.s.edit_operation_option(engrave, "interval", 0.25),
        Ok(true)
    );
    assert_eq!(f.s.undo_len(), steps + 1, "one step");
    assert_eq!(undo_label(&mut f.s), "Edit settings");
    let stored = op_named(&f.s, "Engrave 1").settings.unwrap();
    assert_eq!(stored["main"]["interval_mm"], 0.25, "{stored:?}");
    assert_eq!(stored["main"]["power_pct"], 10.0, "the derived numbers");
    assert_eq!(stored["main"]["speed_mm_min"], 1000);
}

#[test]
fn criterion_19_a_material_pick_keeps_the_interval_typed_before() {
    const BIRCH: &str = "22222222-2222-4222-8222-222222222222";
    // Record format 2 (`specs/0112`): one laser with its Engrave set.
    let record = serde_json::json!({
        "format_version": 2, "id": BIRCH, "kind": "laser", "modified": 1_762_948_800_000_u64,
        "name": "Birch", "thickness_mm": 3.0,
        "lasers": [{"machine": {"id": "generic-laser", "name": "Generic laser"},
            "sets": {"engrave": {"power_pct": 35.0, "speed_mm_min": 6000, "passes": 1,
                "interval_mm": 0.08, "source": "typed"}}}],
        "tests": [], "history": []
    });
    let mut f = fixture(false);
    f.s.load_materials(&[(format!("{BIRCH}.json"), record.to_string())], None);
    let engrave = empty_op(&mut f.s, "engrave", "Engrave 1");
    assert_eq!(
        f.s.edit_operation_option(engrave, "interval", 0.4),
        Ok(true)
    );
    assert!(f.s.use_material_on(&[engrave], BIRCH));
    let stored = op_named(&f.s, "Engrave 1").settings.unwrap();
    assert_eq!(stored["main"]["interval_mm"], 0.4, "{stored:?}");
    f.s.undo();
    let view = row(&f.s, "Engrave 1").settings.unwrap();
    assert_eq!(view.state, SettingsStateView::Own);
    assert_eq!(
        view.interval_mm,
        Some(0.4),
        "the own numbers of the step before"
    );
}

#[test]
fn criterion_19_a_cut_with_no_settings_shows_no_interval_and_takes_none() {
    let mut f = fixture(false);
    let cut = empty_op(&mut f.s, "cut", "Cut 1");
    assert_eq!(row(&f.s, "Cut 1").settings.unwrap().interval_mm, None);
    assert_eq!(f.s.edit_operation_option(cut, "interval", 0.25), Ok(false));
    assert_eq!(row(&f.s, "Cut 1").settings.unwrap().interval_mm, None);
}

#[test]
fn criterion_19_the_interval_is_typed_into_main_and_checked() {
    let mut f = fixture(false);
    let engrave = empty_op(&mut f.s, "engrave", "Engrave 1");
    assert_eq!(
        row(&f.s, "Engrave 1").settings.unwrap().interval_mm,
        Some(0.1),
        "an operation without op_settings shows the default interval"
    );
    f.s.edit_operation_setting(engrave, "main", "power", 40.0)
        .unwrap();
    f.s.edit_operation_setting(engrave, "main", "speed", 3000.0)
        .unwrap();
    assert_eq!(
        row(&f.s, "Engrave 1").settings.unwrap().interval_mm,
        Some(0.1)
    );
    assert_eq!(
        f.s.edit_operation_option(engrave, "interval", 0.004),
        Err("Interval is 0.01 to 2.00 mm.".to_owned())
    );
    assert_eq!(
        f.s.edit_operation_option(engrave, "interval", 0.25),
        Ok(true)
    );
    assert_eq!(undo_label(&mut f.s), "Edit settings");
    assert_eq!(
        row(&f.s, "Engrave 1").settings.unwrap().interval_mm,
        Some(0.25)
    );
}

/// `specs/0174` criteria 11 and 22: Optimise is a toggle of the Engrave kinds, ON by default and
/// one step "Edit settings"; the Settings block warns of the effective feed of the median run.
#[test]
fn optimise_toggles_and_the_effective_feed_line_follows_the_plan() {
    let mut f = super::tools_tests::fixture(false);
    let manufacturing = f.s.active_manufacturing().unwrap().id;
    let (a, b) = (f.a, f.b);
    let engrave = f.s.recording_unguarded(|this| {
        this.document
            .add_operation(
                manufacturing,
                &curvyo_document_core::NewOperation {
                    kind: "engrave",
                    name: "Engrave 1",
                    settings: None,
                },
                0,
                &[vec![a], vec![b]],
            )
            .unwrap()
    });
    let _ = f.s.set_machine_max_feed(22_000.0);
    f.s.edit_operation_setting(engrave, "main", "speed", 20_000.0)
        .unwrap();
    let hatch = |s: &crate::session::Session| {
        row(s, "Engrave 1")
            .settings
            .unwrap()
            .options
            .unwrap()
            .hatch
            .unwrap()
    };
    assert_eq!(hatch(&f.s).optimise, Some(true));
    // Dynamic mode (M4, the default, Frage 556 B): Overscanning applies and stays editable; the
    // 30 mm piece with today's 1.111 mm on each side peaks at 15229 mm/min.
    assert!(!hatch(&f.s).overscan_greyed);
    let line = |s: &crate::session::Session| row(s, "Engrave 1").settings.unwrap().effective_feed;
    assert_eq!(
        line(&f.s).as_deref(),
        Some("Effective feed about 15200 mm/min.")
    );
    assert_eq!(
        f.s.edit_operation_option(engrave, "overscan", 4.0),
        Ok(true)
    );
    assert_eq!(hatch(&f.s).overscan_pct, 4);
    assert_eq!(
        f.s.edit_operation_option(engrave, "overscan", 2.0),
        Ok(true)
    );
    // Constant mode (M3): Overscanning greyed; no gap is joined, so each 10 mm span runs with
    // 10 mm on each side: 30 mm from rest to rest at 2000 mm/s² peaks at 14697 mm/min.
    f.s.set_machine_laser_mode(false);
    assert!(hatch(&f.s).overscan_greyed);
    assert_eq!(
        line(&f.s).as_deref(),
        Some("Effective feed about 14700 mm/min.")
    );
    assert_eq!(
        f.s.edit_operation_option(engrave, "optimise", 0.0),
        Ok(true)
    );
    assert_eq!(undo_label(&mut f.s), "Edit settings");
    assert_eq!(hatch(&f.s).optimise, Some(false));
    assert!(!hatch(&f.s).overscan_greyed);
    assert_eq!(
        op_named(&f.s, "Engrave 1").options.unwrap()["optimise"],
        false
    );
    // OFF: each 10 mm span with today's 1.111 mm leads.
    assert_eq!(
        line(&f.s).as_deref(),
        Some("Effective feed about 9400 mm/min.")
    );
}
