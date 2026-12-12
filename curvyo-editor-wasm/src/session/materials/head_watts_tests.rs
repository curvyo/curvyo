//! `specs/qg91-machine-heads` criteria 15 to 17 in the Materials tab: a judged cell keeps the
//! page head's watts, the tab shows them as "for 40 W", and an operation that uses the set
//! remembers them.

use curvyo_laser_core::settings::SetKind;

use super::super::Session;
use super::super::test_grid::tests::{laser_with_fonts, place_grid, recipe_of};

/// A laser page on an own machine whose one head has `power` W, with "Birch 3 mm" picked for a
/// grid placed on it.
fn birch_on_head(power: &str) -> (Session, String, String) {
    let mut s = laser_with_fonts();
    let machine = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    assert!(s.add_machine_head(&machine, [40; 16], 2));
    assert_eq!(
        s.set_machine_value(&machine, "head.0.power", power, 3),
        Ok(None)
    );
    assert!(s.pick_output_profile(&machine));
    let birch = s.add_material("Birch 3 mm", 3.0, &[1; 16]).unwrap();
    let group = place_grid(&mut s);
    assert_eq!(s.pick_test_grid_material(Some(&birch)), Ok(true));
    let test = recipe_of(&s, group).id.to_string();
    (s, birch, test)
}

#[test]
fn c16_c17_a_judged_set_keeps_the_heads_watts_and_shows_them() {
    let (mut s, birch, test) = birch_on_head("40");
    s.mark_pick(&birch, &test, "best", 2, 1, &[3; 16]).unwrap();
    let laser = s.active_profile_id().unwrap();
    let set = s
        .materials()
        .find(&birch)
        .unwrap()
        .set_for(&laser, SetKind::Cut)
        .unwrap()
        .clone();
    assert_eq!(
        set.set_for_w.map(curvyo_laser_core::OpticalPower::tenths),
        Some(400)
    );
    s.unfold_material(Some(&birch));
    let view = serde_json::to_value(s.materials_view().unwrap()).unwrap();
    let json = view.to_string();
    assert!(json.contains("\"for_watts\":\"for 40 W\""), "{json}");
}

#[test]
fn c16_a_head_without_watts_keeps_none() {
    let (mut s, birch, test) = birch_on_head("");
    s.mark_pick(&birch, &test, "best", 2, 1, &[3; 16]).unwrap();
    let laser = s.active_profile_id().unwrap();
    let m = s.materials().find(&birch).unwrap();
    assert_eq!(m.set_for(&laser, SetKind::Cut).unwrap().set_for_w, None);
}

/// Criterion 29: a grid on a page whose head has a spot takes half to twice it on an Interval
/// axis.
#[test]
fn c29_a_grids_interval_axis_follows_the_heads_spot() {
    let mut s = laser_with_fonts();
    let machine = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    assert!(s.add_machine_head(&machine, [40; 16], 2));
    assert_eq!(
        s.set_machine_value(&machine, "head.0.spot", "0.08", 3),
        Ok(None)
    );
    assert!(s.pick_output_profile(&machine));
    let group = place_grid(&mut s);
    assert_eq!(s.set_test_grid_kind("engrave"), Ok(true));
    assert!(s.set_test_grid_axis("rows", "interval").unwrap());
    let recipe = recipe_of(&s, group);
    let rows = recipe.test.axis(curvyo_laser_core::grids::Side::Rows);
    assert_eq!((rows.min().steps(), rows.max().steps()), (4, 16));
}
