//! The tests of `operation_settings`: defaults, damage, ranges and the picks.

use curvyo_inkstitch_core::Mm;
use serde_json::{Map, Value};

use crate::operation::{KEY_THREAD, OpKind, ThreadColour};
use crate::operation_settings::{EmbroiderySettings, RippleDirection, StitchSide, edit_setting};

#[test]
fn the_defaults_are_ink_stitch_s_and_write_and_read_back() {
    let s = EmbroiderySettings::default();
    assert_eq!(s.stitch_length().get(), 2.5);
    assert_eq!(s.repeats(), 1);
    assert_eq!(s.angle_degrees(), 0);
    assert_eq!(s.row_spacing().get(), 0.25);
    assert_eq!(s.max_stitch().get(), 3.0);
    assert_eq!(s.zigzag_spacing().get(), 0.4);
    let red = ThreadColour::parse("#C8102E").unwrap();
    let map = s.write(OpKind::Tatami, red);
    assert_eq!(
        serde_json::to_string(&map).unwrap(),
        r##"{"angle_deg":0,"expand_mm":0.0,"max_stitch_mm":3.0,"row_spacing_mm":0.25,"staggers":4,"thread_colour":"#C8102E","underlay":false,"underlay_angle_deg":90,"underlay_inset_mm":0.0,"underlay_max_stitch_mm":3.0,"underlay_spacing_mm":0.75}"##
    );
    assert_eq!(EmbroiderySettings::read(OpKind::Tatami, &map), (s, red, 0));
}

#[test]
fn a_damaged_number_reads_as_its_default_with_a_count() {
    let mut map = Map::new();
    map.insert("row_spacing_mm".into(), Value::from(5.0));
    map.insert("angle_deg".into(), Value::from(45));
    map.insert(KEY_THREAD.into(), Value::from("red"));
    let (s, thread, damaged) = EmbroiderySettings::read(OpKind::Tatami, &map);
    assert_eq!(damaged, 2);
    assert_eq!(s.row_spacing().get(), 0.25);
    assert_eq!(s.angle_degrees(), 45);
    assert_eq!(thread, ThreadColour::default());
}

#[test]
fn a_typed_value_outside_its_range_is_refused_with_the_range() {
    let s = EmbroiderySettings::default();
    let edit = |kind, key, text| edit_setting(kind, s, key, text);
    assert_eq!(
        edit(OpKind::Running, "stitch_length_mm", "11"),
        Err("Stitch length is 1.0 to 10.0 mm.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Running, "repeats", "2"),
        Err("Repeats is 1, 3 or 5.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Tatami, "angle_deg", "180"),
        Err("Angle is 0 to 179°.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Tatami, "row_spacing_mm", "0.05"),
        Err("Row spacing is 0.10 to 2.00 mm.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Satin, "zigzag_spacing_mm", "x"),
        Err("Enter a number.".to_owned())
    );
    let edited = edit(OpKind::Running, "stitch_length_mm", "2.56").unwrap();
    assert_eq!(edited.stitch_length().get(), 2.6);
    assert_eq!(edit(OpKind::Running, "repeats", "3").unwrap().repeats(), 3);
    assert!(edit(OpKind::Satin, "repeats", "3").is_err());
}

#[test]
fn bean_and_zigzag_have_their_numbers_and_manual_none() {
    let s = EmbroiderySettings::default();
    assert_eq!(s.bean_repeats(), 1, "criterion 35");
    assert_eq!(
        (s.width().get(), s.spacing().get()),
        (2.0, 2.0),
        "criterion 37"
    );
    let ink = ThreadColour::default();
    assert_eq!(
        serde_json::to_string(&s.write(OpKind::Bean, ink)).unwrap(),
        r##"{"repeats":1,"stitch_length_mm":2.5,"thread_colour":"#000000"}"##
    );
    assert_eq!(
        serde_json::to_string(&s.write(OpKind::Manual, ink)).unwrap(),
        r##"{"thread_colour":"#000000"}"##
    );
    assert_eq!(
        serde_json::to_string(&s.write(OpKind::Zigzag, ink)).unwrap(),
        r##"{"spacing_mm":2.0,"thread_colour":"#000000","width_mm":2.0}"##
    );
    let edit = |kind, key, text| edit_setting(kind, s, key, text);
    assert_eq!(
        edit(OpKind::Bean, "repeats", "2").unwrap().bean_repeats(),
        2
    );
    assert_eq!(
        edit(OpKind::Bean, "repeats", "4"),
        Err("Repeats is 1 to 3.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Zigzag, "width_mm", "0.2"),
        Err("Width is 0.3 to 10.0 mm.".to_owned())
    );
    assert_eq!(
        edit(OpKind::Zigzag, "spacing_mm", "10.5"),
        Err("Spacing is 0.4 to 10.0 mm.".to_owned())
    );
    assert!(edit(OpKind::Manual, "stitch_length_mm", "2").is_err());
    let mut map = Map::new();
    map.insert("repeats".into(), Value::from(0));
    map.insert("width_mm".into(), Value::from(0));
    assert_eq!(
        EmbroiderySettings::read(OpKind::Bean, &map).2,
        1,
        "Repeats 0"
    );
    assert_eq!(
        EmbroiderySettings::read(OpKind::Zigzag, &map).2,
        1,
        "Width 0"
    );
}

#[test]
fn e_stitch_and_ripple_have_their_numbers_and_picks() {
    let s = EmbroiderySettings::default();
    assert_eq!(
        (
            s.e_stitch_spacing().get(),
            s.e_stitch_width().get(),
            s.side()
        ),
        (2.5, 2.0, StitchSide::Inside),
        "criterion 47"
    );
    assert_eq!(
        (s.lines(), s.ripple_spacing().get(), s.direction()),
        (5, 2.0, RippleDirection::Inward),
        "criterion 48"
    );
    assert_eq!(s.stitch_length().get(), 2.5);
    let ink = ThreadColour::default();
    assert_eq!(
        serde_json::to_string(&s.write(OpKind::EStitch, ink)).unwrap(),
        r##"{"side":"inside","spacing_mm":2.5,"thread_colour":"#000000","width_mm":2.0}"##,
        "criterion 53"
    );
    assert_eq!(
        serde_json::to_string(&s.write(OpKind::Ripple, ink)).unwrap(),
        r##"{"direction":"inward","lines":5,"spacing_mm":2.0,"stitch_length_mm":2.5,"thread_colour":"#000000"}"##
    );
}

#[test]
fn e_stitch_and_ripple_picks_and_ranges_take_or_refuse_a_value() {
    let s = EmbroiderySettings::default();
    let ink = ThreadColour::default();
    let edit = |kind, key, text| edit_setting(kind, s, key, text);
    let outside = edit(OpKind::EStitch, "side", "outside").unwrap();
    assert_eq!(outside.side(), StitchSide::Outside, "criterion 50");
    let map = outside.write(OpKind::EStitch, ink);
    assert_eq!(
        EmbroiderySettings::read(OpKind::EStitch, &map),
        (outside, ink, 0)
    );
    assert_eq!(
        edit(OpKind::Ripple, "direction", "outward")
            .unwrap()
            .direction(),
        RippleDirection::Outward
    );
    for (kind, key, text, message) in [
        (
            OpKind::EStitch,
            "spacing_mm",
            "0.4",
            "Spacing is 0.5 to 20.0 mm.",
        ),
        (
            OpKind::EStitch,
            "width_mm",
            "10.5",
            "Width is 0.5 to 10.0 mm.",
        ),
        (
            OpKind::EStitch,
            "side",
            "left",
            "Side is Inside or Outside.",
        ),
        (OpKind::Ripple, "lines", "1", "Lines is 2 to 50."),
        (
            OpKind::Ripple,
            "spacing_mm",
            "20.5",
            "Spacing is 0.3 to 20.0 mm.",
        ),
        (
            OpKind::Ripple,
            "stitch_length_mm",
            "0.5",
            "Stitch length is 1.0 to 10.0 mm.",
        ),
    ] {
        assert_eq!(
            edit(kind, key, text),
            Err(message.to_owned()),
            "{key} {text}"
        );
    }
    assert_eq!(
        edit(OpKind::EStitch, "spacing_mm", "20")
            .unwrap()
            .e_stitch_spacing()
            .get(),
        20.0
    );
    assert_eq!(edit(OpKind::Ripple, "lines", "50").unwrap().lines(), 50);
    let mut damaged = Map::new();
    damaged.insert("lines".into(), Value::from(1));
    damaged.insert("side".into(), Value::from("left"));
    assert_eq!(
        EmbroiderySettings::read(OpKind::Ripple, &damaged).2,
        1,
        "Lines 1"
    );
    assert_eq!(
        EmbroiderySettings::read(OpKind::EStitch, &damaged).2,
        1,
        "an unknown Side"
    );
    assert_eq!(
        EmbroiderySettings::read(OpKind::EStitch, &damaged).0.side(),
        StitchSide::Inside
    );
}

#[test]
fn a_contour_stores_its_numbers_picks_and_switches() {
    // Criteria 70, 79: defaults, the stored words and a read back.
    let s = EmbroiderySettings::default();
    let map = s.write(OpKind::Contour, ThreadColour::default());
    assert_eq!(map["strategy"], "inner_to_outer");
    assert_eq!(map["join"], "round");
    assert_eq!(map["clockwise"], true);
    assert_eq!(map["stitch_length_mm"], 2.5);
    let s = edit_setting(OpKind::Contour, s, "strategy", "double_spiral").unwrap();
    let s = edit_setting(OpKind::Contour, s, "join", "miter").unwrap();
    let s = edit_setting(OpKind::Contour, s, "clockwise", "false").unwrap();
    let map = s.write(OpKind::Contour, ThreadColour::default());
    assert_eq!(map["strategy"], "double_spiral");
    assert_eq!(map["join"], "miter");
    assert_eq!(EmbroiderySettings::read(OpKind::Contour, &map).0, s);
    assert!(edit_setting(OpKind::Contour, s, "join", "bevel").is_err());
}

#[test]
fn end_row_spacing_is_off_until_switched_on_and_stores_no_value_while_off() {
    // Criteria 72, 75.
    let s = EmbroiderySettings::default();
    assert_eq!(s.end_row_spacing(), None);
    assert_eq!(s.value(crate::Field::EndRowSpacing), Value::Null);
    assert!(
        !s.write(OpKind::Tatami, ThreadColour::default())
            .contains_key("end_row_spacing_mm")
    );
    let on = edit_setting(OpKind::Tatami, s, "end_row_spacing_mm", "true").unwrap();
    assert_eq!(on.end_row_spacing().map(Mm::get), Some(0.5));
    let typed = edit_setting(OpKind::Tatami, on, "end_row_spacing_mm", "0.8").unwrap();
    assert_eq!(typed.end_row_spacing().map(Mm::get), Some(0.8));
    assert_eq!(
        edit_setting(OpKind::Tatami, typed, "end_row_spacing_mm", "3").unwrap_err(),
        "End row spacing is 0.10 to 2.00 mm."
    );
    let off = edit_setting(OpKind::Tatami, typed, "end_row_spacing_mm", "false").unwrap();
    assert_eq!(off.end_row_spacing(), None);
}

#[test]
fn damaged_fill_values_read_as_defaults_with_a_count() {
    // Criterion 79's damaged variant: Staggers 0, an unknown Strategy, an underlay Row spacing 0.
    let mut map = Map::new();
    map.insert("staggers".into(), Value::from(0));
    map.insert("underlay_spacing_mm".into(), Value::from(0.0));
    let (s, _, damaged) = EmbroiderySettings::read(OpKind::Tatami, &map);
    assert_eq!((damaged, s.staggers()), (2, 4));
    let mut map = Map::new();
    map.insert("strategy".into(), Value::from("zigzag"));
    let (s, _, damaged) = EmbroiderySettings::read(OpKind::Contour, &map);
    assert_eq!(damaged, 1);
    assert_eq!(s, EmbroiderySettings::default());
}

#[test]
fn the_underlay_angle_counts_from_the_fill_s() {
    // Criterion 73: fill angle + 90 degrees by default.
    let s = edit_setting(
        OpKind::Tatami,
        EmbroiderySettings::default(),
        "underlay",
        "true",
    )
    .unwrap();
    let u = s.fill_underlay(30).unwrap();
    assert!((u.angle.radians() - 120.0_f64 * (std::f64::consts::PI / 180.0)).abs() < 1e-12);
    assert_eq!(u.row_spacing.get(), 0.75);
    assert!(EmbroiderySettings::default().fill_underlay(0).is_none());
}
