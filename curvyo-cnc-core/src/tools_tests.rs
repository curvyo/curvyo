//! The tests of `tools.rs`.

use super::*;

#[test]
fn c35_a_drill_is_named_by_kind_and_stores_no_step_down() {
    let mut drill = Tool::new_of(ToolKind::Drill, "d");
    drill.diameter = ToolDiameter::new(5.0).unwrap();
    assert_eq!(drill.name(), "Drill 5 mm");
    let stored = write_tools(std::slice::from_ref(&drill));
    assert!(stored[0].get("step_down_mm").is_none());
    assert_eq!(stored[0]["kind"], "drill");
    assert_eq!(read_tools(Some(&stored), max()), (vec![drill.clone()], 0));
    assert_eq!(drill.edit("step_down_mm", "1", max()), Err(String::new()));
    // A tool without a kind reads as a flat end mill, undamaged (criterion 46).
    let mut flat = write_tools(&[Tool::default_with_id("f")]);
    flat[0].as_object_mut().unwrap().remove("kind");
    let (tools, damaged) = read_tools(Some(&flat), max());
    assert_eq!((tools[0].kind, damaged), (ToolKind::Flat, 0));
    flat[0]["kind"] = Value::from("laser");
    assert_eq!(read_tools(Some(&flat), max()).1, 1);
}

#[test]
fn c48_a_ball_end_mill_and_a_v_bit_are_named_stored_and_cut_their_width() {
    let ball = Tool::new_of(ToolKind::Ball, "b");
    assert_eq!(ball.name(), "Ball 3.175 mm");
    let v = Tool::new_of(ToolKind::VBit, "v");
    assert_eq!(v.name(), "V 90° 12.7 mm");
    let stored = write_tools(&[ball.clone(), v.clone()]);
    assert_eq!(stored[1]["kind"], "v_bit");
    assert!(stored[1].get("flutes").is_none() && stored[0].get("angle_deg").is_none());
    assert_eq!(
        read_tools(Some(&stored), max()),
        (vec![ball.clone(), v.clone()], 0)
    );
    assert_eq!(
        v.edit("angle_deg", "151", max()),
        Err("Angle is 20 to 150°.".to_owned())
    );
    assert_eq!(
        v.edit("tip_mm", "1.5", max()),
        Err("Tip is 0.00 to 1.00 mm.".to_owned())
    );
    assert_eq!(v.edit("flutes", "1", max()).unwrap().flutes.get(), 1);
    assert_eq!(ball.edit("angle_deg", "60", max()), Err(String::new()));
    // A V-bit cuts 2 d tan(A / 2) + Tip up to its diameter, a ball its chord.
    assert!((v.cut_width_at(2.0) - 4.0).abs() < 1e-9);
    assert!((v.cut_width_at(20.0) - 12.7).abs() < 1e-9);
    let r = ball.radius_mm();
    let chord = 2.0 * (r * r - (r - 0.5) * (r - 0.5)).sqrt();
    assert!((ball.cut_width_at(0.5) - chord).abs() < 1e-9);
    assert!((ball.cut_width_at(5.0) - 3.175).abs() < 1e-9);
    // Damage: Angle 0 reads as 90 degrees.
    let mut bad = stored;
    bad[1]["angle_deg"] = Value::from(0);
    let (tools, damaged) = read_tools(Some(&bad), max());
    assert_eq!((tools[1].angle.get(), damaged), (90, 1));
}

/// Criterion 132: a V-bit has a Cutting length, a new one at its Diameter, the built-in 12.7
/// mm; 0.1 to 100 mm; the other kinds have none; a stored V-bit without it reads its Diameter.
#[test]
fn c132_a_v_bit_has_a_cutting_length() {
    let v = Tool::new_of(ToolKind::VBit, "v");
    assert_eq!(v.cutting_depth(), Some(12.7));
    let edited = v.edit("cutting_length_mm", "8", max()).unwrap();
    assert_eq!(edited.cutting_depth(), Some(8.0));
    assert_eq!(
        v.edit("cutting_length_mm", "101", max()),
        Err("Cutting length is 0.1 to 100 mm.".to_owned())
    );
    assert!(v.edit("cutting_length_mm", "0.05", max()).is_err());
    let flat = Tool::new_of(ToolKind::Flat, "f");
    assert_eq!(flat.cutting_depth(), None);
    assert_eq!(
        flat.edit("cutting_length_mm", "8", max()),
        Err(String::new())
    );
    assert!(flat.to_json().get("cutting_length_mm").is_none());
    assert_eq!(edited.to_json()["cutting_length_mm"], 8.0);
    // A project copy without the key gains it at its Diameter, undamaged.
    let mut stored = v.to_json();
    stored["diameter_mm"] = Value::from(6.0);
    stored.as_object_mut().unwrap().remove("cutting_length_mm");
    let (tools, damaged) = read_tools(Some(&Value::Array(vec![stored])), max());
    assert_eq!((tools[0].cutting_depth(), damaged), (Some(6.0), 0));
    // A bad value is damage and reads as the Diameter.
    let mut bad = edited.to_json();
    bad["cutting_length_mm"] = Value::from(500.0);
    let (tools, damaged) = read_tools(Some(&Value::Array(vec![bad])), max());
    assert_eq!((tools[0].cutting_depth(), damaged), (Some(12.7), 1));
}

fn max() -> Rpm {
    Rpm::new(12_000).unwrap()
}

#[test]
fn the_default_tool_and_a_damaged_diameter_read_as_criterion_4_says() {
    let (tools, damaged) = read_tools(None, max());
    assert_eq!(damaged, 0);
    assert_eq!(tools[0].name(), "Flat 3.175 mm");
    assert_eq!(tools[0].feed.get(), 800.0);
    let mut stored = write_tools(&tools);
    stored[0]["diameter_mm"] = Value::from(0.0);
    let (tools, damaged) = read_tools(Some(&stored), max());
    assert_eq!((tools[0].diameter.get(), damaged), (3.175, 1));
    assert_eq!(read_tools(Some(&write_tools(&tools)), max()), (tools, 0));
}

/// Criteria 6 and 7: every kind has flutes; Flute form on Flat, Ball and V-bit, Centre
/// cutting on a Flat only; a stored tool without the keys reads the defaults.
#[test]
fn c6_c7_flutes_form_and_centre_cutting_per_kind() {
    for kind in ToolKind::ALL {
        let tool = Tool::new_of(kind, "t");
        assert_eq!(
            (tool.flutes.get(), tool.flute_form, tool.centre_cutting),
            (2, FluteForm::Straight, true)
        );
        assert_eq!(
            tool.edit("flutes", "1", max()).unwrap().flutes.get(),
            1,
            "{kind:?}"
        );
        assert_eq!(
            tool.edit("flutes", "9", max()),
            Err("Flutes is 1 to 8.".to_owned())
        );
        let form = tool.edit("flute_form", "downcut", max());
        assert_eq!(form.is_ok(), kind != ToolKind::Drill, "{kind:?}");
        let centre = tool.edit("centre_cutting", "false", max());
        assert_eq!(centre.is_ok(), kind == ToolKind::Flat, "{kind:?}");
    }
    let flat = Tool::new_of(ToolKind::Flat, "t");
    assert_eq!(
        flat.edit("flute_form", "helical", max()),
        Err(String::new())
    );
    let mut edited = flat.edit("flute_form", "upcut", max()).unwrap();
    edited.centre_cutting = false;
    let stored = edited.to_json();
    assert_eq!(
        (
            stored["flute_form"].as_str(),
            stored["centre_cutting"].as_bool()
        ),
        (Some("upcut"), Some(false))
    );
    let (read, damaged) = read_tools(Some(&Value::Array(vec![stored])), max());
    assert_eq!((read[0].clone(), damaged), (edited, 0));
    // A V-bit and a drill store their flutes only when they are not 2.
    let mut v = Tool::new_of(ToolKind::VBit, "v");
    assert!(v.to_json().get("flutes").is_none());
    v.flutes = Flutes::new(1).unwrap();
    let (read, damaged) = read_tools(Some(&Value::Array(vec![v.to_json()])), max());
    assert_eq!((read[0].flutes.get(), damaged), (1, 0));
    // Damage: an unknown form, a form on a drill, a centre-cut key on a ball end mill.
    let mut bad = flat.to_json();
    bad["flute_form"] = Value::from("helical");
    assert_eq!(read_tools(Some(&Value::Array(vec![bad])), max()).1, 1);
    let mut drill = Tool::new_of(ToolKind::Drill, "d").to_json();
    drill["flute_form"] = Value::from("upcut");
    assert_eq!(read_tools(Some(&Value::Array(vec![drill])), max()).1, 1);
    let mut ball = Tool::new_of(ToolKind::Ball, "b").to_json();
    ball["centre_cutting"] = Value::Bool(false);
    let (read, damaged) = read_tools(Some(&Value::Array(vec![ball])), max());
    assert_eq!((read[0].centre_cutting, damaged), (true, 1));
}

#[test]
fn every_tool_value_is_refused_outside_its_range() {
    let tool = Tool::default_with_id("t");
    assert_eq!(
        tool.edit("diameter_mm", "0", max()),
        Err("Diameter is 0.1 to 25.0 mm.".to_owned())
    );
    assert_eq!(
        tool.edit("rpm", "13000", max()),
        Err("Spindle is 0 to 12,000 rpm.".to_owned())
    );
    assert_eq!(tool.edit("flutes", "4", max()).unwrap().flutes.get(), 4);
    assert!(tool.edit("step_down_mm", "30", max()).is_err());
}
